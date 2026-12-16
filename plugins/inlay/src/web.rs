//! What the kinds' Rust on the web shares: elements, their listeners, and calls web-sys has no stable binding for
//! (docs/inlay-media-web.md).

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use js_sys::{Array, Function, Promise, Reflect};
use parallax::gpui::{DevicePixels, LiveImageFrame, Size};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Document, Event, EventTarget, HtmlCanvasElement, HtmlElement, HtmlMediaElement,
    HtmlVideoElement, Node,
};

use crate::{Error, PictureForGlassChanged};

/// Fills the slot GPUI gives a view.
pub const FILL: &str = "display:block;width:100%;height:100%;border:0";

pub fn document() -> Option<Document> {
    web_sys::window()?.document()
}

/// A new element of `kind`'s, in no document yet.
pub fn element<T: JsCast>(
    kind: &'static str,
    tag: &str,
    attributes: &[(&str, &str)],
) -> Result<T, Error> {
    let refused = |error: JsValue| Error::CreationFailed(kind, message(&error));
    let element = document()
        .ok_or_else(|| Error::CreationFailed(kind, "no document".into()))?
        .create_element(tag)
        .map_err(refused)?;
    for (name, value) in attributes {
        element.set_attribute(name, value).map_err(refused)?;
    }
    element
        .dyn_into()
        .map_err(|_| Error::CreationFailed(kind, format!("<{tag}> is something else here")))
}

/// What `InlayImplementedInRust::view` gives GPUI: the inlay keeps `element` for as long as it lives.
pub fn pointer(element: &HtmlElement) -> Option<NonNull<c_void>> {
    Some(NonNull::from(element).cast())
}

/// Moves `child` into `parent`, its state with it where the browser can (`moveBefore`): elsewhere a moved iframe loads
/// its page again and a video leaves picture in picture. A video plays on either way. Whether it kept its state.
pub fn adopt(parent: &Node, child: &Node) -> bool {
    // It refuses a node that enters or leaves the document.
    if call(parent, "moveBefore", &[child, &JsValue::NULL]).is_ok() {
        return true;
    }
    if let Err(error) = parent.append_child(child) {
        log::error!("inlay: cannot move an element: {}", message(&error));
    }
    false
}

/// Keeps an element no view shows in the page: only there does an iframe live and a video play on.
pub fn park(child: &Node) -> bool {
    let Some((document, body)) =
        document().and_then(|document| Some((document.clone(), document.body()?)))
    else {
        return false;
    };
    // One holder for every parked element, made by the first.
    let holder = match document.query_selector("body > parallax-parked") {
        Ok(Some(holder)) => holder,
        _ => {
            let Ok(holder) = document.create_element("parallax-parked") else {
                return false;
            };
            holder.set_attribute("style", "display:none").ok();
            body.append_child(&holder).ok();
            holder
        }
    };
    adopt(&holder, child)
}

/// Calls the method `name` of `object`, or fails as JavaScript does without one.
pub fn call(object: &JsValue, name: &str, arguments: &[&JsValue]) -> Result<JsValue, JsValue> {
    let method: Function = get(object, name)
        .dyn_into()
        .map_err(|_| JsValue::from_str(&format!("this browser has no {name}")))?;
    method.apply(object, &arguments.iter().copied().collect::<Array>())
}

/// A property; `undefined` where there is none.
pub fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

pub fn set(object: &JsValue, name: &str, value: &JsValue) {
    if let Err(error) = Reflect::set(object, &name.into(), value) {
        log::warn!("inlay: cannot set {name}: {}", message(&error));
    }
}

/// An error's `message`, or whatever else was thrown.
pub fn message(error: &JsValue) -> String {
    get(error, "message")
        .as_string()
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

pub async fn sleep(ms: f64) {
    let woken = Promise::new(&mut |resolve, _| {
        if let Some(page) = web_sys::window() {
            page.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32)
                .ok();
        }
    });
    JsFuture::from(woken).await.ok();
}

