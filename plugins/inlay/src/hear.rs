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

/// Who may hear the pointer that starts on the view, from `NativeViewPointerInput`: the page alone, both, or the view
/// alone. One value, so "the view hears it" and "nothing else does" cannot disagree. This is the forwarded mouse's
/// capture, not touch arbitration: a shared touch's one owner is GPUI core's `Contest` (patch 0210).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PointerFor {
    /// `PageOnly`: the view takes no pointer input.
    #[default]
    Page,
    /// `SharedWithPage`: the view hears it, and what it doesn't use goes on.
    Both,
    /// `ViewOnly`: the view hears it and nothing else does.
    View,
}

impl PointerFor {
    fn of(pointer_input: NativeViewPointerInput) -> Self {
        match pointer_input {
            NativeViewPointerInput::PageOnly => Self::Page,
            NativeViewPointerInput::SharedWithPage { .. } => Self::Both,
            NativeViewPointerInput::ViewOnly => Self::View,
        }
    }

    fn hears(self) -> bool {
        self != Self::Page
    }

    fn alone(self) -> bool {
        self == Self::View
    }
}

/// What the view was last told, kept while its element is.
#[derive(Default)]
struct Told {
    /// The view that was told: an inlay that gets another one tells it everything. Held, so that no other view can get
    /// its address.
    view: RefCell<Option<Weak<dyn InlayImplementedInRust>>>,
    placed: Cell<Option<Placed>>,
    focused: Cell<bool>,
    /// Who the pointer was for the last time the view was heard.
    pointer_for: Cell<PointerFor>,
    /// Whether the view was last told the pointer is over it.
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
    fn place(self: &Rc<Self>, bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
        let scale = window.scale_factor();
        let before = self.told.placed.replace(Some(Placed { bounds, scale }));
        let view = Rc::downgrade(&self.rust);
        let told = self.told.view.replace(Some(view.clone()));
        let same = before.filter(|_| told.is_some_and(|told| told.ptr_eq(&view)));
        if same.is_none() {
            // A press belongs to the view it went down on. A view that replaces that one starts with no button held,
            // so the press ends here instead of reaching it as an up or a move it never saw go down.
            let held = self.told.held.take();
            if !held.is_empty() {
                self.end_press(held, window, cx);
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

    /// Taken from the view in the middle of a press, or given to one after the pressed view went: the pointer lets go
    /// of every button and leaves, so the view hears no more of it. Deferred: some callers run inside layout.
    fn end_press(self: &Rc<Self>, held: Vec<MouseButton>, window: &Window, cx: &mut App) {
        let (ear, position, modifiers) =
            (self.clone(), window.mouse_position(), window.modifiers());
        self.told.inside.set(false);
        cx.defer(move |_| {
            for button in held {
                ear.pass(PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                }));
            }
            ear.leave(position, modifiers);
        });
    }

    /// The policy says who hears the pointer. When it stops being the view's, a press it followed ends with it; so a
    /// view the page has the pointer for never holds a button or thinks the pointer is inside.
    fn take_pointer(self: &Rc<Self>, pointer_for: PointerFor, window: &Window, cx: &mut App) {
        let before = self.told.pointer_for.replace(pointer_for);
        if before.hears() && !pointer_for.hears() {
            self.end_press(self.told.held.take(), window, cx);
        }
    }

    fn leave(&self, position: Point<Pixels>, modifiers: Modifiers) {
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
        if let Some((position, placed)) = position.zip(self.told.placed.get()) {
            *position -= placed.bounds.origin;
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
        self.told.inside.set(over);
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
        let pointer_for = PointerFor::of(self.pointer_input);
        ear.take_pointer(pointer_for, window, cx);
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
        if !pointer_for.hears() {
            return element;
        }
        let (scrolling, view) = (ear.clone(), self.view);
        let (down, moving, leaving) = (ear.clone(), ear.clone(), ear.clone());
        element
            .on_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                // Here, since a press the view uses stops before GPUI's own focus listener.
                window.focus(&focus, cx);
                down.told.held.borrow_mut().push(event.button);
                if down.pass(PlatformInput::MouseDown(event.clone())) || pointer_for.alone() {
                    cx.stop_propagation();
                }
            })
            .on_mouse_move(move |event, _, _| {
                if !moving.holds() {
                    moving.pass(PlatformInput::MouseMove(event.clone()));
                }
            })
            .on_hover(move |hovered, window, _| {
                if *hovered {
                    leaving.told.inside.set(true);
                } else if leaving.told.inside.replace(false) && !leaving.holds() {
                    leaving.leave(window.mouse_position(), window.modifiers());
                }
            })
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                // GPUI says once per scroll whose it is.
                let passed = view.owns_current_scroll(window)
                    && scrolling.pass(PlatformInput::Scroll(event.clone()));
                if passed || pointer_for.alone() {
                    cx.stop_propagation();
                }
            })
            .on_pinch(pass!(Pinch, PinchEvent, pointer_for.alone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::gpui::DragAxes;

    /// Every policy says one thing: whether the view hears the pointer, and whether anything else does.
    #[test]
    fn a_policy_says_who_hears_the_pointer() {
        let shared = NativeViewPointerInput::SharedWithPage {
            drags_kept_by_view: DragAxes::default(),
        };
        // (name, policy, who, the view hears it, nothing else does)
        let rows = [
            (
                "page only",
                NativeViewPointerInput::PageOnly,
                PointerFor::Page,
                false,
                false,
            ),
            ("shared", shared, PointerFor::Both, true, false),
            (
                "view only",
                NativeViewPointerInput::ViewOnly,
                PointerFor::View,
                true,
                true,
            ),
        ];
        for (name, policy, who, hears, alone) in rows {
            assert_eq!(PointerFor::of(policy), who, "{name}");
            assert_eq!(who.hears(), hears, "{name}");
            assert_eq!(who.alone(), alone, "{name}");
        }
    }
}
