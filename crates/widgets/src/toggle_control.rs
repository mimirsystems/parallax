// Adapted from longbridge/gpui-kit crates/base/src/checkbox.rs, switch.rs and radio.rs @ 57db94a. Copyright 2024 -
// 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The parts the three files repeat word for word (focus handle, tab order, label, disabled semantics, activation,
// semantic styles), gathered once. Added: the touch-target hit area and focus ring of `Button`. From
// crates/component/src/{switch,checkbox,radio}.rs @ 57db94a: `size` (`Sizable`), `label_side` and the right-to-left
// row (`flex_row_dir`, crates/base/src/layout_direction.rs).

//! What check boxes, switches and radios share: one control box that takes focus, Enter and Space, pointer and touch
//! activation, and carries the accessibility node; the widget supplies its role, toggle state and themed indicator.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, HitboxBehavior,
    Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Toggled, TouchDragEvent,
    TouchDragKind, TouchDragStart, TouchPhase, Window, canvas, div, prelude::FluentBuilder as _,
    transparent_black,
};

use parallax_motion::{Motion, ReduceMotion, Transition};

use crate::part_draw::{ring_overlay, ring_style};
use crate::{
    ActiveTheme as _, ColorTokens, ControlSize, Customize, LayoutDirection, MotionTokens, State,
    StyleSheet, StyledExt as _, ThemeStyles,
    a11y_disabled::A11yDisabledExt as _,
    glow::glow_surface,
    part_style::{Pointer, PointerStyle, apply_part, bare},
    pointer::Holder,
    theme_text::Typeset as _,
};

/// Runs when a toggle is activated (click, tap, Enter, Space).
pub(crate) type ActivateHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A toggle's visible pieces, for `.part(…)`: a check box has `Indicator` (the box), `Mark` (tick or dash) and
/// `Label`; a radio `Indicator` (the circle), `Mark` (the dot) and `Label`; a switch `Indicator` (the track), `Thumb`
/// and `Label`. The control's own box is styled through GPUI's `Styled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TogglePart {
    /// The box, circle or track.
    Indicator,
    /// The tick, dash or dot.
    Mark,
    /// A switch's thumb.
    Thumb,
    /// The label beside it.
    Label,
    /// G5: the icon in a switch thumb.
    ThumbIcon,
}

/// The group name a toggle's parts follow the pointer by.
const TOGGLE_GROUP: &str = "parallax-toggle";

/// The transitions a toggle runs, from the theme's `motion.toggle`; reduced motion still lands each at once.
#[derive(Clone)]
#[non_exhaustive]
pub struct ToggleMotion {
    /// The switch thumb's slide between off and on.
    pub thumb: Transition,
    /// The check box's fill and mark, and the radio's dot, fading in and out.
    pub check: Transition,
}

impl ToggleMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            thumb: motion.toggle.clone(),
            check: motion.toggle.clone(),
        }
    }

    /// The switch thumb's slide.
    pub fn thumb(mut self, transition: impl Into<Transition>) -> Self {
        self.thumb = transition.into();
        self
    }

    /// The mark's fade.
    pub fn check(mut self, transition: impl Into<Transition>) -> Self {
        self.check = transition.into();
        self
    }
}

/// One render's look of a toggle: its part styles, the states active now and its transitions.
pub(crate) struct Look {
    parts: StyleSheet<TogglePart>,
    active: Vec<State>,
    interactive: bool,
    pub(crate) motion: ToggleMotion,
}

impl Look {
    /// `element` styled as `part`: the states known now, and hover and press over the whole control while it takes
    /// input.
    pub(crate) fn part<E: StatefulInteractiveElement + Styled>(
        &self,
        part: TogglePart,
        element: E,
    ) -> E {
        let pointer: &[PointerStyle] = if self.interactive {
            &[
                bare(State::Hovered, Pointer::Hover),
                bare(State::Pressed, Pointer::Press),
            ]
        } else {
            &[]
        };
        apply_part(
            &self.parts,
            part,
            element,
            &self.active,
            pointer,
            Some(TOGGLE_GROUP.into()),
        )
    }
}

