//! macOS and iOS: the kinds are Swift (apple/), which decodes the batch. Its classes are looked up by their Objective-C
//! names at run time, so a binary built without them (a plain `cargo run`) links, and draws every kind's fallback.

use std::ffi::c_void;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_core_foundation::{CFRetained, CGSize};
use objc2_core_video::CVPixelBuffer;
use parallax::gpui::{App, LiveImage, LiveImageFrame, NativeView, Pixels, Size, Window, px, size};

use crate::Error;
use crate::host::{Message, SizeLimits};
use crate::kind::InlayKindSpec;
use crate::wire::{InlayId, Sent};

type Events = async_channel::Sender<Message>;

/// apple/Host.swift's `PLXInlayHost`; `None` in a binary built without it.
pub(crate) struct Host(Option<Retained<AnyObject>>);

/// apple/Runtime.swift's `Sink.Hear`: an event, from whatever thread it happened on.
unsafe extern "C" fn hear(
    events: *mut c_void,
    id: InlayId,
    generation: u32,
    index: u16,
    bytes: *const c_void,
    length: usize,
) {
    // SAFETY: the pointer `Host::new` leaked, which is a `Sender` for the app's life; a `Sender` is `Sync`.
    let events = unsafe { &*events.cast::<Events>() };
    let bytes = match bytes.is_null() {
        true => Vec::new(),
        // SAFETY: Swift passes `length` readable bytes, borrowed for this call.
        false => unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), length) }.to_vec(),
    };
    let sent = Sent {
        id,
        generation,
        index,
        bytes,
    };
    // Closed: the app is quitting, and nobody is left to hear it.
    events.try_send(Message::Event(sent)).ok();
}

/// The kind's generated Swift factory, when this binary has it.
fn factory(spec: &InlayKindSpec) -> Option<&'static AnyClass> {
    spec.apple_factory_class.and_then(AnyClass::get)
}

impl Host {
    pub fn new(events: Events) -> Self {
        let Some(class) = AnyClass::get(c"PLXInlayHost") else {
            log::info!("inlay: built without the plugins' Swift; every inlay draws its fallback");
            return Self(None);
        };
        let hear: unsafe extern "C" fn(*mut c_void, InlayId, u32, u16, *const c_void, usize) = hear;
        // Leaked: a view's background work may emit as long as the process runs. One per app.
        let context: *mut c_void = Box::into_raw(Box::new(events)).cast();
        // SAFETY: the class is Host.swift's, whose initialiser takes these two and returns a retained object; GPUI
        // runs on the main thread, as the class requires.
        let host = unsafe {
            let host: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![host, initWithHear: hear, context: context]
        };
        Self(Some(host))
    }

    pub fn supports(&self, spec: &InlayKindSpec) -> bool {
        self.0.is_some() && factory(spec).is_some()
    }

    pub fn create(
        &self,
        spec: &InlayKindSpec,
        id: InlayId,
        generation: u32,
        _: &mut Window,
        _: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        let (host, factory) = self
            .0
            .as_ref()
            .zip(factory(spec))
            .ok_or(Error::NotSupportedOnThisTarget(spec.name))?;
        // SAFETY: Host.swift's `create(_:id:generation:)`, on the main thread.
        let made: Bool =
            unsafe { msg_send![host, create: factory, id: id, generation: generation] };
        match made.as_bool() {
            true => Ok(self.raw(id)),
            false => Err(Error::CreationFailed(
                spec.name,
                format!("{} makes no inlay", factory.name().to_string_lossy()),
            )),
        }
    }

    pub fn apply(&self, batch: &[u8]) {
        if let Some(host) = &self.0 {
            let bytes: *const c_void = batch.as_ptr().cast();
            // SAFETY: Host.swift's `apply(_:length:)`, on the main thread; it only borrows the bytes.
            unsafe { msg_send![host, apply: bytes, length: batch.len()] }
        }
    }

    pub fn measure(
        &self,
        spec: &InlayKindSpec,
        props: &[u8],
        constraint: SizeLimits,
        window: &mut Window,
    ) -> Option<Size<Pixels>> {
        let (host, factory) = self.0.as_ref().zip(factory(spec))?;
        let limit =
            |limit: Option<Pixels>| limit.map_or(f64::INFINITY, |limit| f64::from(limit.as_f32()));
        let (width, height) = (limit(constraint.width), limit(constraint.height));
        let bytes: *const c_void = props.as_ptr().cast();
        // SAFETY: Host.swift's `measure(_:props:length:width:height:)`, on the main thread; it only borrows the bytes.
        let wanted: CGSize = unsafe {
            msg_send![
                host,
                measure: factory,
                props: bytes,
                length: props.len(),
                width: width,
                height: height,
            ]
        };
        // Whole device pixels, rounded up: a label a fraction short of its text ends in an ellipsis.
        let scale = f64::from(window.scale_factor());
        let snap =
            |length: f64, limit: f64| px(((length * scale).ceil() / scale).min(limit) as f32);
        (wanted.width.is_finite() && wanted.height.is_finite())
            .then(|| size(snap(wanted.width, width), snap(wanted.height, height)))
    }

    /// Glass over `id`'s `view` refracts the pictures Swift takes of it (apple/PictureForGlass.swift), for as long as
    /// there is glass over it.
    pub fn give_pictures_for_glass(&self, id: InlayId, view: &NativeView, cx: &mut App) {
        let Some(host) = self.0.clone() else {
            return;
        };
        let picture = LiveImage::new();
        view.set_picture_for_glass(Some(picture.clone()), cx);
        let show = {
            let picture = picture.clone();
            RcBlock::new(
                move |buffer: *mut CVPixelBuffer| match NonNull::new(buffer) {
                    // SAFETY: Swift lends a live buffer for this call; the frame keeps a reference of its own.
                    Some(buffer) => picture.show(LiveImageFrame::from_cv_pixel_buffer(unsafe {
                        CFRetained::retain(buffer)
                    })),
                    None => picture.clear(),
                },
            )
        };
        view.on_picture_for_glass_wanted(move |wanted, _, _| {
            let (width, height) = match wanted {
                Some(wanted) => (
                    f64::from(wanted.size.width.0),
                    f64::from(wanted.size.height.0),
                ),
                None => (0., 0.),
            };
            // SAFETY: Host.swift's `setPictureForGlass(_:size:show:)`, on the main thread; it copies the block.
            unsafe {
                msg_send![
                    &host,
                    setPictureForGlass: id,
                    size: CGSize { width, height },
                    show: &*show,
                ]
            }
        });
    }

    pub fn raw(&self, id: InlayId) -> Option<NonNull<c_void>> {
        // SAFETY: Host.swift's `raw(_:)`, on the main thread.
        let view: *mut c_void = unsafe { msg_send![self.0.as_ref()?, raw: id] };
        NonNull::new(view)
    }
}
