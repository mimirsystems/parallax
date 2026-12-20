// Ported from longbridge/gpui-kit crates/base/src/button.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the app-owned `hover`/`active`/`group_hover`/`group_active` styles and the test-support observation (the
// theme draws every state). Added: the look from the theme (variant → colour roles, control size), a hit area of at
// least the theme's touch-target minimum, hover colour animated with parallax-motion, `aria_expanded` while a popup
// it opens is open. From gpui-kit crates/component/src/button/button.rs: `on_hover`, `toggled` (`aria-pressed`) and
// `loading`. Changed: the semantic style struct is the shared part × state table (`ButtonPart`, `State`) and the
// transitions are `ButtonMotion`; hover ignores touch (React Aria's `useHover`, see third_party/react-aria); the label
// follows the OS text scale.

//! A button: focus, Enter and Space, pointer and touch activation, accessibility, and a themed look.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, InteractiveElement,
    Interactivity, IntoElement, MouseButton, ParentElement, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Toggled, Window, div,
    prelude::FluentBuilder as _, transparent_black,
};
use parallax_motion::{Motion, Transition};

use crate::part_draw::{ring_overlay, ring_style};
use crate::{
    ActiveTheme as _, ColorTokens, ControlSize, Customize, Disableable, MotionTokens, RoleOverride,
    Selectable, State, StyleSheet,
    a11y_disabled::A11yDisabledExt as _,
    glow::glow_surface,
    ink::pressable,
    part_style::{Pointer, apply_part, bare},
    pointer::hover_by_touch,
    press_morph,
    theme_text::Typeset as _,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type HoverHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The group name a button's visual box reads its pressed state from.
const GROUP: &str = "parallax-button";

/// What a button is for, which picks its colour roles ([`ButtonVariant::colors`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonVariant {
    /// The main action.
    Primary,
    /// Any other action.
    Secondary,
    /// A bordered button on the background.
    Outline,
    /// No fill until hovered.
    Ghost,
    /// A destructive action.
    Danger,
    /// A raised action on a busy surface: the surface's fill with the primary colour's label, lifted by the look's
    /// shadow (Material's elevated button).
    Elevated,
    /// The screen's one floating, prominent action (Material's floating action button): the secondary roles, and
    /// with only an icon a square of the control's height.
    Fab,
    /// A compact choice, filter or entry (Material's chips, a tag): bordered on the background, filled with the
    /// secondary colour while `selected`.
    Chip,
}

/// The colours one button state paints with.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ButtonColors {
    /// The fill at rest.
    pub rest: Hsla,
    /// The fill under a hovering pointer.
    pub hover: Hsla,
    /// The fill while pressed.
    pub active: Hsla,
    /// Text and icons.
    pub foreground: Hsla,
    /// The outline.
    pub border: Hsla,
}

impl ButtonVariant {
    /// Variant → colour roles. Add a variant with a row (and its roles in `ColorTokens` if new).
    pub fn colors(self, c: &ColorTokens) -> ButtonColors {
        let none = transparent_black();
        let row = |rest, hover, active, foreground, border| ButtonColors {
            rest,
            hover,
            active,
            foreground,
            border,
        };
        match self {
            ButtonVariant::Primary => row(
                c.primary,
                c.primary_hover,
                c.primary_active,
                c.primary_foreground,
                c.primary,
            ),
            ButtonVariant::Secondary => row(
                c.secondary,
                c.secondary_hover,
                c.secondary_active,
                c.secondary_foreground,
                c.secondary,
            ),
            ButtonVariant::Outline => row(c.background, c.accent, c.muted, c.foreground, c.border),
            ButtonVariant::Ghost => row(none, c.accent, c.muted, c.foreground, none),
            ButtonVariant::Danger => row(
                c.danger,
                c.danger_hover,
                c.danger_active,
                c.danger_foreground,
                c.danger,
            ),
            ButtonVariant::Elevated => row(c.surface, c.accent, c.muted, c.primary, c.surface),
            ButtonVariant::Fab => row(
                c.secondary,
                c.secondary_hover,
                c.secondary_active,
                c.secondary_foreground,
                c.secondary,
            ),
            ButtonVariant::Chip => row(c.background, c.accent, c.secondary, c.foreground, c.border),
        }
    }
}

