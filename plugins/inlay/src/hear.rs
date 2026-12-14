//! A Rust-hosted view's size, place, focus and input. The window hears the input over such a view (Windows, Wayland:
//! `NativeViewInputSupport::ForwardedByApp`), so the view's element passes it on: of the pointer's what its
//! `NativeViewPointerInput` grants it (nothing, what it can use, or all of it), and the keys whenever it has the focus.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use parallax::gpui::{
    App, Bounds, DispatchPhase, Div, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, NativeView, NativeViewPointerInput,
    ParentElement as _, PinchEvent, Pixels, PlatformInput, Point, RenderOnce, ScrollEvent,
    StatefulInteractiveElement as _, Styled as _, Window, canvas,
};

use crate::host::InlayImplementedInRust;

/// `view`'s element, telling `rust` what happens to it.
#[derive(IntoElement)]
pub(crate) struct Heard {
    pub element: Div,
    pub view: NativeView,
    pub rust: Rc<dyn InlayImplementedInRust>,
    pub pointer_input: NativeViewPointerInput,
}

/// What the view was last told, kept while its element is.
#[derive(Default)]
struct Told {
    /// The view that was told: an inlay that gets another one tells it everything. Held, so that no other view can get
    /// its address.
    view: RefCell<Option<Weak<dyn InlayImplementedInRust>>>,
    placed: Cell<Option<Placed>>,
    focused: Cell<bool>,
    /// Whether the pointer was the view's to hear.
    takes_pointer: Cell<bool>,
    /// Whether the view heard the pointer since it last heard it leave: it leaves once.
    inside: Cell<bool>,
    /// The buttons pressed on the view and still down: until the last is released it hears the pointer everywhere.
    held: RefCell<Vec<MouseButton>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    bounds: Bounds<Pixels>,
    scale: f32,
}

/// The view and what it was told.
struct Ear {
    rust: Rc<dyn InlayImplementedInRust>,
    told: Rc<Told>,
}

impl Ear {
    fn place(&self, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
        let scale = window.scale_factor();
        let before = self.told.placed.replace(Some(Placed { bounds, scale }));
        let view = Rc::downgrade(&self.rust);
        let told = self.told.view.replace(Some(view.clone()));
        let same = before.filter(|_| told.as_ref().is_some_and(|told| told.ptr_eq(&view)));
        if same.is_none() {
            // A press ends with the view it went down on, if that one is still kept: the new one never saw it.
            let held = self.told.held.take();
            let pressed = told.and_then(|told| told.upgrade());
            if let Some(rust) = pressed.filter(|_| !held.is_empty()) {
                let told = self.told.clone();
                Ear { rust, told }.end_press(held, window, cx);
            }
        }
        if same.is_none_or(|before| (before.bounds.size, before.scale) != (bounds.size, scale)) {
            self.rust.view_resized(bounds.size, scale);
        }
        if same.is_none_or(|before| (before.bounds.origin, before.scale) != (bounds.origin, scale))
        {
            self.rust.view_moved(bounds.origin, scale);
        }
    }

    /// After this frame: the OS may answer a focus change with messages of its own, which GPUI must be able to take.
    fn focus(&self, focused: bool, cx: &mut App) {
        if self.told.focused.replace(focused) != focused {
            let rust = self.rust.clone();
            cx.defer(move |_| rust.keyboard_focus_changed(focused));
        }
    }

    /// Taken from the view in the middle of a press, the pointer lets go of its buttons and leaves: the view hears no
    /// more of it.
    fn take_pointer(&self, takes_pointer: bool, window: &Window, cx: &mut App) {
        if self.told.takes_pointer.replace(takes_pointer) && !takes_pointer {
            let pressed = self.told.view.borrow().as_ref().and_then(Weak::upgrade);
            if let Some(rust) = pressed {
                let told = self.told.clone();
                Ear { rust, told }.end_press(self.told.held.take(), window, cx);
            }
        }
    }