impl Look {
    /// The backdrop `part`'s styles give it in the states active now, for the glow (G13).
    pub(crate) fn backdrop(&self, part: TogglePart) -> Option<gpui::Backdrop> {
        self.parts.resolve(part, &self.active).backdrop
    }
}

/// The states a toggle `toggled` is in, besides the pointer's (GPUI's).
pub(crate) fn active_states(
    toggled: Toggled,
    focus_visible: bool,
    invalid: bool,
    disabled: bool,
) -> Vec<State> {
    [
        (focus_visible, State::FocusVisible),
        (toggled == Toggled::True, State::Checked),
        (toggled == Toggled::Mixed, State::Mixed),
        (invalid, State::Invalid),
        (disabled, State::Disabled),
    ]
    .into_iter()
    .filter_map(|(on, state)| on.then_some(state))
    .collect()
}

/// How far a check box's or radio's mark has faded in (0 hidden, 1 shown), heading for `shown` on the look's
/// check transition.
pub(crate) fn check_progress(
    id: &ElementId,
    shown: bool,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if shown { 1. } else { 0. };
    let transition = look.motion.check.clone();
    let reduce_motion = cx.theme().motion.reduce_motion;
    let mark = window.use_keyed_state((id.clone(), "check"), cx, |_, _| {
        ThumbMotion::new(target, reduce_motion)
    });
    mark.update(cx, |mark, cx| {
        mark.sample(target, Some(transition), window, cx)
    })
}

/// What a toggle draws in its mark's place (or in a switch's thumb) instead of the theme's, given its state.
pub(crate) type Slot = Rc<dyn Fn(Toggled) -> AnyElement>;

/// The colour a toggle draws its active parts in (a check box's box, a radio's dot, a slider's fill): the primary
/// role, or the muted text role while disabled.
pub(crate) fn ink(disabled: bool, c: &ColorTokens) -> Hsla {
    if disabled {
        c.muted_foreground
    } else {
        c.primary
    }
}

/// A thumb's position along its travel (0 to 1) as it heads for its value: a switch's thumb, a slider's thumbs.
pub(crate) struct ThumbMotion {
    motion: Motion<f32>,
    target: f32,
}

impl ThumbMotion {
    pub(crate) fn new(at: f32, reduce_motion: ReduceMotion) -> Self {
        Self {
            motion: Motion::new(at).with_reduce_motion(reduce_motion),
            target: at,
        }
    }

    /// Heads for `target`, animated with `transition` or, with none (a drag holds the thumb), at once; returns this
    /// frame's position.
    pub(crate) fn sample(
        &mut self,
        target: f32,
        transition: Option<Transition>,
        window: &mut Window,
        cx: &App,
    ) -> f32 {
        if self.target != target {
            self.target = target;
            match transition {
                Some(transition) => self.motion.to(target, transition),
                None => self.motion.set(target),
            }
        }
        self.motion.sample(window, cx)
    }
}

/// What holds a thumb (a slider's, a switch's), if anything; `G` is what a held thumb carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hold<G> {
    Idle,
    /// A finger on the control was offered as a drag and the control competes for it with `kind`, until it travels
    /// past the slop (so a tap stays a tap).
    TouchOffered {
        by: Holder,
        kind: TouchDragKind,
    },
    /// The mouse, a finger's tap or a finger drag that won holds the thumb.
    Held {
        by: Holder,
        grip: G,
    },
}

/// What a touch drag event means for a [`Hold`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TouchStep {
    /// The offer at touch down, on this control and no other pointer's: compete for the drag.
    Offer,
    /// The drag this control competed for won past the slop: one of its kind.
    Win,
    Move,
    End,
    /// Another drag's event, or one this control does not hold.
    Ignore,
}

impl<G: Copy> Hold<G> {
    /// Whether the pointer being dispatched may take the control: no other one has it.
    pub(crate) fn open(&self, window: &Window) -> bool {
        match self {
            Hold::Idle => true,
            Hold::TouchOffered { by, .. } | Hold::Held { by, .. } => !by.blocks(window),
        }
    }

