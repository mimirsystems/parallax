//! The OS side, one module per target (`target`). Each has the same items:
//!
//! - `Host::new(events)`: once per app, on the main thread.
//! - `Host::supports(spec)`: whether this binary can make the kind.
//! - `Host::create(spec, id, generation, window, cx)`: makes it; the pointer `NativeView::new` takes, or `None` for an
//!   object (a kind with no view).
//! - `Host::apply(batch)`: one frame's changes, one crossing (wire.rs).
//! - `Host::measure(spec, props, width, height, window)`: the size a view with exactly these props (full mask) wants;
//!   a `None` constraint is unbounded. Synchronous, inside layout, and it may emit nothing.
//! - `Host::raw(id)`: the OS view itself, for `Inlay::on_native_view_attached`.
//!
//! A new target: a module with the same items and its row here.

use std::any::Any;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use parallax::gpui::{
    App, Bounds, FocusHandle, NativeView, NativeViewFocusExit, NativeViewTabStops, Pixels, Point,
    ScrollTowards, SharedString, Size, Window,
};

use crate::life::ScreenProximity;
use crate::picture_for_glass::{PictureForGlassChanged, TakePictureForGlass};
use crate::value::{WireReader, WireValue};
use crate::wire::{InlayId, Sent, event};

#[cfg_attr(any(target_os = "macos", target_os = "ios"), path = "host/apple.rs")]
#[cfg_attr(target_os = "android", path = "host/android.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "ios", target_os = "android")),
    path = "host/rust.rs"
)]
mod target;

pub(crate) use target::Host;

/// A width or height limit per axis; `None` is unbounded.
pub type SizeLimits = Size<Option<Pixels>>;

/// Sends a view's events to the engine, from any thread.
#[derive(Clone)]
pub struct InlayEventSender {
    id: InlayId,
    generation: Arc<AtomicU32>,
    events: async_channel::Sender<Message>,
}

/// What wakes the engine outside a frame.
pub(crate) enum Message {
    Event(Sent),
    /// An inlay or object was dropped: the batch has its op.
    Flush,
}

impl InlayEventSender {
    // Swift and Kotlin send their own events; only the Rust host makes these.
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
    pub(crate) fn new(id: InlayId, events: async_channel::Sender<Message>) -> Self {
        Self {
            id,
            generation: Arc::default(),
            events,
        }
    }

    /// The view goes from the pool to another inlay.
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
    pub(crate) fn set_generation(&self, generation: u32) {
        self.generation.store(generation, Ordering::Relaxed);
    }

    /// The view's or object's number, never used again: what a kind whose own thread serves many names it by. Not 0.
    pub fn inlay_id(&self) -> InlayId {
        self.id
    }

    pub fn first_frame_drawn(&self) {
        self.send_event(event::FIRST_FRAME_DRAWN, Vec::new());
    }

    /// What the view is composited with is gone (a lost GPU device): the inlay gets another view.
    pub fn graphics_device_lost(&self) {
        self.send_event(event::GRAPHICS_DEVICE_LOST, Vec::new());
    }

    /// The view cannot go on: its inlay shows its placeholder again.
    pub fn view_failed(&self, why: impl Into<SharedString>) {
        let mut bytes = Vec::new();
        why.into().write_to(&mut bytes);
        self.send_event(event::FAILED, bytes);
    }

    /// Tab went past this end of a view whose parts are Tab stops
    /// ([`tab_stops`](InlayImplementedInRust::tab_stops)): the keyboard goes on to the window's next or previous stop.
    pub fn tab_went_past_end(&self, end: NativeViewFocusExit) {
        let mut bytes = Vec::new();
        (end == NativeViewFocusExit::PastLastPart).write_to(&mut bytes);
        self.send_event(event::TAB_WENT_PAST_END, bytes);
    }

    /// Event `index`, its values already put in `bytes`: what a kind's generated `…Event::send_to_app` calls.
    #[doc(hidden)]
    pub fn send_event(&self, index: u16, bytes: Vec<u8>) {
        let sent = Sent {
            id: self.id,
            generation: self.generation.load(Ordering::Relaxed),
            index,
            bytes,
        };
        // Closed: the app is quitting, and nobody is left to hear it.
        self.events.try_send(Message::Event(sent)).ok();
    }
}

