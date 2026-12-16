//! `player` and `video` on Media Foundation's Media Engine (docs/inlay-windows.md). The engine runs on a thread of its
//! own (windows/engine.rs) and presents into a swap chain of its own; the view shows that swap chain in a visual on
//! GPUI's DirectComposition device, so a frame of video costs GPUI nothing.

mod engine;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle as _, OwnedHandle};
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use ::windows::Win32::Foundation::{HANDLE, HWND};
use ::windows::core::Result as Com;
use parallax::gpui::{App, Global, Pixels, Size, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass, windows,
};

use crate::{VideoFit, VideoPlayerCommand, VideoPlayerProps, VideoViewProps};
use engine::{Change, Engine, Notice};
use parallax_media_keys::{
    MediaControls, MediaControlsConfig, MediaKey, MediaKind, NowPlaying, Playback,
};

/// The player that has a window's media controls, by its `HWND`. A GPUI global because Windows has one set of controls a
/// window and tells every listener of them, so the players of a window must know of each other. Set by the first player.
#[derive(Clone, Default)]
struct Owners(Rc<RefCell<HashMap<usize, Weak<Player>>>>);

impl Global for Owners {}

pub fn video_player(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let hwnd = windows::hwnd("player", window)?;
    let (notices, noticed) = async_channel::unbounded();
    let engine = Engine::start(event_sender, notices)
        .map_err(|error| Error::CreationFailed("video_player", error.to_string()))?;
    let owners = cx.default_global::<Owners>().clone();
    let player = Rc::new_cyclic(|this| Player {
        this: this.clone(),
        owners,
        hwnd,
        engine,
        props: RefCell::default(),
        picture: RefCell::default(),
        drawn: Cell::new(false),
        views: RefCell::default(),
        controls: RefCell::default(),
    });
    let alive = Rc::downgrade(&player);
    cx.spawn(async move |_| {
        // Ends with the engine's thread, whose end of the channel it is.
        while let Ok(notice) = noticed.recv().await {
            if let Some(player) = alive.upgrade() {
                player.hear(notice);
            }
        }
    })
    .detach();
    Ok(player)
}

pub fn video_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let shown = windows::View::new("video", &event_sender, window)?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        shown,
        props: RefCell::default(),
        player: RefCell::default(),
        told: Cell::new(false),
        size: Cell::default(),
        changed: OnceCell::new(),
    }))
}

/// The main thread's end of a player.
struct Player {
    this: Weak<Player>,
    owners: Owners,
    hwnd: HWND,
    engine: Engine,
    props: RefCell<VideoPlayerProps>,
    picture: RefCell<Option<Picture>>,
    /// The engine has put a frame in the swap chain, so a view that shows it has a first frame.
    drawn: Cell<bool>,
    /// The views that show it. The last one has the picture; the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    /// While it is the window's owner of them.
    controls: RefCell<Option<MediaControls>>,
}

/// The engine's swap chain, and the video's size in its own pixels.
struct Picture {
    swap_chain: OwnedHandle,
    size: [f64; 2],
}

