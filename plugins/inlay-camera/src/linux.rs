//! `camera` and `camera_preview` on the desktop's camera portal, PipeWire and GStreamer (docs/inlay-linux.md). The
//! camera runs on a thread of its own (linux/capture.rs) and hands its pictures straight to the preview's surface.

mod capture;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use parallax::gpui::{App, Bounds, NativeView, Pixels, Size, Window, point, size};
use parallax_inlay::WireReader;
use parallax_inlay::linux::{self, Told, Worker, gst};
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass,
};

use crate::{CameraPreviewProps, CameraSessionCommand, CameraSessionProps};
use capture::{Order, Screen, Stage};

pub fn camera_session(
    event_sender: InlayEventSender,
    _: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    gst::available().map_err(|missing| {
        log::error!("inlay-camera: no GStreamer on this system: {missing}");
        Error::NotSupportedOnThisTarget("camera_session")
    })?;
    let stage = Arc::<Stage>::default();
    let capture = {
        let (stage, background) = (stage.clone(), cx.background_executor().clone());
        Worker::new("parallax-camera", cx, move |orders, inbox| {
            capture::run(event_sender, stage, background, inbox, &orders);
        })
    };
    Ok(Rc::new(Camera {
        capture: capture.map_err(|error| Error::CreationFailed("camera_session", error))?,
        stage,
        props: RefCell::default(),
    }))
}

pub fn camera_preview(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => event_sender.first_frame_drawn(),
        // The camera paces the pictures, and they are never the GPU's.
        Told::Next | Told::Refused => {}
    })
    .map_err(Error::WindowRefusedView)?;
    let (wake, woken) = async_channel::unbounded();
    let view = Rc::new(View {
        screen: Screen {
            frames: shown.frames(),
            wake,
        },
        shown,
        camera: RefCell::default(),
        size: Cell::default(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        while woken.recv().await.is_ok() {
            let Some(view) = alive.upgrade() else {
                return;
            };
            view.place();
        }
    })
    .detach();
    Ok(view)
}

/// The main thread's end of a camera.
struct Camera {
    capture: Worker<Order>,
    stage: Arc<Stage>,
    props: RefCell<CameraSessionProps>,
}

impl InlayImplementedInRust for Camera {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = Box::new(self.props.borrow().clone());
        self.capture.send(Order::Props(props));
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        match CameraSessionCommand::read_from(index, from)? {
            CameraSessionCommand::CapturePhoto => self.capture.send(Order::Photo),
        }
        Some(())
    }
}

struct View {
    screen: Screen,
    shown: linux::View,
    /// Its object owns it.
    camera: RefCell<Weak<Camera>>,
    size: Cell<Size<Pixels>>,
}

impl View {
    /// Covers the view with the picture, zoomed about its centre.
    fn place(&self) {
        let Some(camera) = self.camera.borrow().upgrade() else {
            return;
        };
        let view = self.size.get().map(f32::from);
        let Some(picture) = camera
            .stage
            .size()
            .filter(|_| view.width > 0. && view.height > 0.)
        else {
            return;
        };
        // The view's shape to the picture's: the wider of the two shows the other's whole width.
        let ratio = view.width * picture.height as f32 / (view.height * picture.width as f32);
        let zoom = capture::zoom(&camera.props.borrow()) as f32;
        let part = size(ratio.min(1.) / zoom, ratio.recip().min(1.) / zoom);
        self.shown.part(Bounds::new(
            point((1. - part.width) / 2., (1. - part.height) / 2.),
            part,
        ));
    }
}

impl Drop for View {
    fn drop(&mut self) {
        if let Some(camera) = self.camera.take().upgrade() {
            camera.stage.leave(&self.screen);
        }
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn native_view_attached(&self, view: &NativeView) {
        self.shown.native_view_attached(view);
        self.place();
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
        let mut props = CameraPreviewProps::default();
        props.read_changed(mask, from)?;
        let next = live_inlays.get::<Camera>(props.session);
        let to = next.as_ref().map(Rc::downgrade).unwrap_or_default();
        if let Some(last) = self.camera.replace(to).upgrade() {
            last.stage.leave(&self.screen);
        }
        if let Some(next) = next {
            self.place();
            next.stage.join(&self.screen);
        }
        Some(())
    }

    /// Out of sight, the preview before this one has the picture; back, this one takes it again.
    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.shown.screen_proximity_changed(proximity);
        if let Some(camera) = self.camera.borrow().upgrade() {
            match proximity {
                ScreenProximity::Far => camera.stage.leave(&self.screen),
                ScreenProximity::Near | ScreenProximity::Visible => camera.stage.join(&self.screen),
            }
        }
    }

    fn view_resized(&self, size: Size<Pixels>, _: f32) {
        self.size.set(size);
        self.place();
    }
}
