// Ported from longbridge/gpui-kit crates/base/src/resizable/mod.rs and resizable/resize_handle.rs @ 57db94a.
// Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Kept: two panes along an axis with a hairline handle between them (`HANDLE_SIZE` 1, here one device pixel), a hit
// band `HANDLE_PADDING` past the line on each side (here `theme.layout.split.hit_padding`, 4 px for a fine pointer),
// the col/row resize cursor, a drag measured from where the pointer took the line, a minimum per pane
// (`PANEL_MIN_SIZE` 100) that a drag never passes (`transfer_size`), and sizes kept as a share of the container so a
// window resize keeps the proportion (`adjust_to_container_size`). Dropped: more than two panes, hidden and fixed
// panels, `ResizableState`'s events and saved sizes, custom handle renderers. Added: touch drags (competing on the
// handle's axis, docs/touch-drag.md), keys and the splitter role after the WAI-ARIA window splitter pattern (arrows,
// Home, End), right-to-left rows.

use std::rc::Rc;

use gpui::{
    AccessibleAction, Along as _, AnyElement, App, Axis, Bounds, CursorStyle, ElementId,
    FocusHandle, HitboxBehavior, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Orientation, ParentElement as _, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    TouchDragEvent, TouchDragKind, Window, canvas, deferred, div, prelude::FluentBuilder as _, px,
    relative,
};

use crate::ActiveTheme as _;
use crate::layout_direction::LayoutDirection;
use crate::pointer::{Holder, press_by_touch};
use crate::styled::StyledExt as _;
use crate::toggle_control::{Hold, TouchStep};

/// Two panes along an axis with a draggable divider: [`Split::horizontal`] side by side, [`Split::vertical`] one
/// over the other. It fills its parent and never scrolls (a fixed body); each pane clips, so give a pane's content
/// `.size_full()` or put a scroll view in it. Drag the divider with a mouse, a finger or a pen, or focus it and use
/// the arrow keys, Home and End. The divider's place is kept by the split (keyed by its id) as the first pane's share
/// of the whole, so a window resize keeps the proportion; [`Split::on_resize`] hears each change.
#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    axis: Axis,
    first: AnyElement,
    second: AnyElement,
    fraction: f32,
    min_first: Option<Pixels>,
    min_second: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_resize: Option<ResizeHandler>,
    style: StyleRefinement,
}

/// Called with the first pane's new share of the split (0 to 1) after each drag step or key (also the type of the
/// split's own move to a place along its axis).
type ResizeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// What the split keeps between frames.
struct SplitState {
    /// The first pane's share of the whole main size.
    fraction: f32,
    /// What holds the divider: a mouse or a touch, each with where along the axis it took the line.
    hold: Hold<Pixels>,
    /// The split's bounds as last laid out: what a drag measures against.
    bounds: Bounds<Pixels>,
    focus: FocusHandle,
}

/// A key on the focused divider: move by steps (signed, toward the second pane positive), or to an end.
#[derive(Clone, Copy)]
enum KeyMove {
    By(f32),
    /// The first pane at its minimum (Home).
    Start,
    /// The second pane at its minimum (End).
    End,
}

/// (pane axis, key) → move. Arrows along the axis step; Home and End go to the ends (WAI-ARIA window splitter).
/// Right to left, a horizontal step flips with the row. Add a key with a row.
const KEYS: [(Option<Axis>, &str, KeyMove); 6] = [
    (Some(Axis::Horizontal), "left", KeyMove::By(-1.)),
    (Some(Axis::Horizontal), "right", KeyMove::By(1.)),
    (Some(Axis::Vertical), "up", KeyMove::By(-1.)),
    (Some(Axis::Vertical), "down", KeyMove::By(1.)),
    (None, "home", KeyMove::Start),
    (None, "end", KeyMove::End),
];

