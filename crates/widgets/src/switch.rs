// Ported from longbridge/gpui-kit crates/base/src/switch.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// The thumb drag ports flutter/flutter packages/flutter/lib/src/material/switch.dart @ 3.50.1
// (`_handleDragUpdate`, `_handleDragEnd`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Dropped: `SwitchTrack`, `SwitchThumb` and their style structs (the theme draws track and thumb; part styles
// refine the track), the test-support observation; from Flutter, the reaction (press halo) animation and the
// position curve swap. Added: themed track and thumb, the thumb sliding on the theme's `motion.toggle` (at once under
// reduced motion), touch-target hit area, the thumb resting on the start edge in right to left (gpui-kit
// crates/component/src/switch.rs `inset_s`).

//! A switch: on or off, controlled by the app, its thumb sliding between the two or dragged by the pointer or finger.

use std::rc::Rc;

use gpui::{
    App, AppContext as _, ClickEvent, Context, Div, ElementId, Empty, InteractiveElement as _,
    IntoElement, MouseButton, MouseClickEvent, MouseDownEvent, MouseUpEvent, ParentElement as _,
    Pixels, Point, Render, RenderOnce, Role, Stateful, StatefulInteractiveElement as _,
    Styled as _, Toggled, TouchClickEvent, TouchDragKind, TouchPhase, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, ControlSize, LayoutDirection, SwitchThumb,
    pointer::hover_by_touch,
    toggle_control::{
        ActivateHandler, Hold, ThumbMotion, ToggleCore, TogglePart, TouchStep, toggle_builders,
        touch_drag_layer,
    },
};
use gpui::Size;

type ChangeHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A switch that owns focus, Space and Enter, pointer and touch activation, a thumb drag, accessibility and its
/// themed look.
///
/// The value is the app's: activation reports the next one through [`Switch::on_change`], and the app renders it
/// back through [`Switch::checked`]. Children (its label) sit after the track (before it with
/// [`LabelSide::Start`](crate::LabelSide::Start)) and toggle it too. A horizontal drag anywhere on the control moves
/// the thumb; letting go past halfway reports the other value (Flutter's switch), as a [`ClickEvent::Mouse`] or
/// [`ClickEvent::Touch`] at the release.
#[derive(IntoElement)]
pub struct Switch {
    core: ToggleCore,
    checked: bool,
    on_change: Option<ChangeHandler>,
}

toggle_builders!(Switch);

/// Where a switch's thumb rests: 0 off, 1 on.
fn thumb_target(checked: bool) -> f32 {
    if checked { 1. } else { 0. }
}

/// G5: the thumb's size in the state it is in, from `parts.switch_thumb`: the first of pressed, hovered, then on or
/// off that the token sets. `None`: the toggle metrics' own round thumb.
fn thumb_extent(
    tokens: SwitchThumb,
    pressed: bool,
    hovered: bool,
    checked: bool,
) -> Option<Size<Pixels>> {
    // (state holds, its size), strongest first. Add a state with a row.
    [
        (pressed, tokens.pressed),
        (hovered, tokens.hover),
        (true, if checked { tokens.on } else { tokens.off }),
    ]
    .into_iter()
    .find_map(|(holds, extent)| extent.filter(|_| holds))
}

/// A thumb held by a drag: where it is along its travel (0 off, 1 on), where the pointer was last across the
/// window, and where the drag began (the activation event's position).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    at: f32,
    last_x: Pixels,
    origin: Point<Pixels>,
}

impl Grip {
    /// A thumb picked up at rest at `origin`.
    fn new(checked: bool, origin: Point<Pixels>) -> Self {
        Self {
            at: thumb_target(checked),
            last_x: origin.x,
            origin,
        }
    }