/// What a button does with input. Built from the app's `disabled` and `loading`, disabled winning (gpui-kit:
/// a loading button keeps its look, a disabled one takes the disabled look).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activity {
    /// Hover, press, click, Enter and Space.
    Enabled,
    /// Loading: keeps its look and its focus and Tab stop, ignores hover, presses and activation.
    Busy,
    /// Muted, out of the Tab order, ignores everything.
    Disabled,
}

impl Activity {
    fn of(disabled: bool, loading: bool) -> Self {
        match (disabled, loading) {
            (true, _) => Activity::Disabled,
            (false, true) => Activity::Busy,
            (false, false) => Activity::Enabled,
        }
    }

    /// The [`State`] a part style keys on for this activity, if any.
    fn state(self) -> Option<State> {
        match self {
            Activity::Enabled => None,
            Activity::Busy => Some(State::Busy),
            Activity::Disabled => Some(State::Disabled),
        }
    }
}

/// The colours a button paints with: its variant's row, or, disabled, muted with no hover or press.
fn look(variant: ButtonVariant, disabled: bool, c: &ColorTokens) -> ButtonColors {
    if !disabled {
        return variant.colors(c);
    }
    ButtonColors {
        rest: c.muted,
        hover: c.muted,
        active: c.muted,
        foreground: c.muted_foreground,
        border: c.muted,
    }
}

/// The background a button rests at, or animates to while hovered.
fn background(look: ButtonColors, selected: bool, hovered: bool) -> Hsla {
    match (hovered, selected) {
        (true, _) => look.hover,
        (false, true) => look.active,
        (false, false) => look.rest,
    }
}

/// Per-button state kept across frames: its focus handle, hover and its animated background.
struct ButtonState {
    focus_handle: FocusHandle,
    hovered: bool,
    /// Whether the primary button is held on it, for the press morph (G4).
    pressed: bool,
    background: Motion<Hsla>,
    target: Hsla,
}

impl ButtonState {
    /// Moves the background toward `target` when it changed.
    fn retarget(&mut self, target: Hsla, transition: Transition) {
        if self.target != target {
            self.target = target;
            self.background.to(target, transition);
        }
    }
}

/// Records whether the primary button is held on a button, for its press morph (G4).
fn set_pressed(
    state: &gpui::Entity<ButtonState>,
    pressed: bool,
    window: &mut Window,
    cx: &mut App,
) {
    state.update(cx, |state, _| state.pressed = pressed);
    window.refresh();
}

/// A button's pieces, for [`Button::part`] and [`Button::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ButtonPart {
    /// The outer box: the hit area (at least the touch target) and the focus ring. GPUI's [`Styled`] on the button
    /// styles it too.
    Root,
    /// The visible button: fill, border, radius, padding, height, label text.
    Surface,
    /// The box around the text given with [`Button::label`].
    Label,
    /// The box around the element given with [`Button::icon`], `theme.size.control(size).icon_size` square.
    Icon,
    /// G1: the ink layer (ripple and state layer) over the surface, clipped to its shape.
    Ink,
}

/// The transitions a button runs; defaults from `theme.motion`. Change them with [`Button::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ButtonMotion {
    /// The fill following the pointer in and out (`theme.motion.hover`).
    pub hover: Transition,
    /// G4: the corner radius morphing while pressed, with `parts.press_morph` (`theme.motion.toggle`).
    pub press: Transition,
}

impl ButtonMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            hover: motion.hover.clone(),
            press: motion.toggle.clone(),
        }
    }

    /// The pressed corner radius' morph.
    pub fn press(mut self, transition: impl Into<Transition>) -> Self {
        self.press = transition.into();
        self
    }

    /// The fill following the pointer.
    pub fn hover(mut self, transition: impl Into<Transition>) -> Self {
        self.hover = transition.into();
        self
    }
}

