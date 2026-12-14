//! `camera` and `camera_preview` on getUserMedia and BarcodeDetector (docs/inlay-media-web.md). The camera owns the one
//! `<video>` its stream plays in; a preview is a box it moves into.
//!
//! The constraints, the turn to the other camera, torch and zoom as the track allows them, photos and code scanning are
//! ported from expo/expo packages/expo-camera/src/web/{WebUserMediaManager,WebCameraUtils,WebBarcodeScanner,
//! useWebCameraStream,useWebBarcodeScanner}.ts @ 0252412. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo).
//! MIT, see third_party/expo/LICENSE.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::{Array, Function, Object, Promise, Reflect};
use parallax::gpui::{App, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    TakePictureForGlass,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, HtmlVideoElement, MediaStream,
    MediaStreamTrack, Url,
};

use crate::{
    BarcodeFormat, CameraFacing, CameraPreviewProps, CameraSessionCommand, CameraSessionEvent,
    CameraSessionProps, ScannedBarcode,
};
use parallax_inlay::web::{self as dom, Listener, ObjectFit, VideoForGlass};

/// The spec's formats → BarcodeDetector's.
const FORMATS: [(BarcodeFormat, &str); 8] = [
    (BarcodeFormat::Qr, "qr_code"),
    (BarcodeFormat::Ean13, "ean_13"),
    (BarcodeFormat::Ean8, "ean_8"),
    (BarcodeFormat::Code128, "code_128"),
    (BarcodeFormat::Code39, "code_39"),
    (BarcodeFormat::Pdf417, "pdf417"),
    (BarcodeFormat::Aztec, "aztec"),
    (BarcodeFormat::DataMatrix, "data_matrix"),
];

/// The browser's errors in words. One without a row goes by its own.
const ERRORS: [(&str, &str); 3] = [
    (
        "NotAllowedError",
        "the page has no camera permission, or did not come over HTTPS",
    ),
    ("NotFoundError", "there is no camera"),
    ("NotReadableError", "another app has the camera"),
];

/// Between two looks for codes, in milliseconds.
const LOOK: f64 = 100.;

/// A code out of sight this long, in milliseconds, is a new one when it comes back.
const GONE: f64 = 1000.;

/// `readyState` from which the frame at the current time is there.
const HAVE_CURRENT_DATA: u16 = 2;

pub fn camera_session(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let style = format!("{};object-fit:cover", dom::FILL);
    let attributes = [
        ("playsinline", ""),
        ("autoplay", ""),
        ("muted", ""),
        ("style", style.as_str()),
    ];
    let video: HtmlVideoElement = dom::element("camera", "video", &attributes)?;
    // The attribute counts only in a page's own HTML.
    video.set_muted(true);
    dom::park(&video);
    Ok(Rc::new_cyclic(|this: &Weak<Camera>| {
        let first = this.clone();
        Camera {
            this: this.clone(),
            event_sender,
            _drawn: Listener::new(&video, "loadeddata", move |_| {
                if let Some(camera) = first.upgrade() {
                    camera.with_view(View::drawn);
                }
            }),
            video,
            props: RefCell::default(),
            life: RefCell::new(Life::Off),
            mirrored: Cell::new(false),
            turn: Cell::new(0),
            looks: Cell::new(0),
            views: RefCell::default(),
        }
    }))
}

pub fn camera_preview(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let place = dom::element("camera_preview", "div", &[("style", dom::FILL)])?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        place,
        camera: RefCell::default(),
        changed: OnceCell::new(),
    }))
}

struct Camera {
    this: Weak<Camera>,
    event_sender: InlayEventSender,
    video: HtmlVideoElement,
    props: RefCell<CameraSessionProps>,
    life: RefCell<Life>,
    /// People expect a mirror of themselves.
    mirrored: Cell<bool>,
    /// Counts what was asked of the browser: a stream that comes for an older turn is ended.
    turn: Cell<u32>,
    /// Counts the scans: an older one ends.
    looks: Cell<u32>,
    /// Its previews: the last one made has the picture, and the one before gets it back.
    views: RefCell<Vec<Weak<View>>>,
    _drawn: Listener,
}