/// An event listener, removed when dropped.
pub struct Listener {
    target: EventTarget,
    event: &'static str,
    call: Closure<dyn Fn(Event)>,
}

impl Listener {
    pub fn new(target: &EventTarget, event: &'static str, call: impl Fn(Event) + 'static) -> Self {
        let call = Closure::new(call);
        if let Err(error) =
            target.add_event_listener_with_callback(event, call.as_ref().unchecked_ref())
        {
            log::warn!("inlay: cannot listen for {event}: {}", message(&error));
        }
        Self {
            target: target.clone(),
            event,
            call,
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.target
            .remove_event_listener_with_callback(self.event, self.call.as_ref().unchecked_ref())
            .ok();
    }
}

/// How an element's picture lies in its view, as CSS's `object-fit` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFit {
    Contain,
    Cover,
    Fill,
}

/// Small copies of what an element shows, for the glass over it: the browser makes them on the GPU.
#[derive(Default)]
struct SmallCopy(RefCell<Option<HtmlCanvasElement>>);

impl SmallCopy {
    /// `picture` (a `<video>` or `<canvas>`, `whole` pixels) as a view of the shape of `wanted` shows it.
    fn of(
        &self,
        picture: &JsValue,
        whole: [f64; 2],
        fit: ObjectFit,
        mirrored: bool,
        wanted: Size<DevicePixels>,
    ) -> Result<LiveImageFrame, JsValue> {
        let mut made = self.0.borrow_mut();
        let canvas = match made.take() {
            Some(canvas) => canvas,
            None => document()
                .ok_or("no document")?
                .create_element("canvas")?
                .dyn_into()?,
        };
        let canvas = made.insert(canvas);
        let sides = [wanted.width.0, wanted.height.0];
        if [canvas.width(), canvas.height()] != sides.map(|side| side as u32) {
            canvas.set_width(sides[0] as u32);
            canvas.set_height(sides[1] as u32);
        }
        let sides = sides.map(f64::from);
        let ratios = [sides[0] / whole[0], sides[1] / whole[1]];
        let ratios = match fit {
            ObjectFit::Contain => [ratios[0].min(ratios[1]); 2],
            ObjectFit::Cover => [ratios[0].max(ratios[1]); 2],
            ObjectFit::Fill => ratios,
        };
        let drawn = [whole[0] * ratios[0], whole[1] * ratios[1]];
        let context: JsValue = canvas.get_context("2d")?.ok_or("no 2D canvas")?.into();
        let (across, from) = if mirrored { (-1., sides[0]) } else { (1., 0.) };
        let numbers = |numbers: &[f64]| numbers.iter().map(|n| JsValue::from(*n)).collect();
        let draw = |name, first: Option<&JsValue>, rest: Vec<JsValue>| {
            let arguments: Vec<&JsValue> = first.into_iter().chain(&rest).collect();
            call(&context, name, &arguments)
        };
        draw(
            "setTransform",
            None,
            numbers(&[across, 0., 0., 1., from, 0.]),
        )?;
        draw("clearRect", None, numbers(&[0., 0., sides[0], sides[1]]))?;
        let corner = [(sides[0] - drawn[0]) / 2., (sides[1] - drawn[1]) / 2.];
        let place = [corner[0], corner[1], drawn[0], drawn[1]];
        draw("drawImage", Some(picture), numbers(&place))?;
        Ok(LiveImageFrame::from_web_source(canvas.clone()))
    }
}

/// Pictures of a `<video>` for the glass over it ([`InlayImplementedInRust::picture_for_glass`]), one for each picture it
/// plays. A video from another site that didn't come with CORS can't be read: the glass keeps its fallback colour.
///
/// [`InlayImplementedInRust::picture_for_glass`]: crate::InlayImplementedInRust::picture_for_glass
pub struct VideoForGlass {
    /// The video's address, and its copies: a canvas another site's picture was drawn on can never be read again.
    copies: RefCell<(String, SmallCopy)>,
    changed: PictureForGlassChanged,
    /// Where the video's next picture is asked for, so that two never are.
    asked: RefCell<Option<(HtmlVideoElement, JsValue)>>,
    played: Closure<dyn Fn()>,
}

