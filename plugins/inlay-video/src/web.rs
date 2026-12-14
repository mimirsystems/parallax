//! `player`, `video` and `video_controls` on the browser's `<video>` (docs/inlay-media-web.md). The player owns the one
//! element; a view is a box the element moves into, so the player plays on without one.
//!
//! The status, buffered, first-frame, full-screen and picture-in-picture rules are ported from expo/expo
//! packages/expo-video/src/{VideoPlayer,VideoView}.web.tsx @ 0252412. Copyright (c) 2015-present 650 Industries, Inc.
//! (aka Expo). MIT, see third_party/expo/LICENSE.

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::{Object, Promise};
use parallax::gpui::{App, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayId, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlElement, HtmlVideoElement};

use crate::{
    PlaybackStatus, PlaybackTime, VideoFit, VideoPlayerCommand, VideoPlayerEvent, VideoPlayerProps,
    VideoSize, VideoViewCommand, VideoViewEvent, VideoViewProps, VideoViewWithControlsEvent,
    VideoViewWithControlsProps,
};
use parallax_inlay::web::{self as dom, Listener, ObjectFit, VideoForGlass};

/// `readyState` from which the frame at the current time is there.
const HAVE_CURRENT_DATA: u16 = 2;

pub fn video_player(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let attributes = [
        // No full screen of iOS's own on play.
        ("playsinline", ""),
        ("preload", "auto"),
        ("style", dom::FILL),
    ];
    let video: HtmlVideoElement = dom::element("player", "video", &attributes)?;
    dom::park(&video);
    let player = Rc::new_cyclic(|this: &Weak<Player>| Player {
        this: this.clone(),
        event_sender,
        props: RefCell::default(),
        status: Cell::new(None),
        views: RefCell::default(),
        ticks: Cell::new(0),
        _listeners: Player::listen(this, &video),
        video,
    });
    Ok(player)
}

pub fn video_view(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    View::make(
        "video",
        event_sender,
        Props::Picture(VideoViewProps::default()),
    )
}

pub fn video_view_with_controls(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    View::make(
        "video_controls",
        event_sender,
        Props::Controls(VideoViewWithControlsProps::default()),
    )
}

struct Player {
    this: Weak<Player>,
    event_sender: InlayEventSender,
    video: HtmlVideoElement,
    props: RefCell<VideoPlayerProps>,
    /// The last one told; none of this source yet.
    status: Cell<Option<PlaybackStatus>>,
    /// Its views: the last one made has the element, and the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    /// Counts the `time` loops: an older one ends.
    ticks: Cell<u32>,
    _listeners: Vec<Listener>,
}

type Does = fn(&Player);

/// What the element's events do. Extend with a row per event.
const EVENTS: [(&str, Does); 17] = [
    ("loadstart", |player| player.is(PlaybackStatus::Loading)),
    ("loadedmetadata", |player| {
        VideoPlayerEvent::VideoSizeChanged(VideoSize {
            width: player.video.video_width().into(),
            height: player.video.video_height().into(),
        })
        .send_to_app(&player.event_sender);
    }),
    ("loadeddata", |player| player.with_view(View::drawn)),
    ("canplay", |player| player.is(PlaybackStatus::Ready)),
    ("playing", |player| player.is(PlaybackStatus::Ready)),
    ("waiting", |player| player.is(PlaybackStatus::Buffering)),
    ("ended", |player| player.is(PlaybackStatus::Ended)),
    ("play", Player::turned),
    ("pause", Player::turned),
    ("seeked", Player::tell_time),
    ("error", |player| {
        let error = player.video.error();
        player.fail(&error.map_or_else(|| "Unknown player error".into(), |error| error.message()));
        // Told as a pause of its own, so that the app's `playing` tries again.
        player.video.pause().ok();
    }),
    // It waits for a key without another word. Protected streams want Media Source Extensions and a player on them.
    ("encrypted", |player| {
        player.fail("protected video does not play on the web");
    }),
    ("enterpictureinpicture", |player| {
        player.with_view(|view| view.picture_in_picture(true));
    }),
    ("leavepictureinpicture", |player| {
        player.with_view(|view| view.picture_in_picture(false));
    }),
    ("fullscreenchange", |player| {
        let full = dom::document().and_then(|document| document.fullscreen_element());
        let here = full.is_some_and(|element| element == ***player.video);
        player.with_view(|view| view.full_screen(here));
    }),
    // Safari's on the iPhone.
    ("webkitbeginfullscreen", |player| {
        player.with_view(|view| view.full_screen(true));
    }),
    ("webkitendfullscreen", |player| {
        player.with_view(|view| view.full_screen(false));
    }),
];

