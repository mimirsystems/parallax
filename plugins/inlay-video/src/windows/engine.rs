//! A player's Media Engine, on a thread of its own in the multithreaded apartment: its calls can wait for Media
//! Foundation's workers, which its callbacks come from, so neither may hold up the app's main thread. Everything
//! reaches it as a [`Change`], its own events included, in order and without locks.
//!
//! Ported from microsoft/media-foundation samples/MediaEngineDCompWin32Sample/src/media/MediaEngineWrapper.cpp @
//! 3939189dd0d02df746f9011d8ec0380ba343083b. Copyright (c) Microsoft Corporation. MIT, see
//! third_party/media-foundation/LICENSE.

use std::os::windows::io::{FromRawHandle as _, OwnedHandle};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use parallax::gpui::LiveImageFrame;
use parallax_inlay::InlayEventSender;
use parallax_inlay::windows::{CopyForGlass, MediaFoundation, direct3d_device};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Media::Audio::AudioCategory_Media;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{BSTR, Error, Interface as _, Result, implement};

use crate::{
    PlaybackStatus, PlaybackTime, VideoFit, VideoPlayerEvent, VideoPlayerProps, VideoSize,
};

/// The props that are settings of the engine's, not of its source.
const SOUND: u64 = VideoPlayerProps::MUTED
    | VideoPlayerProps::VOLUME
    | VideoPlayerProps::PLAYBACK_RATE
    | VideoPlayerProps::LOOPING;

/// What the engine's thread hears.
pub enum Change {
    Props(u64, Box<VideoPlayerProps>),
    /// Seconds.
    Seek(f64),
    /// The picture's size, in device px.
    Size([u32; 2]),
    /// The person played or paused it from Windows' own media controls.
    Person(bool),
    /// The picture as a view of this size and fit shows it, for the glass over that.
    PictureForGlass([u32; 2], VideoFit, async_channel::Sender<PictureForGlass>),
    /// The engine's own: what happened, and its two numbers.
    Happened(MF_MEDIA_ENGINE_EVENT, usize, u32),
    End,
}

pub struct PictureForGlass {
    /// `None` while there is none, or the engine gives none.
    pub picture: Option<LiveImageFrame>,
    /// Another one comes without a word: the video plays, or GPUI was reading the last one.
    pub again: bool,
}

/// What the main thread hears of the picture.
pub enum Notice {
    /// The engine's swap chain, and the video's size in its own pixels.
    Picture {
        swap_chain: OwnedHandle,
        size: [f64; 2],
    },
    /// A frame is in it.
    Drawn,
    /// It plays, or stands elsewhere: another frame than the last one.
    Moved,
    /// It plays or stands still, and the app didn't ask for it.
    Playing(bool),
}

/// The main thread's handle. Dropping it ends the playback and the thread.
pub struct Engine(mpsc::Sender<Change>);

impl Engine {
    pub fn start(
        event_sender: InlayEventSender,
        notices: async_channel::Sender<Notice>,
    ) -> std::io::Result<Self> {
        let (to, changes) = mpsc::channel();
        let callbacks = to.clone();
        std::thread::Builder::new()
            .name("parallax-video".into())
            .spawn(move || {
                let said = event_sender.clone();
                if let Err(error) = run(event_sender, notices, callbacks, &changes) {
                    let why = format!("Media Foundation cannot start: {error}");
                    VideoPlayerEvent::PlaybackFailed(why.into()).send_to_app(&said);
                }
            })?;
        Ok(Self(to))
    }

    pub fn tell(&self, change: Change) {
        // The thread ended: it said why.
        self.0.send(change).ok();
    }

    pub fn sender(&self) -> mpsc::Sender<Change> {
        self.0.clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tell(Change::End);
    }
}