    /// The grip, whoever has it.
    pub(crate) fn grip(&self) -> Option<G> {
        match self {
            Hold::Held { grip, .. } => Some(*grip),
            Hold::Idle | Hold::TouchOffered { .. } => None,
        }
    }

    /// The grip of the pointer being dispatched, if that is the one that has it.
    pub(crate) fn own_grip(&self, window: &Window) -> Option<G> {
        match self {
            Hold::Held { by, grip } if *by == Holder::current(window) => Some(*grip),
            Hold::Idle | Hold::TouchOffered { .. } | Hold::Held { .. } => None,
        }
    }

    /// What `event` does to this hold: (phase, start, hold) → step, for the finger this hold is of only. `hit`: the
    /// control's layer is under the event.
    pub(crate) fn touch_step(
        &self,
        event: &TouchDragEvent,
        hit: bool,
        window: &Window,
    ) -> TouchStep {
        let current = Holder::current(window);
        match (event.phase, event.start, self) {
            (TouchPhase::Started, TouchDragStart::Down, hold)
                if hit && !window.default_prevented() && hold.open(window) =>
            {
                TouchStep::Offer
            }
            (
                TouchPhase::Started,
                TouchDragStart::PastSlop(won),
                Hold::TouchOffered { by, kind },
            ) if *by == current && won == *kind => TouchStep::Win,
            (TouchPhase::Moved, _, Hold::Held { by, .. }) if *by == current => TouchStep::Move,
            (TouchPhase::Ended | TouchPhase::Cancelled, _, Hold::Held { by, .. })
                if *by == current =>
            {
                TouchStep::End
            }
            _ => TouchStep::Ignore,
        }
    }
}

/// One step of a won touch drag as a pointer's, for [`on_touch_pointer`]: widgets that take a mouse's press, moves
/// and release feed a finger's through the same inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchPointer {
    /// The drag won past the slop: the press, where the finger came down. A `Move` to where it is follows at once.
    Down(Point<Pixels>),
    /// The finger moved here.
    Move(Point<Pixels>),
    /// The finger lifted, or the touch was cancelled.
    Up,
}

/// Where a widget that follows a finger drag ([`on_touch_pointer`]) is in that drag. Keep one per widget, in the
/// state its listener updates; it starts at [`TouchHold::IDLE`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchHold(Hold<()>);

impl TouchHold {
    /// No touch: nothing offered, nothing won.
    pub const IDLE: TouchHold = TouchHold(Hold::Idle);

    /// A mouse press, or a finger's tap as one: takes the widget unless another pointer has it.
    pub(crate) fn press(&mut self, window: &Window) -> bool {
        let open = self.0.open(window);
        if open {
            self.0 = Hold::Held {
                by: Holder::current(window),
                grip: (),
            };
        }
        open
    }

    /// Whether the pointer being dispatched is the one that has the widget.
    pub(crate) fn is_own(&self, window: &Window) -> bool {
        self.0.own_grip(window).is_some()
    }

    /// Lets go, if it is.
    pub(crate) fn release(&mut self, window: &Window) -> bool {
        let own = self.is_own(window);
        if own {
            self.0 = Hold::Idle;
        }
        own
    }

    /// Whether a scroll or a hover may move the widget: no other pointer holds it.
    pub(crate) fn is_free(&self, window: &Window) -> bool {
        self.0.grip().is_none() || self.is_own(window)
    }
}