enum Life {
    Off,
    /// The browser may be asking the person.
    Starting,
    On {
        light: Light,
        _ended: Listener,
    },
}

/// A running camera, whose light goes off with this.
struct Light(MediaStreamTrack);

impl Drop for Light {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Camera {
    fn fail(&self, error: &JsValue) {
        let name = dom::get(error, "name").as_string().unwrap_or_default();
        let why = ERRORS
            .iter()
            .find(|(row, _)| *row == name)
            .map_or_else(|| dom::message(error), |(_, why)| (*why).into());
        CameraSessionEvent::CameraFailed(why.into()).send_to_app(&self.event_sender);
    }

    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.views.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// Safari pauses a video that moves.
    fn play(&self) {
        if let Ok(plays) = self.video.play() {
            spawn_local(async move { drop(JsFuture::from(plays).await) });
        }
    }

    /// Brings the stream to what `facing` and `active` ask for.
    fn refresh(&self) {
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        let props = self.props.borrow().clone();
        // Before the next: a phone gives out one camera at a time.
        self.video.set_src_object(None);
        if !props.running {
            // Stop the scanner loop too, not just the stream: bump its turn so its next look ends.
            self.looks.set(self.looks.get() + 1);
            self.life.replace(Life::Off);
            return;
        }
        self.life.replace(Life::Starting);
        let this = self.this.clone();
        spawn_local(async move {
            let stream = open(props.facing).await;
            let Some(camera) = this.upgrade().filter(|camera| camera.turn.get() == turn) else {
                // Dropped, its light goes off.
                drop(stream);
                return;
            };
            if let Err(error) = stream.and_then(|(stream, light)| camera.show(&stream, light)) {
                camera.life.replace(Life::Off);
                camera.fail(&error);
            }
        });
    }

    fn show(&self, stream: &MediaStream, light: Light) -> Result<(), JsValue> {
        self.video.set_src_object(Some(stream));
        // A computer's camera doesn't say which way it looks, and faces people.
        let settings: JsValue = light.0.get_settings().into();
        let away = dom::get(&settings, "facingMode").as_string().as_deref() == Some("environment");
        self.mirrored.set(!away);
        let mirror = if away { "" } else { "scaleX(-1)" };
        self.video.style().set_property("transform", mirror)?;
        let this = self.this.clone();
        let ended = Listener::new(&light.0, "ended", move |_| {
            if let Some(camera) = this.upgrade() {
                camera.fail(&"the camera was taken away".into());
            }
        });
        self.life.replace(Life::On {
            light,
            _ended: ended,
        });
        self.tune();
        self.look();
        Ok(())
    }

    /// Torch and zoom, where the track has them: asking for what it has not is an error.
    fn tune(&self) {
        let Life::On { light, .. } = &*self.life.borrow() else {
            return;
        };
        let Light(track) = light;
        let props = self.props.borrow();
        let Ok(able) = dom::call(track, "getCapabilities", &[]) else {
            return;
        };
        let wanted = Object::new();
        let range = dom::get(&able, "zoom");
        if let (Some(least), Some(most)) = (
            dom::get(&range, "min").as_f64(),
            dom::get(&range, "max").as_f64(),
        ) {
            let zoom = props.zoom_factor.max(least).min(most);
            dom::set(&wanted, "zoom", &zoom.into());
        }
        if dom::get(&able, "torch").is_truthy() {
            dom::set(&wanted, "torch", &props.torch_on.into());
        }
        let constraints = Object::new();
        dom::set(&constraints, "advanced", &Array::of1(&wanted));
        let applied = dom::call(track, "applyConstraints", &[&constraints]);
        spawn_local(async move {
            let applied = match applied.map(JsValue::dyn_into::<Promise>) {
                Ok(Ok(promise)) => JsFuture::from(promise).await,
                other => other.map(|_| JsValue::UNDEFINED),
            };
            if let Err(error) = applied {
                log::warn!("inlay-camera: torch and zoom: {}", dom::message(&error));
            }
        });
    }