    /// Ends a press that held `held`. After this frame, as a focus change: the window is being laid out.
    fn end_press(self, held: Vec<MouseButton>, window: &Window, cx: &mut App) {
        let (position, modifiers) = (window.mouse_position(), window.modifiers());
        cx.defer(move |_| {
            for button in held {
                self.pass(PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                }));
            }
            self.leave(position, modifiers);
        });
    }

    fn leave(&self, position: Point<Pixels>, modifiers: Modifiers) {
        if !self.told.inside.get() {
            return;
        }
        self.pass(PlatformInput::MouseExited(MouseExitEvent {
            position,
            pressed_button: None,
            modifiers,
        }));
    }

    /// Passes `event` on, its position made relative to the view. True when the view used it.
    fn pass(&self, mut event: PlatformInput) -> bool {
        let position = match &mut event {
            PlatformInput::MouseDown(event) => Some(&mut event.position),
            PlatformInput::MouseUp(event) => Some(&mut event.position),
            PlatformInput::MouseMove(event) => Some(&mut event.position),
            PlatformInput::MouseExited(event) => Some(&mut event.position),
            PlatformInput::Scroll(event) => Some(&mut event.position),
            PlatformInput::Pinch(event) => Some(&mut event.position),
            // Keys have no position, and nothing below passes on the others.
            _ => None,
        };
        if let Some(position) = position {
            if let Some(placed) = self.told.placed.get() {
                *position -= placed.bounds.origin;
            }
            let left = matches!(event, PlatformInput::MouseExited(_));
            self.told.inside.set(!left);
        }
        self.rust.handle_input(&event)
    }

    fn holds(&self) -> bool {
        !self.told.held.borrow().is_empty()
    }

    fn release(&self, event: &MouseUpEvent) {
        let count = {
            let mut held = self.told.held.borrow_mut();
            let count = held.len();
            held.retain(|button| *button != event.button);
            count - held.len()
        };
        if count == 0 {
            return;
        }
        self.pass(PlatformInput::MouseUp(event.clone()));
        let over = self
            .told
            .placed
            .get()
            .is_some_and(|placed| placed.bounds.contains(&event.position));
        if !over && !self.holds() {
            self.leave(event.position, event.modifiers);
        }
    }
}

impl RenderOnce for Heard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let told = window
            .use_keyed_state("heard", cx, |_, _| Rc::new(Told::default()))
            .read(cx)
            .clone();
        let ear = Rc::new(Ear {
            rust: self.rust,
            told,
        });
        let focus = self.view.focus_handle(cx);
        ear.focus(focus.is_focused(window), cx);

        let (placing, holding, painting) = (ear.clone(), ear.clone(), focus.clone());
        let (takes_pointer, alone) = match self.pointer_input {
            NativeViewPointerInput::PageOnly => (false, false),
            NativeViewPointerInput::SharedWithPage { .. } => (true, false),
            NativeViewPointerInput::ViewOnly => (true, true),
        };
        ear.take_pointer(takes_pointer, window, cx);
        let place = canvas(
            move |bounds, window, cx| placing.place(bounds, window, cx),
            move |_, (), window, cx| {
                holding
                    .rust
                    .set_cursor_and_text_input(&painting, window, cx);
                // While a button pressed on the view is held: every move and its release, wherever the pointer is,
                // as the view's own window's mouse capture would give them.
                let moving = holding.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture && moving.holds() {
                        moving.pass(PlatformInput::MouseMove(event.clone()));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        holding.release(event);
                    }
                });
            },
        )
        .absolute()
        // Its place in the flow would be after what the view holds.
        .top_0()
        .left_0()
        .size_full();
        // An event the view used goes no further, nor does any pointer event on a view that has them alone.
        macro_rules! pass {
            ($variant:ident, $event:ty, $alone:expr) => {{
                let ear = ear.clone();
                move |event: &$event, _: &mut Window, cx: &mut App| {
                    if ear.pass(PlatformInput::$variant(event.clone())) || $alone {
                        cx.stop_propagation();
                    }
                }
            }};
        }
        let element = self
            .element
            .id("heard-input")
            .child(place)
            .on_key_down(pass!(KeyDown, KeyDownEvent, false))
            .on_key_up(pass!(KeyUp, KeyUpEvent, false))
            .on_modifiers_changed(pass!(ModifiersChanged, ModifiersChangedEvent, false));
        if !takes_pointer {
            return element;
        }
        let (scrolling, view) = (ear.clone(), self.view);
        let (down, moving, leaving) = (ear.clone(), ear.clone(), ear.clone());
        element
            .on_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                // Here, since a press the view uses stops before GPUI's own focus listener.
                window.focus(&focus, cx);
                down.told.held.borrow_mut().push(event.button);
                if down.pass(PlatformInput::MouseDown(event.clone())) || alone {
                    cx.stop_propagation();
                }
            })
            .on_mouse_move(move |event, _, _| {
                if !moving.holds() {
                    moving.pass(PlatformInput::MouseMove(event.clone()));
                }
            })
            .on_hover(move |hovered, window, _| {
                if !hovered && !leaving.holds() {
                    leaving.leave(window.mouse_position(), window.modifiers());
                }
            })
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                // GPUI says once per scroll whose it is.
                let passed = view.owns_current_scroll(window)
                    && scrolling.pass(PlatformInput::Scroll(event.clone()));
                if passed || alone {
                    cx.stop_propagation();
                }
            })
            .on_pinch(pass!(Pinch, PinchEvent, alone))
    }
}