impl VideoForGlass {
    pub fn new(changed: PictureForGlassChanged) -> Self {
        Self {
            copies: RefCell::default(),
            asked: RefCell::default(),
            played: Closure::new({
                let changed = changed.clone();
                move || changed.send()
            }),
            changed,
        }
    }

    /// The picture `video` shows now, as its view does.
    pub fn take(
        &self,
        video: &HtmlVideoElement,
        fit: ObjectFit,
        mirrored: bool,
        wanted: Size<DevicePixels>,
    ) -> Option<LiveImageFrame> {
        self.ask_no_more();
        // A browser without it gives one picture and, at the next change of the view, another.
        let asked = call(video, "requestVideoFrameCallback", &[self.played.as_ref()]);
        self.asked.replace(asked.ok().map(|id| (video.clone(), id)));
        let whole = [video.video_width(), video.video_height()];
        if video.ready_state() < HtmlMediaElement::HAVE_CURRENT_DATA || whole.contains(&0) {
            return None;
        }
        let (mut copies, address) = (self.copies.borrow_mut(), video.current_src());
        if copies.0 != address {
            let before = std::mem::replace(&mut *copies, (address, SmallCopy::default()));
            if !before.0.is_empty() {
                // No picture first: a renderer that refused the video before then looks at this one.
                self.changed.send();
                return None;
            }
        }
        let whole = whole.map(f64::from);
        let copy = copies.1.of(video, whole, fit, mirrored, wanted);
        copy.inspect_err(|error| log::warn!("inlay: no glass over a video: {}", message(error)))
            .ok()
    }

    fn ask_no_more(&self) {
        if let Some((video, id)) = self.asked.take() {
            call(&video, "cancelVideoFrameCallback", &[&id]).ok();
        }
    }
}

impl Drop for VideoForGlass {
    fn drop(&mut self) {
        self.ask_no_more();
    }
}

/// Pictures of a `<canvas>` whose owner draws with WebGL and keeps nothing (a map), for the glass over it: they are
/// copied right after it draws.
pub struct DrawnCanvasForGlass {
    copy: SmallCopy,
    changed: PictureForGlassChanged,
    /// Who waits for the next drawing.
    waiting: RefCell<Option<Waiting>>,
}

/// The size that is enough, and where the picture goes.
type Waiting = (
    Size<DevicePixels>,
    async_channel::Sender<Option<LiveImageFrame>>,
);

impl DrawnCanvasForGlass {
    pub fn new(changed: PictureForGlassChanged) -> Rc<Self> {
        Rc::new(Self {
            copy: SmallCopy::default(),
            changed,
            waiting: RefCell::default(),
        })
    }

    /// `canvas` was just drawn, in the same turn of the browser's event loop.
    pub fn drawn(&self, canvas: &HtmlCanvasElement) {
        // A drawing that was asked for is no change: else a map that stands still would draw for ever.
        let Some((wanted, taker)) = self.waiting.take() else {
            return self.changed.send();
        };
        let whole = [canvas.width(), canvas.height()].map(f64::from);
        let copy = (self.copy).of(canvas, whole, ObjectFit::Fill, false, wanted);
        let copy =
            copy.inspect_err(|error| log::warn!("inlay: no glass over a map: {}", message(error)));
        // Closed: the glass went in the meantime.
        taker.try_send(copy.ok()).ok();
    }

    /// The picture of the next drawing, which `draw_again` asks for.
    pub async fn take(
        self: Rc<Self>,
        wanted: Size<DevicePixels>,
        draw_again: impl FnOnce(),
    ) -> Option<LiveImageFrame> {
        let (taker, taken) = async_channel::bounded(1);
        self.waiting.replace(Some((wanted, taker)));
        draw_again();
        taken.recv().await.ok()?
    }
}