/// Lets `state` follow a finger drag along `kind` as a pointer, for one frame: call it from a paint callback, as
/// GPUI's listeners are registered. GPUI gives a finger drag only to an element that competes for it, else what holds
/// it pans (docs/touch-drag.md). When a touch comes down where `hit` says (and no deeper element claimed it), the
/// widget competes with `kind`; once its drag wins past the slop, `feed` gets the press, each move and the release, and
/// their propagation stops. `hold` names the widget's [`TouchHold`]. Every element under the touch competes with its
/// own kind, and the axis the finger moves along picks the winner, so a horizontal slider in a vertical scroll view
/// takes sideways drags and the scroll view vertical ones. The first finger has the widget: a second one on it is left to
/// what holds it, and fingers on other widgets are theirs.
pub fn on_touch_pointer<S: 'static>(
    window: &mut Window,
    state: &Entity<S>,
    kind: TouchDragKind,
    hold: fn(&mut S) -> &mut TouchHold,
    hit: impl Fn(&S, &TouchDragEvent, &Window) -> bool + 'static,
    feed: impl Fn(&mut S, TouchPointer, &mut Window, &mut Context<S>) + 'static,
) {
    let state = state.clone();
    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
        if !phase.bubble() {
            return;
        }
        state.update(cx, |s, cx| {
            let held = hold(s).0;
            let hit = hit(s, event, window);
            let by = Holder::current(window);
            // Step → next hold and the pointer steps it makes. A step this hold did not start is ignored.
            let (next, pointer) = match held.touch_step(event, hit, window) {
                TouchStep::Offer => {
                    window.compete_for_touch_drag(kind);
                    (Hold::TouchOffered { by, kind }, None)
                }
                TouchStep::Win => (
                    Hold::Held { by, grip: () },
                    Some(TouchPointer::Down(event.start_position)),
                ),
                TouchStep::Move => (held, Some(TouchPointer::Move(event.position))),
                TouchStep::End => (Hold::Idle, Some(TouchPointer::Up)),
                TouchStep::Ignore => (held, None),
            };
            *hold(s) = TouchHold(next);
            let Some(pointer) = pointer else {
                return;
            };
            // The drag is this widget's: what holds it must not hear it too.
            cx.stop_propagation();
            feed(s, pointer, window, cx);
            if let TouchPointer::Down(_) = pointer {
                feed(s, TouchPointer::Move(event.position), window, cx);
            }
        });
    });
}