fn run(
    event_sender: InlayEventSender,
    notices: async_channel::Sender<Notice>,
    callbacks: mpsc::Sender<Change>,
    changes: &mpsc::Receiver<Change>,
) -> Result<()> {
    let _media_foundation = MediaFoundation::start()?;
    let mut thread = Thread::new(event_sender, notices, callbacks)?;
    // When the next `time` is due: kept over the changes that come before it, the engine's own many events among them.
    let mut due: Option<Instant> = None;
    loop {
        let change = match thread.tick() {
            Some(every) => {
                let now = Instant::now();
                let at = due.map_or(now + every, |at| at.min(now + every));
                due = Some(at);
                // A change processed below can outlast the interval: `at` may already be past.
                match changes.recv_timeout(at.saturating_duration_since(now)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        thread.tell_time();
                        due = None;
                        continue;
                    }
                    change => change.ok(),
                }
            }
            None => {
                due = None;
                changes.recv().ok()
            }
        };
        let done = match change {
            None | Some(Change::End) => break,
            Some(Change::Props(mask, props)) => thread.set(mask, *props),
            Some(Change::Seek(at)) => thread.seek(at),
            Some(Change::Size(size)) => thread.resize(size),
            Some(Change::Person(playing)) => thread.person(playing),
            Some(Change::PictureForGlass(size, fit, to)) => {
                // Closed: the glass went.
                to.try_send(thread.picture_for_glass(size, fit)).ok();
                Ok(())
            }
            Some(Change::Happened(event, code, result)) => thread.happened(event, code, result),
        };
        if let Err(error) = done {
            log::error!("inlay-video: {error}");
        }
    }
    // SAFETY: plain call on a live engine; its callbacks stop here.
    unsafe { thread.engine.Shutdown() }
}

struct Thread {
    event_sender: InlayEventSender,
    notices: async_channel::Sender<Notice>,
    engine: IMFMediaEngineEx,
    /// The engine's way to the GPU, and the token that lets this thread change it.
    devices: IMFDXGIDeviceManager,
    token: u32,
    device: ID3D11Device,
    for_glass: CopyForGlass,
    props: VideoPlayerProps,
    size: [u32; 2],
    /// Where to go once the media has loaded: the app's seek before that, or where a lost GPU or a failure stopped it.
    resume: Option<f64>,
}