impl Player {
    fn listen(this: &Weak<Self>, video: &HtmlVideoElement) -> Vec<Listener> {
        let on = |target: &web_sys::EventTarget, event, does: Does| {
            let this = this.clone();
            Listener::new(target, event, move |_| {
                if let Some(player) = this.upgrade() {
                    does(&player);
                }
            })
        };
        let hidden =
            dom::document().map(|document| on(&document, "visibilitychange", Player::play));
        EVENTS
            .iter()
            .map(|(event, does)| on(video, event, *does))
            .chain(hidden)
            .collect()
    }

    fn is(&self, status: PlaybackStatus) {
        if self.status.replace(Some(status)) != Some(status) {
            VideoPlayerEvent::PlaybackStatusChanged(status).send_to_app(&self.event_sender);
        }
    }

    fn fail(&self, why: &str) {
        VideoPlayerEvent::PlaybackFailed(why.to_owned().into()).send_to_app(&self.event_sender);
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// Whether it should be heard now: a page nobody sees plays on only when the app asked for it.
    fn wanted(&self) -> bool {
        let props = self.props.borrow();
        let hidden = dom::document().is_some_and(|document| document.hidden());
        props.playing && (props.plays_in_background || !hidden)
    }

    /// Brings the element to [`wanted`](Self::wanted).
    fn play(&self) {
        let wanted = self.wanted();
        if wanted != self.video.paused() {
            return;
        }
        if !wanted {
            self.video.pause().ok();
            return;
        }
        let Ok(started) = self.video.play() else {
            return;
        };
        let this = self.this.clone();
        spawn_local(async move {
            let refused = JsFuture::from(started).await.is_err();
            // A page plays no sound before the person has touched it. Another source, or a pause, ends the promise too;
            // the element is as the app wants it then.
            if refused && let Some(player) = this.upgrade() {
                player.turned();
            }
        });
    }

    /// It started or stopped: told when the app did not ask for it (the browser's controls, media keys, its end).
    fn turned(&self) {
        let plays = !self.video.paused();
        if plays == self.wanted() {
            return;
        }
        self.props.borrow_mut().playing = plays;
        VideoPlayerEvent::PlayingChangedBySystem(plays).send_to_app(&self.event_sender);
    }

    fn tell_time(&self) {
        let at = self.video.current_time();
        let duration = self.video.duration();
        let ranges = self.video.buffered();
        let buffered = (0..ranges.length())
            .filter_map(|range| Some((ranges.start(range).ok()?, ranges.end(range).ok()?)))
            .find(|(start, end)| *start <= at && at <= *end)
            .map_or(0., |(_, end)| end);
        let time = PlaybackTime {
            position_seconds: at,
            // Infinite for a live stream, NaN before it is known.
            duration_seconds: if duration.is_finite() { duration } else { 0. },
            buffered_seconds: buffered,
        };
        VideoPlayerEvent::PlaybackTimeUpdated(time).send_to_app(&self.event_sender);
    }

    fn tick(&self) {
        let turn = self.ticks.get() + 1;
        self.ticks.set(turn);
        let every = self.props.borrow().seconds_between_time_updates * 1000.;
        if every <= 0. {
            return;
        }
        let this = self.this.clone();
        spawn_local(async move {
            loop {
                dom::sleep(every).await;
                let Some(player) = this.upgrade().filter(|player| player.ticks.get() == turn)
                else {
                    return;
                };
                if !player.video.paused() {
                    player.tell_time();
                }
            }
        });
    }

    fn load(&self, props: &VideoPlayerProps) {
        self.status.set(None);
        if props.media_address.is_empty() {
            self.video.remove_attribute("src").ok();
        } else {
            self.video.set_src(&props.media_address);
        }
        self.video.load();
        self.with_view(View::changed);
        if !props.http_headers.is_empty() {
            log::warn!("inlay-video: a browser sends no headers of the app's with a video");
        }
    }

    /// What the browser's media controls show.
    fn name(&self, props: &VideoPlayerProps) {
        let Some(session) =
            web_sys::window().map(|page| dom::get(&page.navigator(), "mediaSession"))
        else {
            return;
        };
        let metadata = dom::get(&js_sys::global(), "MediaMetadata").dyn_into::<js_sys::Function>();
        let (false, Ok(metadata)) = (session.is_undefined(), metadata) else {
            return;
        };
        let names = Object::new();
        dom::set(&names, "title", &props.now_playing_title.as_ref().into());
        dom::set(&names, "artist", &props.now_playing_artist.as_ref().into());
        if let Ok(named) = js_sys::Reflect::construct(&metadata, &js_sys::Array::of1(&names)) {
            dom::set(&session, "metadata", &named);
        }
    }
}

impl InlayImplementedInRust for Player {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let named = |props: &VideoPlayerProps| {
            !(props.now_playing_title.is_empty() && props.now_playing_artist.is_empty())
        };
        let was_named = named(&self.props.borrow());
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = self.props.borrow().clone();
        if mask & VideoPlayerProps::MEDIA_ADDRESS != 0 {
            self.load(&props);
        } else if mask & VideoPlayerProps::PLAYING != 0
            && props.playing
            && self.video.error().is_some()
        {
            // Failed: again, from where it stood. One that ended starts over by itself.
            let at = self.video.current_time();
            self.load(&props);
            self.video.set_current_time(at);
        }
        self.video.set_muted(props.muted);
        // Each throws at a number it can't take (NaN, a rate past the browser's), which web-sys doesn't catch.
        let numbers = [
            ("volume", props.volume.clamp(0., 1.)),
            // A load goes back to the default one.
            ("defaultPlaybackRate", props.playback_rate),
            ("playbackRate", props.playback_rate),
        ];
        for (name, number) in numbers {
            dom::set(&self.video, name, &number.into());
        }
        self.video.set_loop(props.looping);
        if mask & (VideoPlayerProps::NOW_PLAYING_TITLE | VideoPlayerProps::NOW_PLAYING_ARTIST) != 0
            // A player that never had a name leaves the page's one set of controls to the one that has.
            && (was_named || named(&props))
        {
            self.name(&props);
        }
        if mask & VideoPlayerProps::SECONDS_BETWEEN_TIME_UPDATES != 0 {
            self.tick();
        }
        self.play();
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let VideoPlayerCommand::SeekToSeconds(at) = VideoPlayerCommand::read_from(index, from)?;
        // As in `apply`: it throws.
        dom::set(&self.video, "currentTime", &at.into());
        Some(())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.video.pause().ok();
        // Ends the download and frees the decoder, which a browser keeps for a removed element.
        self.video.remove_attribute("src").ok();
        self.video.load();
        self.video.remove();
    }
}