/// A button that owns interaction, focus, keyboard, accessibility and its themed look.
///
/// Its hit area is at least the theme's `size.min_touch_target` on each axis, with the visible button (the
/// variant's colours, at least the control size's height) centred in it. GPUI's [`Styled`] API styles that outer
/// box (width, margins); [`Button::part`] and [`Button::part_state`] style either box per state, and
/// [`Button::motion`] changes its transitions (docs/widgets-styling.md).
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<ButtonPart>,
    motion: Option<Customize<ButtonMotion>>,
    variant: ButtonVariant,
    size: ControlSize,
    selected: bool,
    toggled: Option<bool>,
    expanded: Option<bool>,
    disabled: bool,
    loading: bool,
    icon: Option<AnyElement>,
    label: Option<SharedString>,
    children: Vec<AnyElement>,
    on_click: Option<ClickHandler>,
    on_hover: Option<HoverHandler>,
    accessibility_label: Option<SharedString>,
    role: RoleOverride,
    provided_focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    focusable: bool,
}

impl Button {
    /// A secondary, medium button.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            selected: false,
            toggled: None,
            expanded: None,
            disabled: false,
            loading: false,
            icon: None,
            label: None,
            children: Vec::new(),
            on_click: None,
            on_hover: None,
            accessibility_label: None,
            role: RoleOverride::Implicit,
            provided_focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            focusable: true,
        }
    }

    /// Sets the variant: which colour roles the button paints with.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the control size: which row of the theme's `size.controls` the button reads.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// The control size the button reads (a dropdown menu's rows follow it).
    pub(crate) fn control_size(&self) -> ControlSize {
        self.size
    }

    /// Sets whether the button ignores pointer and keyboard activation.
    ///
    /// Disabled buttons are skipped during Tab traversal. If this button already
    /// owns focus when it becomes disabled, it retains the focus binding until
    /// focus moves away, so keyboard traversal can continue in either direction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets whether the button is waiting on work it started (gpui-kit's `loading`, React Aria's `isPending`): it
    /// keeps its look, its focus and its Tab stop, and ignores hover, presses, Enter and Space until it is done.
    /// Show progress with a child (`.when(busy, |b| b.child(spinner))`). `disabled` wins over it.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Sets the application-controlled selected presentation state: the variant's pressed colour at rest.
    ///
    /// This supports persistent trigger presentation while an associated menu
    /// or popover is open. It is distinct from momentary `active` and from
    /// accessibility toggle metadata (see [`Button::toggled`]).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Makes this a toggle button (gpui-kit's `toggled`, WAI-ARIA `aria-pressed`): screen readers hear on or off,
    /// and it shows the selected look while on.
    pub fn toggled(mut self, toggled: bool) -> Self {
        self.toggled = Some(toggled);
        self.selected = toggled;
        self
    }

    /// Shows `icon` (an `svg()`, an image, any element) before the label, in the [`ButtonPart::Icon`] box.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Shows `label` as the button's text, in the [`ButtonPart::Label`] box, after the icon and before any children.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Layers `parts` over the button's own part styles (a widget forwarding its part onto the button it draws).
    pub(crate) fn parts(mut self, parts: StyleSheet<ButtonPart>) -> Self {
        self.parts = self.parts.then(&parts);
        self
    }

    /// Sets the label exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Overrides the accessibility role. The default is [`Role::Button`].
    pub fn role(mut self, role: impl Into<RoleOverride>) -> Self {
        self.role = role.into();
        self
    }

    /// Uses a caller-owned focus handle instead of creating keyed state.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.provided_focus_handle = Some(focus_handle.clone());
        self
    }

    /// Sets the activation handler for pointer, touch, Enter, and Space input.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Runs `handler` when the pointer enters (`true`) or leaves (`false`) an enabled button (gpui-kit's
    /// `on_hover`). A finger's tap is not a hover. The button keeps its own hover listener, which calls this one:
    /// GPUI holds one hover listener per element.
    pub fn on_hover(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }

    /// Sets the focus traversal index. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether the button participates in keyboard focus traversal.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets whether pressing the button moves focus onto it. The default is `true`.
    ///
    /// A non-focusable button leaves focus wherever it already is. It also
    /// gives up Enter and Space activation, so only use it for a button that a
    /// focused sibling already exposes to the keyboard.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }
}