    /// Looks for codes until the stream, the formats or the camera go.
    fn look(&self) {
        let turn = self.looks.get() + 1;
        self.looks.set(turn);
        let wanted = self.props.borrow().scanned_barcode_formats.clone();
        if wanted.is_empty() || !matches!(*self.life.borrow(), Life::On { .. }) {
            return;
        }
        let detector = match detector(&wanted) {
            Ok(detector) => detector,
            Err(error) => return self.fail(&error),
        };
        let this = self.this.clone();
        spawn_local(async move {
            // Every code in sight and when it was last seen: each is told once, not once a look.
            let mut seen: HashMap<(usize, String), f64> = HashMap::new();
            loop {
                let looks = || this.upgrade().filter(|camera| camera.looks.get() == turn);
                let Some(camera) = looks() else { return };
                if !matches!(*camera.life.borrow(), Life::On { .. }) {
                    return;
                }
                let video = camera.video.clone();
                drop(camera);
                if video.ready_state() >= HAVE_CURRENT_DATA {
                    let found = detect(&detector, &video).await;
                    let Some(camera) = looks() else { return };
                    let found = match found {
                        Ok(found) => found,
                        Err(error) => return camera.fail(&error),
                    };
                    let now = js_sys::Date::now();
                    seen.retain(|_, last| now - *last <= GONE);
                    for (format, text) in found {
                        let code = ScannedBarcode {
                            format: FORMATS[format].0,
                            text: text.clone().into(),
                        };
                        if seen.insert((format, text), now).is_none() {
                            CameraSessionEvent::BarcodeScanned(code)
                                .send_to_app(&camera.event_sender);
                        }
                    }
                }
                dom::sleep(LOOK).await;
            }
        });
    }

    /// A JPEG of the frame that shows, as a `blob:` URL: a browser has no temporary directory.
    fn capture(&self) -> Result<(), JsValue> {
        let video = &self.video;
        if !matches!(*self.life.borrow(), Life::On { .. })
            || video.ready_state() < HAVE_CURRENT_DATA
        {
            return Err("the camera is not running".into());
        }
        let canvas: HtmlCanvasElement = dom::document()
            .ok_or("no document")?
            .create_element("canvas")?
            .dyn_into()?;
        let (width, height) = (video.video_width(), video.video_height());
        canvas.set_width(width);
        canvas.set_height(height);
        let context: CanvasRenderingContext2d =
            canvas.get_context("2d")?.ok_or("no canvas")?.dyn_into()?;
        context.draw_image_with_html_video_element(video, 0., 0.)?;
        let this = self.this.clone();
        let done = Closure::once_into_js(move |blob: Option<Blob>| {
            let Some(camera) = this.upgrade() else { return };
            let url = blob
                .ok_or_else(|| JsValue::from("no photo"))
                .and_then(|blob| Url::create_object_url_with_blob(&blob));
            match url {
                Ok(url) => {
                    CameraSessionEvent::PhotoCaptured(url.into()).send_to_app(&camera.event_sender)
                }
                Err(error) => camera.fail(&error),
            }
        });
        canvas.to_blob_with_type(done.unchecked_ref(), "image/jpeg")
    }
}

async fn open(facing: CameraFacing) -> Result<(MediaStream, Light), JsValue> {
    let devices = dom::get(
        &web_sys::window().ok_or("no window")?.navigator(),
        "mediaDevices",
    );
    if devices.is_undefined() {
        return Err("a browser gives the camera only to a page that came over HTTPS".into());
    }
    let mode = match facing {
        CameraFacing::Back => "environment",
        CameraFacing::Front => "user",
    };
    let wanted = Object::new();
    // A wish: a computer has one camera, and no other side.
    dom::set(&wanted, "ideal", &mode.into());
    let picture = Object::new();
    dom::set(&picture, "facingMode", &wanted);
    for (side, length) in [("width", 1920), ("height", 1080)] {
        let wanted = Object::new();
        dom::set(&wanted, "ideal", &length.into());
        dom::set(&picture, side, &wanted);
    }
    let constraints = Object::new();
    dom::set(&constraints, "video", &picture);
    dom::set(&constraints, "audio", &false.into());
    let asked: Promise = dom::call(&devices, "getUserMedia", &[&constraints])?.dyn_into()?;
    let stream: MediaStream = JsFuture::from(asked).await?.dyn_into()?;
    let track = stream.get_video_tracks().get(0).dyn_into()?;
    Ok((stream, Light(track)))
}

fn detector(wanted: &[BarcodeFormat]) -> Result<JsValue, JsValue> {
    let make: Function = dom::get(&js_sys::global(), "BarcodeDetector")
        .dyn_into()
        .map_err(|_| "this browser has no BarcodeDetector, and the page brings none")?;
    let formats: Array = FORMATS
        .iter()
        .filter(|(format, _)| wanted.contains(format))
        .map(|(_, name)| JsValue::from_str(name))
        .collect();
    let options = Object::new();
    dom::set(&options, "formats", &formats);
    Reflect::construct(&make, &Array::of1(&options))
}

/// The codes in the frame that shows: rows of [`FORMATS`], and their text.
async fn detect(
    detector: &JsValue,
    video: &HtmlVideoElement,
) -> Result<Vec<(usize, String)>, JsValue> {
    let asked: Promise = dom::call(detector, "detect", &[video])?.dyn_into()?;
    let found: Array = JsFuture::from(asked).await?.dyn_into()?;
    Ok(found
        .iter()
        .filter_map(|code| {
            let name = dom::get(&code, "format").as_string()?;
            let format = FORMATS.iter().position(|(_, row)| *row == name)?;
            Some((format, dom::get(&code, "rawValue").as_string()?))
        })
        .collect())
}

impl InlayImplementedInRust for Camera {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if mask & (CameraSessionProps::FACING | CameraSessionProps::RUNNING) != 0 {
            self.refresh();
            return Some(());
        }
        self.tune();
        if mask & CameraSessionProps::SCANNED_BARCODE_FORMATS != 0 {
            self.look();
        }
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let CameraSessionCommand::CapturePhoto = CameraSessionCommand::read_from(index, from)?;
        if let Err(error) = self.capture() {
            self.fail(&error);
        }
        Some(())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.video.set_src_object(None);
        self.video.remove();
    }
}

struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    /// The box; the camera's `<video>` is its one child while this view has it.
    place: HtmlElement,
    camera: RefCell<Option<Rc<Camera>>>,
    /// For the glass over it, once the view is in a window.
    changed: OnceCell<PictureForGlassChanged>,
}

impl View {
    /// The camera's picture comes here.
    fn show(&self, camera: &Camera) {
        dom::adopt(&self.place, &camera.video);
        camera.play();
        if camera.video.ready_state() >= HAVE_CURRENT_DATA {
            self.drawn();
        }
    }

    fn drawn(&self) {
        self.changed();
        self.event_sender.first_frame_drawn();
    }

    /// Something else shows here than the camera's next picture.
    fn changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed.send();
        }
    }

    /// Whether the camera's element is here: the last preview made has it.
    fn has(&self, camera: &Camera) -> bool {
        let views = camera.views.borrow();
        views.last().is_some_and(|last| last.ptr_eq(&self.this))
    }

    fn leave(&self) {
        let Some(camera) = self.camera.take() else {
            return;
        };
        let had = self.has(&camera);
        camera
            .views
            .borrow_mut()
            .retain(|view| !view.ptr_eq(&self.this));
        self.changed();
        if !had {
            return;
        }
        let before = camera.views.borrow().last().and_then(Weak::upgrade);
        match before {
            Some(view) => view.show(&camera),
            None => {
                dom::park(&camera.video);
                camera.play();
            }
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
            let camera = (view.camera.borrow().clone()).filter(|camera| view.has(camera))?;
            let mirrored = camera.mirrored.get();
            glass.take(&camera.video, ObjectFit::Cover, mirrored, wanted)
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
        // Its one prop: a change always has it.
        let mut props = CameraPreviewProps::default();
        props.read_changed(mask, from)?;
        self.leave();
        if let Some(camera) = live_inlays.get::<Camera>(props.session) {
            camera.views.borrow_mut().push(self.this.clone());
            self.camera.replace(Some(camera.clone()));
            self.show(&camera);
        }
        Some(())
    }

    /// While the box is still in the document: a video that leaves it stops, and scanning with it.
    fn before_view_removed(&self) {
        View::leave(self);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.leave();
    }
}