    /// Flutter's `_handleDragUpdate`: the thumb moves by the pointer's horizontal travel over the track's inner
    /// length, reversed in right to left, and stays on the track.
    fn moved(self, x: Pixels, travel: Pixels, rtl: bool) -> Self {
        let delta = if travel > Pixels::ZERO {
            (x - self.last_x) / travel
        } else {
            0.
        };
        let delta = if rtl { -delta } else { delta };
        Self {
            at: (self.at + delta).clamp(0., 1.),
            last_x: x,
            ..self
        }
    }
}

/// Flutter's `_handleDragEnd`: the value a drag letting go at `at` asks for, when it differs from `checked`.
fn drag_end(at: f32, checked: bool) -> Option<bool> {
    let next = at >= 0.5;
    (next != checked).then_some(next)
}

/// The value a mouse drag carries: the switch it started on.
#[derive(Clone)]
struct SwitchDrag(ElementId);

impl Render for SwitchDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Switch {
    /// An off switch.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            core: ToggleCore::new(id),
            checked: false,
            on_change: None,
        }
    }

    /// Sets the value.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Handles an activation with the next value.
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let toggled = if self.checked {
            Toggled::True
        } else {
            Toggled::False
        };
        let look = self.core.look(toggled, |s| &s.switch, window, cx);
        let transition = look.motion.thumb.clone();
        let theme = cx.theme();
        let t = theme.size.toggle(self.core.size);
        let reduce_motion = theme.motion.reduce_motion;
        let (checked, disabled) = (self.checked, self.core.disabled);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let id = self.core.id.clone();
        let travel = t.switch_width - t.switch_height;

        let hold = window.use_keyed_state((id.clone(), "drag"), cx, |_, _| Hold::<Grip>::Idle);
        if disabled && !matches!(*hold.read(cx), Hold::Idle) {
            // A switch disabled mid-drag gets no mouse-up (its handlers are gone); drop the grip so the thumb rests
            // at its value instead of freezing under the pointer.
            hold.update(cx, |hold, _| *hold = Hold::Idle);
        }
        // A held thumb follows the pointer at once; at rest it slides to the value.
        let (target, transition) = match *hold.read(cx) {
            Hold::Pointer(grip) | Hold::Touch { grip, .. } => (grip.at, None),
            Hold::Idle | Hold::TouchOffered { .. } => (thumb_target(checked), Some(transition)),
        };
        let thumb = window.use_keyed_state((id.clone(), "thumb"), cx, |_, _| {
            ThumbMotion::new(target, reduce_motion)
        });
        let position = thumb.update(cx, |thumb, cx| thumb.sample(target, transition, window, cx));

        let slot = self.core.slot.take();
        let tokens = cx.theme().parts.switch_thumb;
        let hovered = window.use_keyed_state((id.clone(), "hover"), cx, |_, _| false);
        let pressed = matches!(*hold.read(cx), Hold::Pointer(_) | Hold::Touch { .. });
        // G5: the size heads for its state's on the thumb's motion, width and height each.
        let base = t.switch_height - t.switch_inset * 2.;
        let extent = thumb_extent(tokens, pressed, *hovered.read(cx), checked).map(|goal| {
            let [width, height] =
                [("width", goal.width), ("height", goal.height)].map(|(axis, goal)| {
                    let motion = window.use_keyed_state((id.clone(), axis), cx, |_, _| {
                        ThumbMotion::new(f32::from(base), reduce_motion)
                    });
                    let sampled = motion.update(cx, |motion, cx| {
                        motion.sample(f32::from(goal), Some(look.motion.thumb.clone()), window, cx)
                    });
                    px(sampled)
                });
            gpui::size(width, height)
        });
        let icon = tokens.icon;
        let indicator = track(
            checked,
            disabled,
            self.core.size,
            position,
            rtl,
            extent,
            cx,
            |thumb| {
                let icon_element = slot.as_ref().map(|slot| slot(toggled));
                let thumb = look.part(TogglePart::Thumb, thumb);
                match icon {
                    true => thumb.child(
                        look.part(
                            TogglePart::ThumbIcon,
                            div()
                                .id("thumb-icon")
                                .debug_selector(|| "switch-thumb-icon".into())
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(icon_element),
                        ),
                    ),
                    false => thumb.children(icon_element),
                }
            },
        );

        let on_change = self.on_change;
        let on_activate = on_change.clone().map(|on_change| {
            Rc::new(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    on_change(!checked, event, window, cx)
                },
            ) as ActivateHandler
        });
        let drag = (!disabled).then_some(on_change).flatten();
        self.core.render(
            &look,
            toggled,
            indicator,
            on_activate,
            move |node| {
                node.role(Role::Switch)
                    .when(tokens.hover.is_some(), |node| {
                        node.on_hover(move |on, window, cx| {
                            if *on && hover_by_touch(window) {
                                return;
                            }
                            hovered.update(cx, |hovered, _| *hovered = *on);
                            window.refresh();
                        })
                    })
                    .when_some(drag, |node, on_change| {
                        drag_handlers(node, id, hold, checked, travel, on_change)
                    })
            },
            window,
            cx,
        )
    }
}