impl Player {
    fn hear(&self, notice: Notice) {
        match notice {
            Notice::Picture { swap_chain, size } => {
                self.picture.replace(Some(Picture { swap_chain, size }));
                self.with_view(|view| view.show(self));
            }
            Notice::Drawn => {
                self.drawn.set(true);
                self.with_view(|view| {
                    view.tell_drawn(self);
                    view.changed();
                });
            }
            Notice::Moved => self.with_view(View::changed),
            Notice::Playing(playing) => {
                self.props.borrow_mut().playing = playing;
                self.name(playing);
            }
        }
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// What Windows' media overlay shows, once the app names what plays. Of the players with a name, the one that `began`
    /// to play last has it.
    fn name(&self, began: bool) {
        if let Err(error) = self.try_name(began) {
            log::warn!("inlay-video: no media controls: {error}");
        }
    }

    fn try_name(&self, began: bool) -> Result<(), parallax_media_keys::Error> {
        let props = self.props.borrow();
        if self.controls.borrow().is_none() {
            if props.now_playing_title.is_empty() && props.now_playing_artist.is_empty() {
                return Ok(());
            }
            let mut owners = self.owners.0.borrow_mut();
            let owner = owners.entry(self.hwnd.0 as usize).or_default();
            if let Some(past) = owner.upgrade() {
                if !began {
                    return Ok(());
                }
                past.controls.take();
            }
            // Windows' overlay has no app id; the person's play and pause go to the engine's own thread.
            let mut config = MediaControlsConfig::new("", "");
            config.kind = MediaKind::Video;
            let engine = self.engine.sender();
            let controls = MediaControls::for_hwnd(self.hwnd.0 as isize, &config, move |key| {
                let playing = match key {
                    MediaKey::Play => true,
                    MediaKey::Pause => false,
                    // Not what a video's overlay is given to press.
                    _ => return,
                };
                engine.send(Change::Person(playing)).ok();
            })?;
            self.controls.replace(Some(controls));
            *owner = self.this.clone();
        }
        let controls = self.controls.borrow();
        let Some(controls) = &*controls else {
            return Ok(());
        };
        controls.set_now_playing(&NowPlaying::new(
            props.now_playing_title.as_str(),
            props.now_playing_artist.as_str(),
        ))?;
        controls.set_playback(match props.playing {
            true => Playback::Playing { position: None },
            false => Playback::Paused { position: None },
        })
    }
}

impl InlayImplementedInRust for Player {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        // Another source: the views wait for its first frame with what they show.
        if mask & VideoPlayerProps::MEDIA_ADDRESS != 0 {
            self.drawn.set(false);
        }
        self.engine
            .tell(Change::Props(mask, Box::new(self.props.borrow().clone())));
        // Another name on one that plays is another start: the next title of a list.
        let named = VideoPlayerProps::PLAYING
            | VideoPlayerProps::NOW_PLAYING_TITLE
            | VideoPlayerProps::NOW_PLAYING_ARTIST;
        self.name(mask & named != 0 && self.props.borrow().playing);
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let VideoPlayerCommand::SeekToSeconds(at) = VideoPlayerCommand::read_from(index, from)?;
        self.engine.tell(Change::Seek(at));
        Some(())
    }
}

struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    /// Holds the engine's swap chain, placed by [`Fit`].
    shown: windows::View,
    props: RefCell<VideoViewProps>,
    player: RefCell<Option<Rc<Player>>>,
    /// Its inlay knows it has drawn. A pooled view's next inlay asks again.
    told: Cell<bool>,
    /// Device px.
    size: Cell<[f64; 2]>,
    /// For the glass over it, once the view is in a window.
    changed: OnceCell<PictureForGlassChanged>,
}

impl View {
    /// `player` shows here from now on, and no more where it did.
    fn take(&self, player: Rc<Player>) {
        player.with_view(View::clear);
        player.views.borrow_mut().push(self.this.clone());
        self.show(&player);
        self.player.replace(Some(player));
    }

    /// Lets its player go: a view in the pool must not keep one playing.
    fn let_go(&self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let had = self.has(&player);
        player
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        self.clear();
        if had {
            player.with_view(|view| {
                view.show(&player);
                view.tell_drawn(&player);
            });
        }
    }

    /// Not in another view made later.
    fn has(&self, player: &Player) -> bool {
        let views = player.views.borrow();
        views.last().is_some_and(|last| last.ptr_eq(&self.this))
    }

    fn clear(&self) {
        self.changed();
        if let Err(error) = self.shown.show(None).and_then(|()| self.shown.commit()) {
            log::error!("inlay-video: {error}");
        }
    }