impl Thread {
    /// As the sample's `InitializeVideo` and `CreateMediaEngine`, with a device manager of the player's own (the sample
    /// shares the process's) and no media extension: the engine opens URLs and paths by itself.
    fn new(
        event_sender: InlayEventSender,
        notices: async_channel::Sender<Notice>,
        callbacks: mpsc::Sender<Change>,
    ) -> Result<Self> {
        let callback: IMFMediaEngineNotify = Callback(callbacks).into();
        // SAFETY: plain creation; the out pointers outlive their calls, and the attributes keep what they are given.
        unsafe {
            let (mut token, mut devices) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut devices)?;
            let devices = devices.ok_or_else(Error::empty)?;
            let device = direct3d_device()?;
            devices.ResetDevice(&device, token)?;

            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 4)?;
            let attributes = attributes.ok_or_else(Error::empty)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)?;
            attributes.SetGUID(
                &MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE,
                &MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE_IE_EDGE,
            )?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_AUDIO_CATEGORY,
                AudioCategory_Media.0 as u32,
            )?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &devices)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?.cast()?;
            Ok(Self {
                event_sender,
                notices,
                engine,
                devices,
                token,
                device,
                for_glass: CopyForGlass::default(),
                props: VideoPlayerProps::default(),
                size: [640, 480],
                resume: None,
            })
        }
    }

    fn fail(&self, why: String) {
        VideoPlayerEvent::PlaybackFailed(why.into()).send_to_app(&self.event_sender);
    }

    fn set(&mut self, mask: u64, mut props: VideoPlayerProps) -> Result<()> {
        // The person may have changed it since these were sent.
        if mask & VideoPlayerProps::PLAYING == 0 {
            props.playing = self.props.playing;
        }
        self.props = props;
        let props = &self.props;
        if mask & VideoPlayerProps::DRM != 0 && props.drm.is_some() {
            self.fail("protected video is not supported on Windows yet".into());
        }
        if mask & VideoPlayerProps::HTTP_HEADERS != 0 && !props.http_headers.is_empty() {
            log::warn!("inlay-video: Media Foundation's engine sends no headers of the app's");
        }
        // SAFETY: plain calls on a live engine.
        unsafe {
            if mask & SOUND != 0 {
                self.engine.SetMuted(props.muted)?;
                self.engine.SetVolume(props.volume.clamp(0., 1.))?;
                self.engine.SetLoop(props.looping)?;
                // A load starts again at the default rate.
                self.engine.SetDefaultPlaybackRate(props.playback_rate)?;
                self.engine.SetPlaybackRate(props.playback_rate)?;
            }
            if mask & VideoPlayerProps::MEDIA_ADDRESS != 0 {
                if props.media_address.is_empty() {
                    return self.engine.Pause();
                }
                self.resume = None;
                self.engine
                    .SetSource(&BSTR::from(props.media_address.as_ref()))?;
            }
        }
        match mask & (VideoPlayerProps::MEDIA_ADDRESS | VideoPlayerProps::PLAYING) {
            0 => Ok(()),
            VideoPlayerProps::PLAYING if self.props.playing => self.restart(),
            _ => self.play(self.props.playing),
        }
    }

    /// `playing` set anew, by the app or the person: an ended video starts over, a failed one is tried again where it
    /// stood.
    fn restart(&mut self) -> Result<()> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            if !self.props.media_address.is_empty() && self.engine.GetError().is_ok() {
                return self.reload();
            }
            if self.engine.IsEnded().as_bool() {
                self.engine.SetCurrentTime(0.)?;
            }
        }
        self.play(true)
    }

    /// Loads the source again, and goes on where it was.
    fn reload(&mut self) -> Result<()> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            // A load that never got there still has its place to go to.
            self.resume = self.resume.or(Some(self.engine.GetCurrentTime()));
            self.engine.Load()?;
        }
        self.play(self.props.playing)
    }

    fn play(&self, playing: bool) -> Result<()> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            match playing {
                // Before the media has loaded too: it starts when it can.
                true if !self.props.media_address.is_empty() => self.engine.Play(),
                true => Ok(()),
                false => self.engine.Pause(),
            }
        }
    }

    fn person(&mut self, playing: bool) -> Result<()> {
        self.turned(playing);
        match playing {
            true => self.restart(),
            false => self.play(false),
        }
    }

    fn turned(&mut self, playing: bool) {
        self.props.playing = playing;
        VideoPlayerEvent::PlayingChangedBySystem(playing).send_to_app(&self.event_sender);
        self.notices.try_send(Notice::Playing(playing)).ok();
    }

    /// It ended, failed or paused by itself. The app hears that it no longer plays, so that its `playing` starts it again.
    fn stopped(&mut self) {
        if self.props.playing && !self.props.media_address.is_empty() {
            self.turned(false);
        }
    }

    fn seek(&mut self, at: f64) -> Result<()> {
        // SAFETY: plain calls on a live engine.
        unsafe {
            if self.engine.GetReadyState() as i32 == MF_MEDIA_ENGINE_READY_HAVE_NOTHING.0 {
                self.resume = Some(at);
                return Ok(());
            }
            self.engine.SetCurrentTime(at)
        }?;
        self.tell_time();
        Ok(())
    }

    /// As the sample's `OnWindowUpdate`.
    fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        if self.size == size {
            return Ok(());
        }
        self.size = size;
        self.update_stream()
    }

    fn update_stream(&self) -> Result<()> {
        let to = RECT {
            left: 0,
            top: 0,
            right: self.size[0] as i32,
            bottom: self.size[1] as i32,
        };
        // SAFETY: plain call on a live engine; `to` outlives it.
        unsafe { self.engine.UpdateVideoStream(None, Some(&to), None) }
    }

    fn moving(&self) -> bool {
        // SAFETY: plain getters on a live engine.
        unsafe {
            !self.engine.IsPaused().as_bool()
                && !self.engine.IsEnded().as_bool()
                && self.engine.GetReadyState() as i32 > MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA.0
        }
    }

    /// Documented for any time after the media has loaded, but meant for an engine that presents nothing itself: one
    /// that refuses leaves the glass its fallback colour.
    fn picture_for_glass(&mut self, view: [u32; 2], fit: VideoFit) -> PictureForGlass {
        let mut native = [0, 0];
        let [width, height] = &mut native;
        // SAFETY: plain getters on a live engine; the out pointers outlive theirs.
        let there = unsafe {
            self.engine.GetReadyState() as i32 >= MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA.0
                && self
                    .engine
                    .GetNativeVideoSize(Some(width), Some(height))
                    .is_ok()
        };
        if !there || native.contains(&0) {
            return PictureForGlass {
                picture: None,
                again: false,
            };
        }
        let [across, down] = [0, 1].map(|axis| view[axis] as f32 / native[axis] as f32);
        // The part of the video that shows, and the picture's size. The engine keeps the video's shape, with bars.
        let all = [1., 1.];
        let (part, size) = match fit {
            VideoFit::Contain => (all, view),
            VideoFit::Cover => ([across, down].map(|ratio| ratio / across.max(down)), view),
            // The glass stretches it.
            VideoFit::Fill => (all, [view[0], ((native[1] as f32 * across) as u32).max(1)]),
        };
        let [left, top] = part.map(|length| (1. - length) / 2.);
        let from = MFVideoNormalizedRect {
            left,
            top,
            right: 1. - left,
            bottom: 1. - top,
        };
        let to = RECT {
            left: 0,
            top: 0,
            right: size[0] as i32,
            bottom: size[1] as i32,
        };
        let bars = MFARGB::default();
        let engine = &self.engine;
        let written = self.for_glass.write(&self.device, size, |texture| {
            // SAFETY: a live engine and a texture on its device; the rectangles and the colour outlive the call.
            unsafe { engine.TransferVideoFrame(texture, Some(&from), &to, Some(&bars)) }
        });
        match written {
            Ok(written) => PictureForGlass {
                picture: self.for_glass.frame(),
                again: !written || self.moving(),
            },
            Err(error) => {
                log::warn!("inlay-video: no glass over the video: {error}");
                PictureForGlass {
                    picture: None,
                    again: false,
                }
            }
        }
    }

    /// How long to wait for a change before `time` is due.
    fn tick(&self) -> Option<Duration> {
        // A frame at the least, and a day at the most, which an `Instant` has room for. NaN is not above 0.
        (self.moving() && self.props.seconds_between_time_updates > 0.).then(|| {
            Duration::from_secs_f64(
                self.props
                    .seconds_between_time_updates
                    .clamp(1. / 60., 86_400.),
            )
        })
    }

    fn tell_time(&self) {
        // SAFETY: plain getters on a live engine and the ranges it made.
        let time = unsafe {
            let at = self.engine.GetCurrentTime();
            let duration = self.engine.GetDuration();
            // The end of the buffered range `at` is in.
            let buffered = self.engine.GetBuffered().ok().and_then(|ranges| {
                (0..ranges.GetLength()).find_map(|index| {
                    let (start, end) = (ranges.GetStart(index).ok()?, ranges.GetEnd(index).ok()?);
                    (start <= at && at <= end).then_some(end)
                })
            });
            PlaybackTime {
                position_seconds: at,
                // Infinite for a live stream, NaN before the media has loaded.
                duration_seconds: if duration.is_finite() { duration } else { 0. },
                buffered_seconds: buffered.unwrap_or(at),
            }
        };
        VideoPlayerEvent::PlaybackTimeUpdated(time).send_to_app(&self.event_sender);
    }

    fn happened(&mut self, event: MF_MEDIA_ENGINE_EVENT, code: usize, result: u32) -> Result<()> {
        // What the app is told, where that is all there is to do. To add one: its row.
        const STATUSES: [(MF_MEDIA_ENGINE_EVENT, PlaybackStatus); 7] = [
            (MF_MEDIA_ENGINE_EVENT_LOADSTART, PlaybackStatus::Loading),
            (MF_MEDIA_ENGINE_EVENT_CANPLAY, PlaybackStatus::Ready),
            (MF_MEDIA_ENGINE_EVENT_PLAYING, PlaybackStatus::Ready),
            (MF_MEDIA_ENGINE_EVENT_WAITING, PlaybackStatus::Buffering),
            (
                MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED,
                PlaybackStatus::Buffering,
            ),
            (MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED, PlaybackStatus::Ready),
            (MF_MEDIA_ENGINE_EVENT_ENDED, PlaybackStatus::Ended),
        ];
        if let Some((_, status)) = STATUSES.iter().find(|(on, _)| *on == event) {
            VideoPlayerEvent::PlaybackStatusChanged(*status).send_to_app(&self.event_sender);
        }
        match event {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => self.loaded()?,
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => {
                self.notices.try_send(Notice::Drawn).ok();
            }
            MF_MEDIA_ENGINE_EVENT_PLAYING => {
                self.notices.try_send(Notice::Moved).ok();
            }
            MF_MEDIA_ENGINE_EVENT_SEEKED => {
                self.notices.try_send(Notice::Moved).ok();
                self.tell_time();
            }
            MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE => self.tell_time(),
            MF_MEDIA_ENGINE_EVENT_ENDED => {
                self.tell_time();
                self.stopped();
            }
            MF_MEDIA_ENGINE_EVENT_ERROR => {
                // `MF_MEDIA_ENGINE_ERR`, then the HRESULT behind it.
                const WHY: [&str; 6] = [
                    "an unknown error",
                    "loading was stopped",
                    "the network failed",
                    "the media could not be decoded",
                    "the source cannot be opened, or its format is not supported",
                    "the media is encrypted",
                ];
                let why = WHY.get(code).unwrap_or(&WHY[0]);
                self.fail(format!("{why} (0x{result:08x})"));
                self.stopped();
            }
            // The app's and the person's own pauses are known by now, and so is a play after them.
            // SAFETY: plain getter on a live engine.
            MF_MEDIA_ENGINE_EVENT_PAUSE if unsafe { self.engine.IsPaused() }.as_bool() => {
                self.stopped();
            }
            MF_MEDIA_ENGINE_EVENT_RESOURCELOST => self.recover()?,
            _ => {}
        }
        Ok(())
    }

    /// As the sample's `OnLoaded`: the engine presents into a DirectComposition swap chain of its own.
    fn loaded(&mut self) -> Result<()> {
        if let Some(at) = self.resume.take() {
            self.seek(at)?;
        }
        self.tell_time();
        // SAFETY: plain calls on a live engine; the out pointers outlive theirs.
        unsafe {
            if !self.engine.HasVideo().as_bool() {
                return Ok(());
            }
            let (mut width, mut height) = (0, 0);
            self.engine
                .GetNativeVideoSize(Some(&mut width), Some(&mut height))?;
            let (mut across, mut down) = (0, 0);
            self.engine
                .GetVideoAspectRatio(Some(&mut across), Some(&mut down))?;
            // Pixels that aren't square: the height stands.
            let width = match (across, down) {
                (0, _) | (_, 0) => f64::from(width),
                _ => f64::from(height) * f64::from(across) / f64::from(down),
            };
            let size = [width, f64::from(height)];
            VideoPlayerEvent::VideoSizeChanged(VideoSize {
                width: size[0],
                height: size[1],
            })
            .send_to_app(&self.event_sender);
            self.engine.EnableWindowlessSwapchainMode(true)?;
            self.update_stream()?;
            let swap_chain = self.engine.GetVideoSwapchainHandle()?;
            // SAFETY: the engine made the handle for its caller, who closes it, as the sample's `unique_handle` does.
            let swap_chain = OwnedHandle::from_raw_handle(swap_chain.0);
            self.notices
                .try_send(Notice::Picture { swap_chain, size })
                .ok();
        }
        Ok(())
    }

    /// The GPU was lost: the engine needs another device and the media loaded again.
    fn recover(&mut self) -> Result<()> {
        self.device = direct3d_device()?;
        // SAFETY: plain call on a live device manager.
        unsafe { self.devices.ResetDevice(&self.device, self.token) }?;
        self.reload()
    }
}

/// Hands the engine's events, which come on Media Foundation's own threads, to this one: calling back into the engine
/// from them could deadlock.
#[implement(IMFMediaEngineNotify)]
struct Callback(mpsc::Sender<Change>);

impl IMFMediaEngineNotify_Impl for Callback_Impl {
    fn EventNotify(&self, event: u32, code: usize, result: u32) -> Result<()> {
        self.0
            .send(Change::Happened(
                MF_MEDIA_ENGINE_EVENT(event as i32),
                code,
                result,
            ))
            .ok();
        Ok(())
    }
}