/// A switch's track with its thumb `position` along it (0 off, 1 on), off resting on the start edge: the switch's
/// indicator, and a switch row's accessory ([`Accessory::Switch`](crate::Accessory::Switch)). `thumb` adds the
/// thumb's part styles and slot. `extent` is the thumb's size, `None` for the toggle metrics' (G5).
#[allow(clippy::too_many_arguments)]
pub(crate) fn track(
    checked: bool,
    disabled: bool,
    size: ControlSize,
    position: f32,
    rtl: bool,
    extent: Option<gpui::Size<Pixels>>,
    cx: &App,
    thumb: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (colors, t, radius) = (theme.colors, theme.size.toggle(size), theme.radius.full);
    // (checked, disabled) → track colour; the thumb is always the background.
    let fill = match (checked, disabled) {
        (true, false) => colors.primary,
        (false, false) => colors.input,
        (true, true) => colors.muted_foreground,
        (false, true) => colors.muted,
    };
    let base = t.switch_height - t.switch_inset * 2.;
    let thumb_size = extent.unwrap_or(gpui::size(base, base));
    // A thumb no wider than `base` stays centred on the path a `base` thumb takes; a wider one (a capsule thumb)
    // runs edge to edge inside the track, so it never leaves it and a stretched thumb grows from its resting edge.
    let centring = (gpui::size(base, base) - thumb_size) / 2.;
    let slot = thumb_size.width.max(base);
    let offset = t.switch_inset
        + (t.switch_width - t.switch_inset * 2. - slot) * position
        + centring.width.max(px(0.));
    div()
        .id("track")
        .debug_selector(|| "switch-track".into())
        .relative()
        .w(t.switch_width)
        .h(t.switch_height)
        .rounded(radius)
        .bg(fill)
        .child(thumb(
            div()
                .id("thumb")
                .debug_selector(|| "switch-thumb".into())
                .absolute()
                .top(t.switch_inset + centring.height)
                // Off rests on the start edge: the left, or the right in right to left.
                .map(|this| {
                    if rtl {
                        this.right(offset)
                    } else {
                        this.left(offset)
                    }
                })
                .w(thumb_size.width)
                .h(thumb_size.height)
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius)
                .bg(colors.background),
        ))
}