/// A view's kind, with its props.
enum Props {
    /// `video`: under the app's own controls.
    Picture(VideoViewProps),
    /// `video_controls`: with the browser's.
    Controls(VideoViewWithControlsProps),
}

impl Props {
    /// Whether the change names a player. `None` when it does not decode.
    fn read_changed(&mut self, mask: u64, from: &mut WireReader) -> Option<bool> {
        Some(match self {
            Self::Picture(props) => {
                props.read_changed(mask, from)?;
                mask & VideoViewProps::PLAYER != 0
            }
            Self::Controls(props) => {
                props.read_changed(mask, from)?;
                mask & VideoViewWithControlsProps::PLAYER != 0
            }
        })
    }

    fn fit(&self) -> VideoFit {
        match self {
            Self::Picture(props) => props.fit,
            Self::Controls(props) => props.fit,
        }
    }

    fn player(&self) -> InlayId {
        match self {
            Self::Picture(props) => props.player,
            Self::Controls(props) => props.player,
        }
    }
}

struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    /// The box; the player's element is its one child while this view has it.
    place: HtmlElement,
    props: RefCell<Props>,
    player: RefCell<Option<Rc<Player>>>,
    /// For the glass over it, once the view is in a window.
    changed: OnceCell<PictureForGlassChanged>,
}