/// The first pane's main size when the line's leading edge is moved to `along` (from the split's start in the
/// reading direction) in a split `total` long with a `line` thick divider: between the panes' minimums, as
/// gpui-kit's `transfer_size` lets a pane give up room only down to its minimum. When both minimums cannot fit, the
/// first pane's wins.
fn first_size(along: f32, total: f32, line: f32, (min_first, min_second): (f32, f32)) -> f32 {
    along.min(total - line - min_second).max(min_first)
}

impl Split {
    /// Two panes side by side, `first` at the start of the reading direction, with a vertical divider.
    pub fn horizontal(
        id: impl Into<ElementId>,
        first: impl IntoElement,
        second: impl IntoElement,
    ) -> Self {
        Self::new(id.into(), Axis::Horizontal, first, second)
    }

    /// Two panes one over the other, `first` on top, with a horizontal divider.
    pub fn vertical(
        id: impl Into<ElementId>,
        first: impl IntoElement,
        second: impl IntoElement,
    ) -> Self {
        Self::new(id.into(), Axis::Vertical, first, second)
    }

    fn new(id: ElementId, axis: Axis, first: impl IntoElement, second: impl IntoElement) -> Self {
        Self {
            id,
            axis,
            first: first.into_any_element(),
            second: second.into_any_element(),
            fraction: 0.5,
            min_first: None,
            min_second: None,
            accessibility_label: None,
            on_resize: None,
            style: StyleRefinement::default(),
        }
    }

    /// The first pane's share of the split (0 to 1) when it first shows; 0.5 by default. Later the split keeps its
    /// own, moved by the user.
    pub fn initial_fraction(mut self, fraction: f32) -> Self {
        self.fraction = fraction.clamp(0., 1.);
        self
    }

    /// The panes' minimum main sizes, over the theme's `layout.split.min_pane`.
    pub fn min_sizes(mut self, first: Pixels, second: Pixels) -> Self {
        self.min_first = Some(first);
        self.min_second = Some(second);
        self
    }

    /// Hears the first pane's new share after each drag step or key.
    pub fn on_resize(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }

    /// What a screen reader calls the divider.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for Split {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Split {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (tokens, colors) = (theme.layout.split, theme.colors);
        let key_step = tokens.key_step.px(window, cx).as_f32();
        let initial = self.fraction;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SplitState {
            fraction: initial,
            hold: Hold::Idle,
            bounds: Bounds::default(),
            focus: cx.focus_handle(),
        });
        let (fraction, hold, focus) = {
            let s = state.read(cx);
            (s.fraction, s.hold, s.focus.clone())
        };
        let axis = self.axis;
        let rtl = axis == Axis::Horizontal && LayoutDirection::global(cx).is_rtl();
        let line = px(1. / window.scale_factor());
        let mins = (
            self.min_first.unwrap_or(tokens.min_pane),
            self.min_second.unwrap_or(tokens.min_pane),
        );
        let pad = tokens.hit_padding;
        let line_color = match (
            hold,
            focus.is_focused(window) && window.last_input_was_keyboard(),
        ) {
            (Hold::Held { .. }, _) => colors.primary,
            (Hold::Idle | Hold::TouchOffered { .. }, true) => colors.ring,
            (Hold::Idle | Hold::TouchOffered { .. }, false) => colors.border,
        };

        // Distance from the split's start edge in the reading direction, along the axis.
        let along = move |bounds: Bounds<Pixels>, at: Point<Pixels>| -> f32 {
            match (axis, rtl) {
                (Axis::Horizontal, true) => (bounds.right() - at.x).as_f32(),
                (Axis::Horizontal, false) | (Axis::Vertical, _) => {
                    (at.along(axis) - bounds.origin.along(axis)).as_f32()
                }
            }
        };
        // Moves the line's leading edge to `to` (from the split's start) and tells the app.
        let move_to: ResizeHandler = {
            let (state, on_resize) = (state.clone(), self.on_resize.clone());
            Rc::new(move |to, window, cx| {
                let total = state.read(cx).bounds.size.along(axis).as_f32();
                if total <= 0. {
                    return;
                }
                let mins = (mins.0.as_f32(), mins.1.as_f32());
                let fraction = (first_size(to, total, line.as_f32(), mins) / total).clamp(0., 1.);
                state.update(cx, |s, cx| {
                    s.fraction = fraction;
                    cx.notify();
                });
                if let Some(on_resize) = &on_resize {
                    on_resize(fraction, window, cx);
                }
            })
        };

        // The hit band's input: mouse presses on it, then moves and the release anywhere; touches compete for the
        // drag on the pane axis, so a vertical split's handle in a horizontal pager still drags.
        let input = {
            let (state, move_to) = (state.clone(), move_to.clone());
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let cursor = match axis {
                        Axis::Horizontal => CursorStyle::ResizeLeftRight,
                        Axis::Vertical => CursorStyle::ResizeUpDown,
                    };
                    window.set_cursor_style(cursor, &hitbox);
                    // Where along the axis the pointer at `at` holds the line: its offset from the line's edge.
                    let grab = {
                        let state = state.clone();
                        move |at: Point<Pixels>, cx: &App| {
                            let s = state.read(cx);
                            px(along(s.bounds, at)
                                - s.fraction * s.bounds.size.along(axis).as_f32())
                        }
                    };
                    window.on_mouse_event({
                        let (state, hitbox, grab) = (state.clone(), hitbox.clone(), grab.clone());
                        move |event: &MouseDownEvent, phase, window, cx| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !hitbox.is_hovered(window)
                                || press_by_touch(window)
                            {
                                return;
                            }
                            cx.stop_propagation();
                            let grip = grab(event.position, cx);
                            state.update(cx, |s, cx| {
                                if s.hold.open(window) {
                                    s.hold = Hold::Held {
                                        by: Holder::Mouse,
                                        grip,
                                    };
                                    window.focus(&s.focus, cx);
                                    cx.notify();
                                }
                            });
                        }
                    });
                    window.on_mouse_event({
                        let (state, move_to) = (state.clone(), move_to.clone());
                        move |event: &MouseMoveEvent, phase, window, cx| {
                            let s = state.read(cx);
                            let Some(grip) = s.hold.own_grip(window) else {
                                return;
                            };
                            if !phase.bubble() {
                                return;
                            }
                            // A move with the button up: it was released outside the window, where no release
                            // reached us, so the drag ends here.
                            if event.pressed_button != Some(MouseButton::Left) {
                                state.update(cx, |s, cx| {
                                    s.hold = Hold::Idle;
                                    cx.notify();
                                });
                                return;
                            }
                            let to = along(s.bounds, event.position) - grip.as_f32();
                            move_to(to, window, cx);
                        }
                    });
                    window.on_mouse_event({
                        let state = state.clone();
                        move |_: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() && state.read(cx).hold.own_grip(window).is_some() {
                                state.update(cx, |s, cx| {
                                    s.hold = Hold::Idle;
                                    cx.notify();
                                });
                            }
                        }
                    });
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let s = state.read(cx);
                        let (hold, bounds) = (s.hold, s.bounds);
                        let step = hold.touch_step(event, hitbox.is_hovered(window), window);
                        let by = Holder::current(window);
                        // Step → next hold; a won or held drag also moves the line.
                        let next = match (step, hold) {
                            (TouchStep::Offer, _) => {
                                let kind = match axis {
                                    Axis::Horizontal => TouchDragKind::Horizontal,
                                    Axis::Vertical => TouchDragKind::Vertical,
                                };
                                window.compete_for_touch_drag(kind);
                                Hold::TouchOffered { by, kind }
                            }
                            (TouchStep::Win, _) => {
                                let grip = grab(event.start_position, cx);
                                move_to(along(bounds, event.position) - grip.as_f32(), window, cx);
                                Hold::Held { by, grip }
                            }
                            (TouchStep::Move, Hold::Held { grip, .. }) => {
                                move_to(along(bounds, event.position) - grip.as_f32(), window, cx);
                                hold
                            }
                            (TouchStep::End, _) => Hold::Idle,
                            (TouchStep::Move, _) | (TouchStep::Ignore, _) => hold,
                        };
                        if !matches!(step, TouchStep::Offer | TouchStep::Ignore) {
                            cx.stop_propagation();
                        }
                        state.update(cx, |s, cx| {
                            if s.hold != next {
                                s.hold = next;
                                cx.notify();
                            }
                        });
                    });
                },
            )
            .size_full()
        };

        let on_key = {
            let (state, move_to) = (state.clone(), move_to.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = event.keystroke.key.as_str();
                let Some((_, _, step)) = KEYS
                    .iter()
                    .find(|(on, name, _)| on.is_none_or(|on| on == axis) && *name == key)
                else {
                    return;
                };
                cx.stop_propagation();
                let s = state.read(cx);
                let total = s.bounds.size.along(axis).as_f32();
                let to = match *step {
                    KeyMove::By(sign) => {
                        let sign = if rtl { -sign } else { sign };
                        s.fraction * total + sign * key_step
                    }
                    KeyMove::Start => 0.,
                    KeyMove::End => total,
                };
                move_to(to, window, cx);
            }
        };
        let a11y_step = {
            let state = state.clone();
            move |sign: f32| {
                let (state, move_to) = (state.clone(), move_to.clone());
                move |_: Option<&gpui::accesskit::ActionData>, window: &mut Window, cx: &mut App| {
                    let s = state.read(cx);
                    let to = s.fraction * s.bounds.size.along(axis).as_f32() + sign * key_step;
                    move_to(to, window, cx);
                }
            }
        };

        // The band over the line: wider than the line by `pad` on each side, drawn after both panes (deferred) so the
        // second pane never covers its trailing half.
        let band = div()
            .id((self.id.clone(), "handle"))
            .role(Role::Splitter)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            // The divider's orientation is its line's: across the pane axis.
            .aria_orientation(match axis {
                Axis::Horizontal => Orientation::Vertical,
                Axis::Vertical => Orientation::Horizontal,
            })
            .aria_numeric_value(f64::from(fraction * 100.))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .on_a11y_action(AccessibleAction::Increment, a11y_step(1.))
            .on_a11y_action(AccessibleAction::Decrement, a11y_step(-1.))
            .track_focus(&focus)
            .on_key_down(on_key)
            .absolute()
            .map(|this| match axis {
                Axis::Horizontal => this.top_0().bottom_0().left(-pad).w(line + pad * 2.),
                Axis::Vertical => this.left_0().right_0().top(-pad).h(line + pad * 2.),
            })
            .child(input);

        let handle = div()
            .relative()
            .flex_none()
            .bg(line_color)
            .map(|this| match axis {
                Axis::Horizontal => this.w(line),
                Axis::Vertical => this.h(line),
            })
            .child(deferred(band));

        // Each pane clips and may shrink to its minimum; the second takes the rest.
        let pane = |content: AnyElement, min: Pixels| {
            div()
                .relative()
                .flex()
                .flex_col()
                .overflow_hidden()
                .map(|this| match axis {
                    Axis::Horizontal => this.min_w(min),
                    Axis::Vertical => this.min_h(min),
                })
                .child(content)
        };
        let bounds_probe = {
            let state = state.clone();
            canvas(
                move |bounds, _, cx| state.update(cx, |s, _| s.bounds = bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        };

        div()
            .id(self.id)
            .relative()
            .flex()
            .size_full()
            .map(|this| match (axis, rtl) {
                (Axis::Horizontal, false) => this.flex_row(),
                (Axis::Horizontal, true) => this.flex_row_reverse(),
                (Axis::Vertical, _) => this.flex_col(),
            })
            .child(bounds_probe)
            .child(
                pane(self.first, mins.0)
                    .flex_basis(relative(fraction))
                    .flex_shrink_0(),
            )
            .child(handle)
            .child(pane(self.second, mins.1).flex_1())
            .refine_style(&self.style)
    }
}