/// A layer over a control that hears GPUI's touch drags (`on_drag` is mouse-only): `on_drag` gets each event and
/// whether this layer is hit.
pub(crate) fn touch_drag_layer(
    on_drag: impl Fn(&TouchDragEvent, bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_drag = Rc::new(on_drag);
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let on_drag = on_drag.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase.bubble() {
                    let hit = hitbox.is_hovered(window);
                    on_drag(event, hit, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// Which side of its indicator a toggle's label (its children) sits on, in the layout direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelSide {
    /// Before the indicator: its left in left to right, its right in right to left (a settings row with the switch
    /// at the end).
    Start,
    /// After the indicator, the default.
    #[default]
    End,
}

/// Whether a toggle's row runs reversed on screen (label left of the indicator): the label goes to the start, or
/// the layout runs right to left, but not both.
pub(crate) fn row_reversed(label_side: LabelSide, rtl: bool) -> bool {
    (label_side == LabelSide::Start) != rtl
}

/// What every toggle holds besides its value.
pub(crate) struct ToggleCore {
    pub(crate) id: ElementId,
    pub(crate) base: Stateful<Div>,
    pub(crate) style: StyleRefinement,
    pub(crate) parts: StyleSheet<TogglePart>,
    pub(crate) disabled: bool,
    pub(crate) children: Vec<AnyElement>,
    pub(crate) accessibility_label: Option<SharedString>,
    pub(crate) tab_index: isize,
    pub(crate) tab_stop: bool,
    pub(crate) focus_handle: Option<FocusHandle>,
    pub(crate) size: ControlSize,
    pub(crate) label_side: LabelSide,
    pub(crate) motion: Option<Customize<ToggleMotion>>,
    pub(crate) invalid: bool,
    pub(crate) required: bool,
    pub(crate) slot: Option<Slot>,
}

impl ToggleCore {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            disabled: false,
            children: Vec::new(),
            accessibility_label: None,
            tab_index: 0,
            tab_stop: true,
            focus_handle: None,
            size: ControlSize::Medium,
            label_side: LabelSide::End,
            motion: None,
            invalid: false,
            required: false,
            slot: None,
        }
    }

    /// This render's look for `toggled`: the theme's sheet for the widget (`sheet` picks it from `theme.styles`) under
    /// the part styles taken out of the builder, and the motion.
    pub(crate) fn look(
        &mut self,
        toggled: Toggled,
        sheet: fn(&ThemeStyles) -> &StyleSheet<TogglePart>,
        window: &mut Window,
        cx: &mut App,
    ) -> Look {
        let focus_visible =
            self.focus_handle(window, cx).is_focused(window) && window.last_input_was_keyboard();
        Look {
            parts: sheet(&cx.theme().styles).then(&self.parts),
            active: active_states(toggled, focus_visible, self.invalid, self.disabled),
            interactive: !self.disabled,
            motion: {
                let motion = ToggleMotion::from_theme(&cx.theme().motion);
                match self.motion.take() {
                    Some(customize) => customize(motion),
                    None => motion,
                }
            },
        }
    }

    /// The caller's focus handle, or one kept in keyed state.
    pub(crate) fn focus_handle(&self, window: &mut Window, cx: &mut App) -> FocusHandle {
        self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        })
    }

    /// The control: a box at least the touch-target minimum on each axis holding `indicator` and the children (the
    /// label, so a click on it toggles too), in the order `label_side` and the layout direction give, with
    /// `toggled` on its node. `node` adds the widget's role and other
    /// semantics. Disabled, it takes no activation and keeps a press from reaching its parent.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        self,
        look: &Look,
        toggled: Toggled,
        indicator: Stateful<Div>,
        on_activate: Option<ActivateHandler>,
        node: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let focus_handle = self.focus_handle(window, cx);
        // G21: the ring's animated overlay, when the look asks for one.
        let radius_md = cx.theme().radius.md;
        let overlay = ring_overlay(
            (self.id.clone(), "ring"),
            &focus_handle,
            radius_md,
            true,
            window,
            cx,
        );
        let theme = cx.theme();
        let (colors, size) = (theme.colors, theme.size);
        let ring_look = ring_style(theme, overlay.is_some());
        let metrics = size.control(self.size);
        let label_role = theme.text.control(self.size);
        let (radius, glow_on) = (theme.radius.md, theme.material.glass.glow);
        let reversed = row_reversed(self.label_side, LayoutDirection::global(cx).is_rtl());
        let disabled = self.disabled;
        // G13: an indicator the part styles make glass lights where a press lands (docs/widgets-glass.md).
        let indicator = look.part(TogglePart::Indicator, indicator.flex_none());
        let indicator = match glow_on && !disabled {
            true => glow_surface(
                indicator,
                (self.id.clone(), "glow"),
                look.backdrop(TogglePart::Indicator),
                window,
                cx,
            ),
            false => indicator,
        };
        let label = (!self.children.is_empty()).then(|| {
            look.part(
                TogglePart::Label,
                div()
                    .id("label")
                    .flex()
                    .items_center()
                    .gap(metrics.gap)
                    .children(self.children),
            )
        });

        node(self.base)
            .group(TOGGLE_GROUP)
            .flex()
            .when(reversed, |this| this.flex_row_reverse())
            .items_center()
            .gap(metrics.gap)
            .min_w(size.min_touch_target)
            .min_h(size.min_touch_target)
            .border(size.focus_ring_width)
            .border_color(transparent_black())
            .rounded(radius)
            .focus_visible(move |_| ring_look)
            .text_color(if disabled {
                colors.muted_foreground
            } else {
                colors.foreground
            })
            .typeset(label_role, cx.text_scale_factor())
            .aria_toggled(toggled)
            .aria_invalid(self.invalid)
            .aria_required(self.required)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            // Keep the current focus in the dispatch tree when activation disables this control, so Tab can still
            // leave in either direction.
            .when(!disabled || focus_handle.is_focused(window), |this| {
                this.track_focus(
                    &focus_handle
                        .tab_index(self.tab_index)
                        .tab_stop(self.tab_stop && !disabled),
                )
            })
            .when(disabled, |this| {
                this.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when_some(
                (!disabled).then_some(on_activate).flatten(),
                |this, on_activate| {
                    this.on_click(move |event, window, cx| on_activate(event, window, cx))
                },
            )
            .child(indicator)
            .children(label)
            .when(overlay.is_some(), |this| this.relative())
            .children(overlay)
            .refine_style(&self.style)
            .a11y_disabled(disabled)
            .into_any_element()
    }
}