crate::state_style::stylable!(
    Button,
    ButtonPart,
    parts,
    "Refines `part` while the button is in `state`: `Hovered`, `Pressed`, `FocusVisible` (root), `Selected`, `Busy` or `Disabled`. Over `theme.styles.button` for its variant.",
    ButtonMotion,
    motion,
    "Changes the button's transitions, starting from the theme's.",
);

impl Selectable for Button {
    fn selected(self, selected: bool) -> Self {
        Button::selected(self, selected)
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    /// A popup this button opens is open: selected look, and `aria-expanded` for screen readers.
    fn open(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self.selected(open)
    }

    fn is_open(&self) -> bool {
        self.expanded.unwrap_or(self.selected)
    }
}

impl Disableable for Button {
    fn disabled(self, disabled: bool) -> Self {
        Button::disabled(self, disabled)
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Button {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Button {}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let text = theme.text.control(self.size);
        let parts = theme
            .styles
            .button
            .of(self.variant)
            .then(&StyleSheet::instance(ButtonPart::Root, &self.style))
            .then(&self.parts);
        let reduce_motion = theme.motion.reduce_motion;
        let motion = ButtonMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let metrics = size.control(self.size);
        let activity = Activity::of(self.disabled, self.loading);
        let enabled = activity == Activity::Enabled;
        let look = look(self.variant, activity == Activity::Disabled, &colors);
        let rest = background(look, self.selected, false);

        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ButtonState {
            focus_handle: cx.focus_handle(),
            hovered: false,
            pressed: false,
            background: Motion::new(rest).with_reduce_motion(reduce_motion),
            target: rest,
        });
        let focus_handle = self
            .provided_focus_handle
            .clone()
            .unwrap_or_else(|| state.read(cx).focus_handle.clone());
        // G21: the ring's animated overlay, when the look asks for one.
        let overlay = ring_overlay(
            (self.id.clone(), "ring"),
            &focus_handle,
            radius.md,
            true,
            window,
            cx,
        );
        let ring_look = ring_style(cx.theme(), overlay.is_some());
        let hovered = enabled && state.read(cx).hovered;
        let morph = cx.theme().parts.press_morph;
        let surface_radius = press_morph::radius(
            (self.id.clone(), "morph"),
            enabled && state.read(cx).pressed,
            radius.md,
            morph,
            motion.press.clone(),
            window,
            cx,
        );
        let target = background(look, self.selected, hovered);
        let background = state.update(cx, |state, cx| {
            state.retarget(target, motion.hover);
            state.background.sample(window, cx)
        });

        // The states part styles key on, besides `Pressed` and `FocusVisible`, which GPUI applies while painting.
        let states: Vec<State> = [
            hovered.then_some(State::Hovered),
            self.selected.then_some(State::Selected),
            activity.state(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let trigger_without_click = enabled && self.expanded.is_some() && self.on_click.is_none();
        // Label and icon show the press through the group, like the surface.
        let press = [bare(State::Pressed, Pointer::Press)];
        // Only an icon: a square of the control's height (an icon button, a floating action button).
        let icon_only = self.icon.is_some() && self.label.is_none() && self.children.is_empty();
        let icon = self.icon.map(|icon| {
            let icon = div()
                .id("icon")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(metrics.icon_size)
                .child(icon);
            apply_part(
                &parts,
                ButtonPart::Icon,
                icon,
                &states,
                &press,
                Some(GROUP.into()),
            )
        });
        let label = self.label.map(|label| {
            let label = div().id("label").child(label);
            apply_part(
                &parts,
                ButtonPart::Label,
                label,
                &states,
                &press,
                Some(GROUP.into()),
            )
        });
        let visual = div()
            .id("visual")
            .debug_selector(|| "button-surface".into())
            .flex()
            .flex_grow(1.)
            .items_center()
            .justify_center()
            .gap(metrics.gap)
            // A minimum, so a label the OS text scale enlarges grows the button instead of being clipped.
            .min_h(metrics.height)
            .map(|v| match icon_only {
                true => v.flex_grow(0.).min_w(metrics.height),
                false => v.px(metrics.padding_x),
            })
            .rounded(surface_radius)
            .border(size.border_width)
            .border_color(look.border)
            .bg(background)
            .text_color(look.foreground)
            .typeset(text, cx.text_scale_factor())
            .children(icon)
            .children(label)
            .children(self.children);
        let focused = focus_handle.is_focused(window);
        let pressed = match enabled {
            true => vec![(
                State::Pressed,
                Pointer::Press,
                StyleRefinement::default().bg(look.active),
            )],
            false => Vec::new(),
        };
        let visual = apply_part(
            &parts,
            ButtonPart::Surface,
            visual,
            &states,
            &pressed,
            Some(GROUP.into()),
        );
        // After the part's style, so the ink takes the surface's final corners.
        let visual = pressable(
            visual,
            (self.id.clone(), "ink"),
            Some(hovered),
            focused,
            window,
            cx,
        );
        // G13: a surface the part styles make glass lights where a press lands (docs/widgets-glass.md).
        let visual = match enabled && cx.theme().material.glass.glow {
            true => glow_surface(
                visual,
                (self.id.clone(), "glow"),
                parts.resolve(ButtonPart::Surface, &states).backdrop,
                window,
                cx,
            ),
            false => visual,
        };
        let focus_ring = [(State::FocusVisible, Pointer::FocusVisible, ring_look)];

        self.base
            .group(GROUP)
            .flex()
            .items_center()
            .justify_center()
            .min_w(size.min_touch_target)
            .min_h(size.min_touch_target)
            .rounded(radius.md)
            .border(size.focus_ring_width)
            .border_color(transparent_black())
            .when_some(self.role.resolve(|| Role::Button), |this, role| {
                this.role(role)
            })
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .when_some(self.toggled, |this, toggled| {
                this.aria_toggled(if toggled {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(self.expanded, |this, expanded| this.aria_expanded(expanded))
            // Loading: screen readers hear it is busy (`aria-busy`, React Aria's pending button).
            .aria_busy(activity == Activity::Busy)
            // Keep the current focus in the dispatch tree when activation
            // disables this button, so Tab can still leave it in either direction.
            .map(|this| {
                let tab_stop = self.tab_stop && activity != Activity::Disabled;
                let tracked = match activity {
                    Activity::Enabled | Activity::Busy => self.focusable,
                    Activity::Disabled => self.focusable && focus_handle.is_focused(window),
                };
                this.when(tracked, |this| {
                    this.track_focus(&focus_handle.tab_index(self.tab_index).tab_stop(tab_stop))
                })
            })
            .map(|this| match activity {
                Activity::Enabled => this
                    .on_hover({
                        let (state, on_hover) = (state.clone(), self.on_hover);
                        move |hovered, window, cx| {
                            if *hovered && hover_by_touch(window) {
                                return;
                            }
                            state.update(cx, |state, _| state.hovered = *hovered);
                            if let Some(on_hover) = &on_hover {
                                on_hover(hovered, window, cx);
                            }
                            window.refresh();
                        }
                    })
                    .when(morph.radius.is_some(), |this| {
                        let (down, up, up_out) = (state.clone(), state.clone(), state.clone());
                        this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            set_pressed(&down, true, window, cx)
                        })
                        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                            set_pressed(&up, false, window, cx)
                        })
                        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                            set_pressed(&up_out, false, window, cx)
                        })
                    })
                    .when_some(self.on_click, |this, on_click| {
                        this.on_click(move |event, window, cx| on_click(event, window, cx))
                    })
                    // A popup trigger with no click handler of its own still offers screen readers Click: GPUI
                    // advertises it for elements with a click listener, and answers it with a press at the node's
                    // centre, which reaches the popup's own press handler (Popover's). Keyboard and pointer paths
                    // are unchanged.
                    .when(trigger_without_click, |this| this.on_click(|_, _, _| {})),
                // Inert: a press stops here instead of reaching a parent.
                Activity::Busy | Activity::Disabled => {
                    this.on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                }
            })
            .child(visual)
            .when(overlay.is_some(), |this| this.relative())
            .children(overlay)
            .map(|this| apply_part(&parts, ButtonPart::Root, this, &states, &focus_ring, None))
            .a11y_disabled(activity == Activity::Disabled)
    }
}

pub mod elastic; // the owner's Publish button: variants, a press, a spinner that opens into a tick

#[cfg(test)]
pub(crate) mod tests;