/// A kind implemented in Rust, for targets whose native code is Rust (Windows, Linux, the web). Called on the main
/// thread; interior mutability is the implementation's. Its spec's generated `…Props::read_changed`,
/// `…Command::read_from` and `…Event::send_to_app` do the reading and telling.
pub trait InlayImplementedInRust: Any {
    /// What `NativeView::new` takes on this target. An object has none.
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        None
    }
    /// GPUI took the view: on Wayland, where its buffers go. The handle is the engine's, so keep no clone.
    fn native_view_attached(&self, _: &NativeView) {}
    /// A change's props, for `…Props::read_changed`. `None` when they do not decode, which the engine logs.
    fn apply_props(
        &self,
        mask: u64,
        props: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()>;
    /// For `…Command::read_from`; `None` as in [`apply_props`](Self::apply_props). A kind without commands is never
    /// sent one.
    fn run_command(&self, _index: u16, _arguments: &mut WireReader, _: &LiveInlays) -> Option<()> {
        None
    }
    /// `Visible` comes again when GPUI shows a view it had left out of a frame.
    fn screen_proximity_changed(&self, _: ScreenProximity) {}
    /// Forget what the last inlay left: scroll, focus, highlights.
    fn reset_for_next_inlay(&self) {}
    /// Where the view goes in its inlay's element, which is `element_size`: a picture that keeps its shape leaves bars,
    /// where the app's own background shows. Called inside layout, before this frame's props: refresh the window when
    /// the answer changes.
    fn view_bounds_in_element(&self, element_size: Size<Pixels>) -> Bounds<Pixels> {
        Bounds::new(Point::default(), element_size)
    }
    /// The view is about to leave the window for good: take out of it what must live on (the page of a session). It is
    /// dropped at the end of the frame.
    fn before_view_removed(&self) {}
    /// The view was laid out at this size, at the window's scale factor. Called inside layout when either changes, and
    /// before the first props: keep it, emit nothing.
    fn view_resized(&self, _: Size<Pixels>, _scale: f32) {}
    /// Its top left in the window, for the popups it opens itself. Called as [`view_resized`](Self::view_resized) is.
    fn view_moved(&self, _: Point<Pixels>, _scale: f32) {}
    /// How a picture of the view is taken, for glass the app paints over it: GPUI can't read the view itself. Asked once,
    /// after [`native_view_attached`](Self::native_view_attached); `changed` is for whenever the view shows something new.
    /// Without one the glass has its fallback colour over the view.
    fn picture_for_glass(&self, _changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        None
    }
    /// How Tab treats the view where the app forwards its keys (Windows, Wayland; docs/native-view-focus.md), asked once.
    /// The default goes past it. `OneTabStop` for a view that takes keys, and `PartsAreTabStops` for one that moves Tab
    /// among its own parts and says when it passed an end
    /// ([`InlayEventSender::tab_went_past_end`]).
    fn tab_stops(&self) -> NativeViewTabStops {
        NativeViewTabStops::FoundByPlatform
    }
    /// The view has the window's keyboard, or lost it.
    fn keyboard_focus_changed(&self, _: bool) {}
    /// Its element is painted: the cursor over it, while the pointer is the view's, and the input handler for its
    /// keyboard `focus` go to GPUI here, each frame. Refresh the window when they change.
    fn set_cursor_and_text_input(&self, _focus: &FocusHandle, _: &mut Window, _: &mut App) {}
    /// Whether what the view shows can still scroll towards an edge. Asked as a scroll over a `SharedWithPage` view
    /// starts, along an axis not in its `drags_kept_by_view`: the view has the whole scroll if it can, else the page
    /// around it. Answer from what is known already ([`ScrollableEdges`](crate::ScrollableEdges)).
    fn can_scroll_towards(&self, _: ScrollTowards) -> bool {
        false
    }
    /// Key events while the view has the keyboard focus, and unless its policy is `PageOnly` the pointer's: mouse (a
    /// button pressed on the view keeps it until the release, wherever the pointer goes), scrolls and pinches, their
    /// positions relative to the view. True when the view used it: what is around the view, key bindings included, then
    /// doesn't hear it. Around a `ViewOnly` view nothing hears a press, scroll or pinch either way.
    fn handle_input(&self, _: &parallax::gpui::PlatformInput) -> bool {
        false
    }
}

/// The views and objects alive now, by id: how a video view finds the player its handle prop names.
#[derive(Default)]
pub struct LiveInlays(pub(crate) HashMap<InlayId, Rc<dyn InlayImplementedInRust>>);

impl LiveInlays {
    pub fn get<T: InlayImplementedInRust>(&self, id: InlayId) -> Option<Rc<T>> {
        let inlay: Rc<dyn Any> = self.0.get(&id)?.clone();
        inlay.downcast().ok()
    }
}