/// The builder methods every toggle shares, on a type with a `core: ToggleCore` field.
macro_rules! toggle_builders {
    ($ty:ty) => {
        impl $ty {
            /// Sets whether pointer, touch and keyboard activation are ignored. A disabled control is skipped by Tab
            /// and reads as disabled.
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.core.disabled = disabled;
                self
            }


            /// Marks the value invalid: screen readers hear it, and `State::Invalid` part styles apply.
            pub fn invalid(mut self, invalid: bool) -> Self {
                self.core.invalid = invalid;
                self
            }

            /// Marks the control as one the user must set; screen readers hear it.
            pub fn required(mut self, required: bool) -> Self {
                self.core.required = required;
                self
            }

            /// Draws `slot`'s element instead of the theme's mark (a check box's tick or dash, a radio's dot) or
            /// inside a switch's thumb (an icon), given the toggle's state.
            pub fn slot(
                mut self,
                slot: impl Fn(gpui::Toggled) -> gpui::AnyElement + 'static,
            ) -> Self {
                self.core.slot = Some(std::rc::Rc::new(slot));
                self
            }

            /// Sets the name screen readers read. Set it whenever the control has no text children.
            pub fn accessibility_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
                self.core.accessibility_label = Some(label.into());
                self
            }

            /// Sets the focus traversal index. The default is `0`.
            pub fn tab_index(mut self, tab_index: isize) -> Self {
                self.core.tab_index = tab_index;
                self
            }

            /// Sets whether the control is a Tab stop. The default is `true`.
            pub fn tab_stop(mut self, tab_stop: bool) -> Self {
                self.core.tab_stop = tab_stop;
                self
            }

            /// Sets the size: the indicator (`size.toggle`) and the label (`size.control`). The default is medium.
            pub fn size(mut self, size: $crate::ControlSize) -> Self {
                self.core.size = size;
                self
            }

            /// Sets which side of the indicator the label sits on. The default is after it
            /// ([`LabelSide::End`]($crate::LabelSide::End)).
            pub fn label_side(mut self, label_side: $crate::LabelSide) -> Self {
                self.core.label_side = label_side;
                self
            }

            /// Uses a caller-owned focus handle instead of one kept in keyed state.
            pub fn track_focus(mut self, focus_handle: &gpui::FocusHandle) -> Self {
                self.core.focus_handle = Some(focus_handle.clone());
                self
            }
        }

        impl $crate::Disableable for $ty {
            fn disabled(self, disabled: bool) -> Self {
                <$ty>::disabled(self, disabled)
            }
        }

        impl gpui::Styled for $ty {
            fn style(&mut self) -> &mut gpui::StyleRefinement {
                &mut self.core.style
            }
        }

        impl gpui::ParentElement for $ty {
            fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
                self.core.children.extend(elements);
            }
        }

        impl gpui::InteractiveElement for $ty {
            fn interactivity(&mut self) -> &mut gpui::Interactivity {
                self.core.base.interactivity()
            }
        }

        impl gpui::StatefulInteractiveElement for $ty {}

        $crate::state_style::stylable!(
            $ty,
            $crate::TogglePart,
            core.parts,
            "Styles `part` while the toggle is in `state` (hovered, pressed, focus-visible, checked, mixed, \
             invalid, disabled), over its base style.",
            $crate::ToggleMotion,
            core.motion,
            "Sets the transitions it runs over the theme's ([`ToggleMotion`](crate::ToggleMotion)).",
        );
    };
}

pub(crate) use toggle_builders;

#[cfg(test)]
pub(crate) mod tests;
