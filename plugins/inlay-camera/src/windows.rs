//! `camera` and `camera_preview` on Media Foundation's source reader (docs/inlay-windows.md). The camera runs on a thread
//! of its own (windows/capture.rs), which draws its pictures into a swap chain; the preview shows that in a visual on
//! GPUI's DirectComposition device.

mod capture;
mod photo;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use parallax::gpui::{App, Bounds, Pixels, Size, Window, point, size};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    TakePictureForGlass, windows,
};

use crate::{CameraPreviewProps, CameraSessionCommand, CameraSessionProps};
use capture::{Capture, Order, Picture};

pub fn camera_session(
    event_sender: InlayEventSender,
    _: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let (pictures, pictured) = async_channel::unbounded();
    let capture = Capture::start(event_sender, pictures)
        .map_err(|error| Error::CreationFailed("camera_session", error.to_string()))?;
    let camera = Rc::new(Camera {
        capture,
        props: RefCell::default(),
        picture: RefCell::default(),
        shown: RefCell::default(),
    });
    let alive = Rc::downgrade(&camera);
    cx.spawn(async move |_| {
        // Ends with the camera's thread, whose end of the channel it is.
        while let Ok(picture) = pictured.recv().await {
            if let Some(camera) = alive.upgrade() {
                camera.picture.replace(Some(picture));
                camera.with_view(View::show);
            }
        }
    })
    .detach();
    Ok(camera)
}

pub fn camera_preview(
    event_sender: InlayEventSender,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let shown = windows::View::new("camera_preview", &event_sender, window)?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        shown,
        camera: RefCell::default(),
        size: Cell::default(),
    }))
}

/// The main thread's end of a camera.
struct Camera {
    capture: Capture,
    props: RefCell<CameraSessionProps>,
    /// What it draws into, once it has drawn.
    picture: RefCell<Option<Picture>>,
    /// The previews that showed it, last on top (the stack every other Windows inlay
    /// keeps): when the top one goes, the one beneath shows the camera again instead
    /// of the picture freezing on a view nobody updates any more.
    shown: RefCell<Vec<Weak<View>>>,
}

impl Camera {
    /// The top live preview still showing this camera, forgetting dead tops on the way down.
    fn foreground(&self) -> Option<Rc<View>> {
        let mut shown = self.shown.borrow_mut();
        while let Some(entry) = shown.last() {
            match entry.upgrade() {
                Some(view)
                    if view
                        .camera
                        .borrow()
                        .as_deref()
                        .is_some_and(|camera| std::ptr::eq(camera, self)) =>
                {
                    return Some(view);
                }
                _ => {
                    shown.pop();
                }
            }
        }
        None
    }

    fn forget(&self, view: &Weak<View>) {
        self.shown.borrow_mut().retain(|v| !Weak::ptr_eq(v, view));
    }

    fn with_view(&self, tell: impl FnOnce(&View, &Camera)) {
        if let Some(view) = self.foreground() {
            tell(&view, self);
        }
    }
}

impl InlayImplementedInRust for Camera {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        self.capture
            .tell(Order::Props(Box::new(self.props.borrow().clone())));
        // The zoom is the preview's scale.
        self.with_view(View::replace);
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let CameraSessionCommand::CapturePhoto = CameraSessionCommand::read_from(index, from)?;
        self.capture.tell(Order::Photo);
        Some(())
    }
}

struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    /// Holds the camera's swap chain.
    shown: windows::View,
    camera: RefCell<Option<Rc<Camera>>>,
    /// Device px.
    size: Cell<[f64; 2]>,
}

impl View {
    /// Shows `camera`'s swap chain, once it has one, which has a picture in it by then.
    fn show(&self, camera: &Camera) {
        let shown = camera.picture.borrow().as_ref().map(|picture| {
            self.shown.show_swap_chain(&picture.swap_chain)?;
            self.place(camera, picture)?;
            self.shown.commit()
        });
        match shown {
            None => {}
            Some(Ok(())) => self.event_sender.first_frame_drawn(),
            Some(Err(error)) => log::error!("inlay-camera: cannot show the camera: {error}"),
        }
    }

    /// Places it again, when its zoom changed.
    fn replace(&self, camera: &Camera) {
        if let Some(picture) = &*camera.picture.borrow()
            && let Err(error) = self
                .place(camera, picture)
                .and_then(|()| self.shown.commit())
        {
            log::error!("inlay-camera: {error}");
        }
    }

    /// Covers the view with the picture, zoomed about its centre; GPUI's clip crops it. A camera that faces the person
    /// shows them as a mirror does.
    fn place(&self, camera: &Camera, picture: &Picture) -> ::windows::core::Result<()> {
        let (view, pixels) = (self.size.get(), picture.size.map(f64::from));
        if view.iter().any(|length| *length < 1.) {
            return Ok(());
        }
        let scale =
            (view[0] / pixels[0]).max(view[1] / pixels[1]) * capture::zoom(&camera.props.borrow());
        let [x, y] = [0, 1].map(|axis| (view[axis] - pixels[axis] * scale) / 2.);
        let (x, across) = match picture.mirrored {
            true => (x + pixels[0] * scale, -scale),
            false => (x, scale),
        };
        let shown = [across * pixels[0], scale * pixels[1]];
        self.shown.part(Bounds::new(
            point((-x / shown[0]) as f32, (-y / shown[1]) as f32),
            size((view[0] / shown[0]) as f32, (view[1] / shown[1]) as f32),
        ));
        self.shown
            .place([x as f32, y as f32], [across as f32, scale as f32])
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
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
        // Its one prop: a change always has it.
        let mut props = CameraPreviewProps::default();
        props.read_changed(mask, from)?;
        let camera = live_inlays.get::<Camera>(props.session);
        // Leave the old camera's stack (another preview beneath resumes there),
        // then take this camera's top.
        if let Some(old) = self.camera.replace(camera.clone()).as_deref() {
            old.forget(&self.this);
        }
        if let Some(camera) = camera {
            camera.forget(&self.this);
            camera.shown.borrow_mut().push(self.this.clone());
            self.show(&camera);
        }
        Some(())
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.size
            .set([size.width, size.height].map(|length| f64::from(f32::from(length) * scale)));
        let camera = self.camera.borrow().clone();
        // Not committed here: GPUI commits this frame's new place and clip with it.
        if let Some(camera) = camera
            && let Some(picture) = &*camera.picture.borrow()
            && let Err(error) = self.place(&camera, picture)
        {
            log::error!("inlay-camera: cannot resize: {error}");
        }
    }
}