/// The thumb drag: a mouse drag (GPUI's `on_drag`, past its threshold, so a click stays a click) and a touch drag
/// the switch competes for horizontally (so a tap stays a tap), each letting go through [`drag_end`].
fn drag_handlers(
    node: gpui::Stateful<gpui::Div>,
    id: ElementId,
    hold: gpui::Entity<Hold<Grip>>,
    checked: bool,
    travel: Pixels,
    on_change: ChangeHandler,
) -> gpui::Stateful<gpui::Div> {
    let mouse_up = {
        let (hold, on_change) = (hold.clone(), on_change.clone());
        move |event: &MouseUpEvent, window: &mut Window, cx: &mut App| {
            let Hold::Pointer(grip) = *hold.read(cx) else {
                return;
            };
            hold.update(cx, |hold, cx| {
                *hold = Hold::Idle;
                cx.notify();
            });
            if let Some(next) = drag_end(grip.at, checked) {
                let down = MouseDownEvent {
                    button: MouseButton::Left,
                    position: grip.origin,
                    click_count: 1,
                    ..MouseDownEvent::default()
                };
                let click = ClickEvent::Mouse(MouseClickEvent {
                    down,
                    up: event.clone(),
                });
                on_change(next, &click, window, cx);
            }
        }
    };
    let touch = {
        let hold = hold.clone();
        move |event: &gpui::TouchDragEvent, hit: bool, window: &mut Window, cx: &mut App| {
            let rtl = LayoutDirection::global(cx).is_rtl();
            let step = hold.read(cx).touch_step(event);
            let x = event.position.x;
            let next = match (step, *hold.read(cx)) {
                (TouchStep::Offer, _) => {
                    let offered = hit && !window.default_prevented();
                    if offered {
                        window.compete_for_touch_drag(TouchDragKind::Horizontal);
                    }
                    Some(match offered {
                        true => Hold::TouchOffered {
                            start_position: event.start_position,
                            kind: TouchDragKind::Horizontal,
                        },
                        false => Hold::Idle,
                    })
                }
                (TouchStep::Win, _) => Some(Hold::Touch {
                    start_position: event.start_position,
                    grip: Grip::new(checked, event.start_position).moved(x, travel, rtl),
                }),
                (
                    TouchStep::Move,
                    Hold::Touch {
                        start_position,
                        grip,
                    },
                ) => Some(Hold::Touch {
                    start_position,
                    grip: grip.moved(x, travel, rtl),
                }),
                (TouchStep::End, Hold::Touch { grip, .. }) => {
                    // A cancelled drag lets the thumb slide back; an ended one may toggle.
                    let toggle = (event.phase == TouchPhase::Ended)
                        .then(|| drag_end(grip.moved(x, travel, rtl).at, checked))
                        .flatten();
                    if let Some(next) = toggle {
                        let click = ClickEvent::Touch(TouchClickEvent {
                            position: event.position,
                            tap_count: 1,
                            long_press: false,
                        });
                        on_change(next, &click, window, cx);
                    }
                    Some(Hold::Idle)
                }
                (TouchStep::Move | TouchStep::End, _) | (TouchStep::Ignore, _) => None,
            };
            if !matches!(step, TouchStep::Offer | TouchStep::Ignore) {
                cx.stop_propagation();
            }
            if let Some(next) = next {
                hold.update(cx, |hold, cx| {
                    *hold = next;
                    cx.notify();
                });
            }
        }
    };
    let drag_id = id.clone();
    node.relative()
        .on_mouse_down(MouseButton::Left, {
            let hold = hold.clone();
            move |event, _, cx| {
                hold.update(cx, |hold, _| {
                    *hold = Hold::Pointer(Grip::new(checked, event.position))
                })
            }
        })
        .on_drag(SwitchDrag(id), |drag, _, _, cx| {
            cx.stop_propagation();
            cx.new(|_| drag.clone())
        })
        .on_drag_move({
            let hold = hold.clone();
            move |event: &gpui::DragMoveEvent<SwitchDrag>, _, cx| {
                if event.drag(cx).0 != drag_id {
                    return;
                }
                let rtl = LayoutDirection::global(cx).is_rtl();
                let x = event.event.position.x;
                hold.update(cx, |hold, cx| {
                    if let Hold::Pointer(grip) = *hold {
                        *hold = Hold::Pointer(grip.moved(x, travel, rtl));
                        cx.notify();
                    }
                });
            }
        })
        .on_mouse_up(MouseButton::Left, mouse_up.clone())
        .on_mouse_up_out(MouseButton::Left, mouse_up)
        .child(touch_drag_layer(touch))
}

pub mod elastic; // the owner's toggle, calmer: the knob travels, stretches and follows a dragging finger

#[cfg(test)]
mod tests;
