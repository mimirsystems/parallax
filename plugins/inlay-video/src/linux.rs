//! `player` and `video` on the system's GStreamer (docs/inlay-linux.md). A player's pipeline runs on a thread of its
//! own (linux/engine.rs) and hands its pictures straight to the view that shows it, so a frame of video costs GPUI
//! nothing.

mod engine;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use parallax::gpui::{App, Bounds, Pixels, Point, Size, Window, point, px, size};
use parallax_inlay::WireReader;
use parallax_inlay::linux::{self, Told, Worker, gst};
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass,
};

use crate::{VideoFit, VideoPlayerCommand, VideoPlayerProps, VideoViewProps};
use engine::{Change, Screen, Stage, Wake};

pub fn video_player(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    gst::available().map_err(|missing| {
        log::error!("inlay-video: no GStreamer on this system: {missing}");
        Error::NotSupportedOnThisTarget("video_player")
    })?;
    // A player without a picture would go on as if it showed one.
    linux::shows(window, cx).map_err(|why| {
        log::error!("inlay-video: {why}");
        Error::NotSupportedOnThisTarget("video_player")
    })?;
    let stage = Arc::<Stage>::default();
    let engine = {
        let formats = linux::gpu(window, cx).map_or_else(Vec::new, |gpu| gpu.formats);
        let stage = stage.clone();
        Worker::new("parallax-video", cx, move |changes, inbox| {
            engine::run(event_sender, stage, formats, inbox, &changes);
        })
    };
    Ok(Rc::new(Player {
        engine: engine.map_err(|error| Error::CreationFailed("video_player", error))?,
        stage,
        props: RefCell::default(),
    }))
}

pub fn video_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let (wake, woken) = async_channel::unbounded();
    let refused = wake.clone();
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => event_sender.first_frame_drawn(),
        // GStreamer's clock paces the pictures.
        Told::Next => {}
        Told::Refused => {
            refused.try_send(Wake::Refused).ok();
        }
    })
    .map_err(Error::WindowRefusedView)?;
    let view = Rc::new(View {
        screen: Screen {
            frames: shown.frames(),
            wake,
        },
        shown,
        props: RefCell::default(),
        player: RefCell::default(),
        part: Cell::new(WHOLE),
    });
    let alive = Rc::downgrade(&view);
    window
        .spawn(cx, async move |cx| {
            while let Ok(wake) = woken.recv().await {
                let Some(view) = alive.upgrade() else {
                    return;
                };
                match wake {
                    Wake::Place => drop(cx.update(|window, _| window.refresh())),
                    Wake::Refused => {
                        if let Some(player) = view.player.borrow().upgrade() {
                            player.engine.send(Change::Refused);
                        }
                    }
                }
            }
        })
        .detach();
    Ok(view)
}

/// The main thread's end of a player.
struct Player {
    engine: Worker<Change>,
    stage: Arc<Stage>,
    props: RefCell<VideoPlayerProps>,
}

impl InlayImplementedInRust for Player {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = Box::new(self.props.borrow().clone());
        self.engine.send(Change::Props(mask, props));
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let VideoPlayerCommand::SeekToSeconds(at) = VideoPlayerCommand::read_from(index, from)?;
        self.engine.send(Change::Seek(at));
        Some(())
    }
}

struct View {
    screen: Screen,
    shown: linux::View,
    props: RefCell<VideoViewProps>,
    /// Its object owns it: a view waiting in the pool must not keep it playing.
    player: RefCell<Weak<Player>>,
    /// The part of the picture that shows, as fractions.
    part: Cell<Bounds<f32>>,
}

impl View {
    /// The player's view before this one gets the picture back.
    fn let_go(&self) {
        if let Some(player) = self.player.take().upgrade() {
            player.stage.leave(&self.screen);
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn native_view_attached(&self, view: &parallax::gpui::NativeView) {
        self.shown.native_view_attached(view);
        self.shown.part(self.part.get());
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        Some(self.shown.picture_for_glass(changed))
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        // Props come after the frame that asked for the place they change.
        self.screen.wake.try_send(Wake::Place).ok();
        if mask & VideoViewProps::PLAYER == 0 {
            return Some(());
        }
        self.let_go();
        if let Some(next) = live_inlays.get::<Player>(self.props.borrow().player) {
            self.player.replace(Rc::downgrade(&next));
            next.stage.join(self.screen.clone());
        }
        Some(())
    }

    fn run_command(&self, _: u16, _: &mut WireReader, _: &LiveInlays) -> Option<()> {
        log::warn!("inlay-video: Wayland has no picture in picture for an app's own video");
        Some(())
    }

    /// Far: it goes to the pool, and its next inlay sends all of its props.
    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.shown.screen_proximity_changed(proximity);
        if proximity == ScreenProximity::Far {
            self.let_go();
        }
    }

    fn reset_for_next_inlay(&self) {
        self.shown.reset_for_next_inlay();
    }

    fn view_bounds_in_element(&self, room: Size<Pixels>) -> Bounds<Pixels> {
        let video = self
            .player
            .borrow()
            .upgrade()
            .and_then(|player| player.stage.size());
        let (place, part) = fit(self.props.borrow().fit, room, video);
        if self.part.replace(part) != part {
            self.shown.part(part);
        }
        place
    }
}

/// All of a picture.
const WHOLE: Bounds<f32> = Bounds {
    origin: point(0., 0.),
    size: size(1., 1.),
};

/// Where in `room` the view goes, and which part of the picture it shows. All of both until the video's size is known.
fn fit(
    fit: VideoFit,
    room: Size<Pixels>,
    video: Option<Size<f64>>,
) -> (Bounds<Pixels>, Bounds<f32>) {
    let whole = Bounds::new(Point::default(), room);
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let Some(video) = video.filter(|_| width > 0. && height > 0.) else {
        return (whole, WHOLE);
    };
    // The picture's width to the room's, at the same height.
    let ratio = (video.width / video.height) as f32 * height / width;
    // The share of each axis the narrower of the two takes of the other, centred.
    let share = |of: Size<f32>| {
        Bounds::new(
            point((1. - of.width) / 2., (1. - of.height) / 2.),
            size(of.width, of.height),
        )
    };
    match fit {
        VideoFit::Fill => (whole, WHOLE),
        VideoFit::Contain => {
            let share = share(size(ratio.min(1.), ratio.recip().min(1.)));
            let place = Bounds::new(
                point(px(share.origin.x * width), px(share.origin.y * height)),
                size(px(share.size.width * width), px(share.size.height * height)),
            );
            (place, WHOLE)
        }
        VideoFit::Cover => (whole, share(size(ratio.recip().min(1.), ratio.min(1.)))),
    }
}