    /// Something else shows here than the video's next picture.
    fn changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed.send();
        }
    }

    /// Shows `player`'s swap chain, once it has one.
    fn show(&self, player: &Player) {
        self.changed();
        let shown = (|| {
            let picture = player.picture.borrow();
            let Some(picture) = &*picture else {
                return Ok(());
            };
            let handle = HANDLE(picture.swap_chain.as_raw_handle());
            self.shown.show_handle(handle)?;
            self.place(player, picture)
        })()
        .and_then(|()| self.shown.commit());
        if let Err(error) = shown {
            log::error!("inlay-video: cannot show the player: {error}");
        }
    }

    fn tell_drawn(&self, player: &Player) {
        if player.drawn.get() && !self.told.replace(true) {
            self.event_sender.first_frame_drawn();
        }
    }

    /// Fits the picture into the view, and has the engine scale its frames to that many pixels.
    fn place(&self, player: &Player, picture: &Picture) -> Com<()> {
        let Some(fit) = Fit::new(self.size.get(), picture.size, self.props.borrow().fit) else {
            return Ok(());
        };
        player.engine.tell(Change::Size(fit.size));
        self.shown.place(fit.offset, fit.scale)
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        self.changed.set(changed).ok();
        let this = self.this.clone();
        Some(Box::new(move |wanted| {
            let this = this.clone();
            Box::pin(async move {
                let (to, picture) = async_channel::bounded(1);
                {
                    let view = this.upgrade()?;
                    let player = view.player.borrow();
                    let player = player.as_ref().filter(|player| view.has(player))?;
                    let size = [wanted.width.0, wanted.height.0].map(|side| side.max(1) as u32);
                    let fit = view.props.borrow().fit;
                    (player.engine).tell(Change::PictureForGlass(size, fit, to));
                }
                let taken = picture.recv().await.ok()?;
                if taken.again {
                    this.upgrade()?.changed();
                }
                taken.picture
            })
        }))
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if mask & VideoViewProps::PLAYER != 0 {
            self.let_go();
            if let Some(next) = live_inlays.get::<Player>(self.props.borrow().player) {
                self.take(next);
            }
            return Some(());
        }
        let player = self.player.borrow().clone();
        if let Some(player) = player.filter(|player| self.has(player)) {
            self.show(&player);
        }
        Some(())
    }

    fn before_view_removed(&self) {
        self.let_go();
    }

    fn reset_for_next_inlay(&self) {
        self.told.set(false);
    }

    /// Follows the props in a frame's changes. Far: it goes to the pool, and its next inlay sends all of its props.
    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        if proximity == ScreenProximity::Far {
            return self.let_go();
        }
        let player = self.player.borrow().clone();
        if let Some(player) = player.filter(|player| self.has(player)) {
            self.tell_drawn(&player);
        }
    }

    /// Windows has no picture in picture for an app's own video.
    fn run_command(&self, _: u16, _: &mut WireReader, _: &LiveInlays) -> Option<()> {
        log::warn!("inlay-video: Windows has no picture in picture");
        Some(())
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.size
            .set([size.width, size.height].map(|length| f64::from(f32::from(length) * scale)));
        let player = self.player.borrow().clone();
        // Not committed here: GPUI commits this frame's new place and clip with it.
        if let Some(player) = player.filter(|player| self.has(player))
            && let Some(picture) = &*player.picture.borrow()
            && let Err(error) = self.place(&player, picture)
        {
            log::error!("inlay-video: cannot resize: {error}");
        }
    }
}

/// How a picture fills a view: its size in device px, where that goes, and the stretch over it.
struct Fit {
    size: [u32; 2],
    offset: [f32; 2],
    scale: [f32; 2],
}

impl Fit {
    /// The engine keeps the video's shape in any size it is given, so `fill` stretches the fitted picture. `None` while
    /// either has no area.
    fn new(view: [f64; 2], video: [f64; 2], fit: VideoFit) -> Option<Self> {
        if view.iter().chain(&video).any(|length| *length < 1.) {
            return None;
        }
        let [across, down] = [view[0] / video[0], view[1] / video[1]];
        let ratio = match fit {
            VideoFit::Contain | VideoFit::Fill => across.min(down),
            VideoFit::Cover => across.max(down),
        };
        let size = video.map(|length| (length * ratio).round().max(1.));
        let scale = match fit {
            VideoFit::Contain | VideoFit::Cover => [1., 1.],
            VideoFit::Fill => [view[0] / size[0], view[1] / size[1]],
        };
        let offset = [0, 1].map(|axis| ((view[axis] - size[axis] * scale[axis]) / 2.).round());
        Some(Self {
            size: size.map(|length| length as u32),
            offset: offset.map(|length| length as f32),
            scale: scale.map(|factor| factor as f32),
        })
    }
}