impl View {
    fn make(
        kind: &'static str,
        event_sender: InlayEventSender,
        props: Props,
    ) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
        let place = dom::element(kind, "div", &[("style", dom::FILL)])?;
        Ok(Rc::new_cyclic(|this| Self {
            this: this.clone(),
            event_sender,
            place,
            props: RefCell::new(props),
            player: RefCell::default(),
            changed: OnceCell::new(),
        }))
    }

    fn take(&self, player: Option<Rc<Player>>) {
        if let Some(player) = &player {
            player.views.borrow_mut().push(self.this.clone());
        }
        self.player.replace(player);
        self.show();
    }

    /// The player's element comes here, and its first frame is told.
    fn show(&self) {
        let player = self.player.borrow().clone();
        let Some(player) = player else { return };
        dom::adopt(&self.place, &player.video);
        let controls = matches!(*self.props.borrow(), Props::Controls(_));
        player.video.set_controls(controls);
        self.dress(&player);
        // Safari pauses a video that moves.
        player.play();
        if player.video.ready_state() >= HAVE_CURRENT_DATA {
            self.drawn();
        }
    }

    fn dress(&self, player: &Player) {
        let auto = match &*self.props.borrow() {
            Props::Picture(props) => props.auto_picture_in_picture,
            Props::Controls(_) => false,
        };
        let fit = match self.props.borrow().fit() {
            VideoFit::Contain => "contain",
            VideoFit::Cover => "cover",
            VideoFit::Fill => "fill",
        };
        player.video.style().set_property("object-fit", fit).ok();
        // Safari's; other browsers have nothing that starts it without the person.
        dom::set(&player.video, "autoPictureInPicture", &auto.into());
        self.changed();
    }

    /// Something else shows here than the video's next picture.
    fn changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed.send();
        }
    }

    /// Whether the player's element is here: the last view made has it.
    fn has(&self, player: &Player) -> bool {
        let views = player.views.borrow();
        views.last().is_some_and(|last| last.ptr_eq(&self.this))
    }

    fn leave(&self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let had = self.has(&player);
        player
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        self.changed();
        if !had {
            return;
        }
        let before = player.views.borrow().last().and_then(Weak::upgrade);
        match before {
            Some(view) => view.show(),
            None => drop(dom::park(&player.video)),
        }
    }

    fn drawn(&self) {
        self.changed();
        self.event_sender.first_frame_drawn();
    }

    fn picture_in_picture(&self, on: bool) {
        if let Props::Picture(_) = &*self.props.borrow() {
            VideoViewEvent::PictureInPictureChanged(on).send_to_app(&self.event_sender);
        }
    }

    fn full_screen(&self, on: bool) {
        if let Props::Controls(_) = &*self.props.borrow() {
            VideoViewWithControlsEvent::FullScreenChanged(on).send_to_app(&self.event_sender);
        }
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        self.changed.set(changed.clone()).ok();
        let (this, glass) = (self.this.clone(), VideoForGlass::new(changed));
        let take = move |view: Rc<Self>, wanted| {
            let player = (view.player.borrow().clone()).filter(|player| view.has(player))?;
            let fit = match view.props.borrow().fit() {
                VideoFit::Contain => ObjectFit::Contain,
                VideoFit::Cover => ObjectFit::Cover,
                VideoFit::Fill => ObjectFit::Fill,
            };
            glass.take(&player.video, fit, false, wanted)
        };
        Some(Box::new(move |wanted| {
            let picture = this.upgrade().and_then(|view| take(view, wanted));
            Box::pin(std::future::ready(picture))
        }))
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        let another = self.props.borrow_mut().read_changed(mask, from)?;
        if another {
            self.leave();
            let player = live_inlays.get(self.props.borrow().player());
            self.take(player);
        } else if let Some(player) = &*self.player.borrow() {
            self.dress(player);
        }
        Some(())
    }

    /// Out of sight is back in the pool: the player goes to its other view, or with its last handle. The next inlay
    /// sends its own.
    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        if proximity == ScreenProximity::Far {
            View::leave(self);
        }
    }

    fn before_view_removed(&self) {
        View::leave(self);
    }

    /// `video_view`'s: `video_view_with_controls` has none.
    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let command = VideoViewCommand::read_from(index, from)?;
        let Some(player) = self.player.borrow().clone() else {
            return Some(());
        };
        let asked = match command {
            VideoViewCommand::EnterPictureInPicture => {
                dom::call(&player.video, "requestPictureInPicture", &[])
            }
            VideoViewCommand::ExitPictureInPicture => dom::document()
                .map_or(Ok(JsValue::UNDEFINED), |document| {
                    dom::call(&document, "exitPictureInPicture", &[])
                }),
        };
        spawn_local(async move {
            let done = match asked.map(JsValue::dyn_into::<Promise>) {
                Ok(Ok(promise)) => JsFuture::from(promise).await.map(drop),
                Ok(Err(_)) => Ok(()),
                Err(error) => Err(error),
            };
            // It must follow the person's click, and `exit` fails with none open.
            if let Err(error) = done {
                log::warn!("inlay-video: picture in picture: {}", dom::message(&error));
            }
        });
        Some(())
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.leave();
    }
}
