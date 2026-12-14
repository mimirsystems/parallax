// Ported from longbridge/gpui-kit crates/base/src/popover.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Added: the surface's look from the theme (material, border, radius, shadow, padding, the trigger gap), open and
// close animated with parallax-motion (the content stays while it fades out; under reduced motion it lands at
// once), an accessible label for the dialog node, `appearance(false)` from gpui-kit crates/component/src/popover.rs
// (unstyled surface), a surface that scrolls when the popup caps it, and the shared styling contract
// (`PopoverPart`, `PopoverMotion`; docs/widgets-styling.md).

//! A popover: a trigger and an anchored, non-modal dialog it opens. Enter and Space on the trigger toggle it, a
//! press outside or Escape closes it and gives focus back to the trigger. See docs/widgets-overlays.md.

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Context, DismissEvent, ElementId, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _,
    Pixels, Render, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, Window, div, prelude::FluentBuilder as _,
};
use parallax_motion::{Motion, Transition};

use crate::part_draw::{
    AnchoredCell, arrow_element, arrow_place, grow_from_anchor, record_anchor, solid_background,
};
use crate::{
    ActiveTheme as _, Customize, DeferredPopover, GlobalState, MotionTokens, Popup,
    ResolvedPosition, Selectable, State, StyleSheet, StyledExt as _,
    actions::{Cancel, Confirm},
    glass::morph_material,
    popup::OnPosition,
    surface::SurfaceTier,
    theme_tokens::MaterialExt as _,
};

const CONTEXT: &str = "Popover";
const CONTENT_CONTEXT: &str = "PopoverContent";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("space", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTENT_CONTEXT)),
        // The content is still a descendant of the trigger's dispatch node.
        // Leave activation to its controls, not the trigger or an outer dialog.
        // More deeply scoped input bindings retain precedence.
        KeyBinding::new("enter", gpui::NoAction, Some(CONTENT_CONTEXT)),
        KeyBinding::new("space", gpui::NoAction, Some(CONTENT_CONTEXT)),
    ]);
}

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A popover's pieces, for [`Popover::part`] and [`Popover::part_state`]. The trigger is the app's element, and GPUI's
/// [`Styled`] on the popover styles the box around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PopoverPart {
    /// The dialog panel: fill, border, radius, shadow, padding, size.
    Surface,
    /// G23: the tail pointing at the anchor.
    Arrow,
}

/// The transitions a popover runs; defaults from `theme.motion`. Change them with [`Popover::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct PopoverMotion {
    /// The content fading in (`theme.motion.open`).
    pub open: Transition,
    /// The content fading out (`theme.motion.close`).
    pub close: Transition,
}

impl PopoverMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            open: motion.open.clone(),
            close: motion.close.clone(),
        }
    }

    /// The content fading in.
    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    /// The content fading out.
    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }
}

/// State and focus lifecycle for a popover.
///
/// Owns the controlled open lifecycle, dismissal, focus capture and restoration,
/// deferred-popup registration, and the reveal animation.
pub struct PopoverState {
    focus_handle: FocusHandle,
    tracked_focus_handle: Option<FocusHandle>,
    previous_focus_handle: Option<FocusHandle>,
    open: bool,
    on_open_change: Option<OpenChangeHandler>,
    dismiss_subscription: Option<Subscription>,
    /// Held while open, so that a state collected without being closed — this
    /// lives in element state — takes its registration with it.
    deferred_context: Option<DeferredPopover>,
    /// How far the content shows, 0 (gone) to 1 (open): it follows `open` with `motion`'s open and close.
    reveal: Motion<f32>,
    /// The transitions, as the last render built them.
    motion: PopoverMotion,
    /// Where the popup landed against its trigger, for the arrow (G23) and the grow from the anchor (G9).
    anchored: AnchoredCell,
}

impl PopoverState {
    /// A popover's state, open at once when `default_open` (shown without animating in).
    pub fn new(default_open: bool, cx: &mut App) -> Self {
        let reduce_motion = cx.theme().motion.reduce_motion;
        Self {
            focus_handle: cx.focus_handle(),
            tracked_focus_handle: None,
            previous_focus_handle: None,
            open: default_open,
            on_open_change: None,
            dismiss_subscription: None,
            // Default-open is open from the first frame: register it as `transition_to` does, or Root::overlay_shown
            // and the nested-popover checks would not see it.
            deferred_context: default_open.then(|| GlobalState::register_deferred_popover(cx)),
            reveal: Motion::new(if default_open { 1. } else { 0. })
                .with_reduce_motion(reduce_motion),
            motion: PopoverMotion::from_theme(&cx.theme().motion),
            anchored: AnchoredCell::default(),
        }
    }

    /// Whether the popover is open (false while it fades out after closing).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the content is drawn: while open, and while it animates out after closing.
    pub fn is_shown(&self) -> bool {
        self.open || self.reveal.value() > 0.
    }

    /// Closes the popover if open, giving focus back to where it was before.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.toggle_open(window, cx);
        }
    }

    /// Whether a popup opened from inside this popover, such as a select's
    /// menu, is open.
    fn has_nested_popup(&self, cx: &App) -> bool {
        self.deferred_context
            .as_ref()
            .is_some_and(|context| GlobalState::has_deferred_popover_after(context, cx))
    }

    /// Opens the popover if closed, moving focus into it.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.toggle_open(window, cx);
        }
    }

    #[doc(hidden)]
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        self.deferred_context = open.then(|| GlobalState::register_deferred_popover(cx));
        let (target, transition) = if open {
            (1., self.motion.open.clone())
        } else {
            (0., self.motion.close.clone())
        };
        self.reveal.to(target, transition);
    }

    #[doc(hidden)]
    pub fn sync_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.transition_to(open, false, window, cx);
    }

    /// Moves focus into the popover when it opens, or back to where it was
    /// when it closes. On close, `restore` is set only if focus was inside the
    /// popover, and holds the handle to give focus back to, if any. Skipped if
    /// a later transition has already flipped `open`.
    fn move_focus(
        &self,
        opening: bool,
        restore: Option<Option<FocusHandle>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.open != opening {
            return;
        }
        if opening {
            self.tracked_focus_handle
                .clone()
                .unwrap_or_else(|| self.focus_handle.clone())
                .focus(window, cx);
            return;
        }
        match restore {
            Some(Some(previous)) => previous.focus(window, cx),
            // Nothing had focus when the popover opened, so nothing has it now. Left
            // alone, focus would stay on the closed popover's own handle, which is no
            // longer in the tree.
            Some(None) => window.blur(cx),
            None => {}
        }
    }

    #[doc(hidden)]
    pub fn toggle_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transition_to(!self.open, true, window, cx);
    }

    fn transition_to(
        &mut self,
        opening: bool,
        announce: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open == opening {
            return;
        }
        if opening {
            self.previous_focus_handle = window.focused(cx);
        }
        self.set_open(opening, cx);

        // Read now, while the last frame still has the popover's content.
        let restore = if self.open {
            None
        } else {
            let previous = self.previous_focus_handle.take();
            self.focus_handle
                .contains_focused(window, cx)
                .then_some(previous)
        };
        if announce {
            self.move_focus(self.open, restore, window, cx);
        } else {
            // A controlled popover syncs `open` while it renders, and that can
            // be in the middle of another element's prepaint: `MotionReveal`
            // lays out its child there. Elements before it have already
            // reported focus to the accessibility tree for this frame, so
            // focus moves after the frame instead of reporting a second one.
            let state = cx.entity().downgrade();
            let opening = self.open;
            window.defer(cx, move |window, cx| {
                _ = state.update(cx, |state, cx| {
                    state.move_focus(opening, restore, window, cx)
                });
            });
        }

        if self.open {
            // Weak: the subscription is stored on this state, so a strong
            // handle would keep the state, and its deferred-popover
            // registration, alive after its trigger is gone.
            let state = cx.entity().downgrade();
            self.dismiss_subscription =
                Some(
                    window.subscribe(&cx.entity(), cx, move |_, _: &DismissEvent, window, cx| {
                        _ = state.update(cx, |state, cx| state.dismiss(window, cx));
                        window.refresh();
                    }),
                );
        } else {
            self.dismiss_subscription = None;
        }

        if announce && let Some(callback) = self.on_open_change.as_ref() {
            callback(&opening, window, cx);
        }
        cx.notify();
    }

    #[doc(hidden)]
    pub fn track_focus(&mut self, focus_handle: Option<FocusHandle>) {
        self.tracked_focus_handle = focus_handle;
    }

    #[doc(hidden)]
    pub fn set_on_open_change(&mut self, handler: Option<OpenChangeHandler>) {
        self.on_open_change = handler;
    }

    #[doc(hidden)]
    pub fn on_action_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
    }
}

impl Focusable for PopoverState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PopoverState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl EventEmitter<DismissEvent> for PopoverState {}

type TriggerBuilder = Box<dyn FnOnce(bool, &Window, &App) -> AnyElement>;
type ContentBuilder = Box<
    dyn FnOnce(
        SurfaceTier,
        &mut PopoverState,
        &mut Window,
        &mut Context<PopoverState>,
    ) -> AnyElement,
>;

/// A popover owning trigger interaction, open state, dismissal, focus, and its themed surface.
///
/// Enter and Space on the trigger toggle the popover. Inside its content, those
/// keys belong to the focused control instead; Escape dismisses the popover and
/// restores the previous focus. Screen readers see the content as a dialog
/// (labelled with [`Popover::label`]) and the trigger as expanded while it is open.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    style: StyleRefinement,
    anchor: Anchor,
    offset: Option<gpui::Pixels>,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    boundary: Option<gpui::Bounds<gpui::Pixels>>,
    on_position: Option<OnPosition>,
    default_open: bool,
    open: Option<bool>,
    tracked_focus_handle: Option<FocusHandle>,
    trigger: Option<TriggerBuilder>,
    content: Option<ContentBuilder>,
    mouse_button: MouseButton,
    overlay_closable: bool,
    appearance: bool,
    parts: StyleSheet<PopoverPart>,
    motion: Option<Customize<PopoverMotion>>,
    on_open_change: Option<OpenChangeHandler>,
    tier: SurfaceTier,
}

impl Popover {
    /// A closed popover; `id` keys its state. Give it a [`trigger`](Self::trigger) and [`content`](Self::content).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            anchor: Anchor::TopLeft,
            offset: None,
            label: None,
            accessibility_id: None,
            boundary: None,
            on_position: None,
            default_open: false,
            open: None,
            tracked_focus_handle: None,
            trigger: None,
            content: None,
            mouse_button: MouseButton::Left,
            overlay_closable: true,
            appearance: true,
            parts: StyleSheet::default(),
            motion: None,
            on_open_change: None,
            tier: SurfaceTier::Ground,
        }
    }

    /// The tier the popover's trigger sits on (Ground by default); the popover paints the next one up, and
    /// controls inside take `tier.up()` (docs/widgets-surface.md).
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// The side of the trigger it opens on and how it aligns (default `TopLeft`: below, start-aligned).
    pub fn anchor(mut self, anchor: impl Into<Anchor>) -> Self {
        self.anchor = anchor.into();
        self
    }

    /// Gap from the trigger along the anchor's outward direction; the theme's `size.overlay_offset` by default.
    pub fn offset(mut self, offset: gpui::Pixels) -> Self {
        self.offset = Some(offset);
        self
    }

    /// The name screen readers give the popover's dialog.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[deprecated(
        since = "0.4.0",
        note = "renamed to `accessibility_label`, as on every widget"
    )]
    /// Renamed to `accessibility_label`.
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label(label)
    }

    /// A stable identifier for the popover's dialog node, visible outside the process (UIA `AutomationId`,
    /// `AXIdentifier`, AT-SPI `AccessibleId`): what platform dumps and UI tests find it by.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Keep the popup inside `boundary`, in window coordinates, rather than
    /// the whole window. See [`crate::Positioner::boundary`].
    pub fn boundary(mut self, boundary: gpui::Bounds<gpui::Pixels>) -> Self {
        self.boundary = Some(boundary);
        self
    }

    /// Observe geometry to supply presentation such as a pointer arrow.
    pub fn on_position(
        mut self,
        callback: impl Fn(ResolvedPosition, gpui::Bounds<gpui::Pixels>) + 'static,
    ) -> Self {
        self.on_position = Some(Box::new(callback));
        self
    }

    /// The mouse button that toggles it on the trigger (default left).
    pub fn mouse_button(mut self, mouse_button: MouseButton) -> Self {
        self.mouse_button = mouse_button;
        self
    }

    /// The element that opens it; it reads as expanded while the popover is open.
    pub fn trigger<T>(mut self, trigger: T) -> Self
    where
        T: Selectable + IntoElement + 'static,
    {
        self.trigger = Some(Box::new(|is_open, _, _| {
            let open = trigger.is_open();
            trigger.open(open || is_open).into_any_element()
        }));
        self
    }

    /// Supplies a trigger builder for higher-level presentation facades.
    #[doc(hidden)]
    pub fn trigger_with(
        mut self,
        trigger: impl FnOnce(bool, &Window, &App) -> AnyElement + 'static,
    ) -> Self {
        self.trigger = Some(Box::new(trigger));
        self
    }

    /// Opens it on its first render; after that it keeps its own open state.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Controls it: open or closed as `open` says on every render.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// The handle that takes focus when it opens, instead of the popover's own surface.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.tracked_focus_handle = Some(handle.clone());
        self
    }

    /// Whether a press outside closes it (default: yes).
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        self.overlay_closable = closable;
        self
    }

    /// Whether the popover draws its themed surface (fill, border, radius, shadow, padding); on by default. Off, the
    /// content draws its own panel; the dialog role, focus, occlusion, scrolling and dismissal stay. (gpui-kit's
    /// `appearance(false)` also stops a press outside from closing; here that is [`Popover::overlay_closable`].)
    pub fn appearance(mut self, appearance: bool) -> Self {
        self.appearance = appearance;
        self
    }

    /// Calls `callback` with the new open state when the user opens or closes it (not when [`open`](Self::open) does).
    pub fn on_open_change(
        mut self,
        callback: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(callback));
        self
    }

    /// Builds what the popover shows while open, given its state (to [`dismiss`](PopoverState::dismiss) it).
    pub fn content<F, E>(mut self, content: F) -> Self
    where
        E: IntoElement,
        F: FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E + 'static,
    {
        self.content = Some(Box::new(move |_, state, window, cx| {
            content(state, window, cx).into_any_element()
        }));
        self
    }

    /// [`content`](Self::content), also given the tier inside the popover (`tier.up()`): hand it to the controls.
    /// (`content` keeps its signature; this is the surface-depth helper the other containers call `content`.)
    pub fn content_on<F, E>(mut self, content: F) -> Self
    where
        E: IntoElement,
        F: FnOnce(SurfaceTier, &mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E
            + 'static,
    {
        self.content = Some(Box::new(move |tier, state, window, cx| {
            content(tier, state, window, cx).into_any_element()
        }));
        self
    }
}

crate::state_style::stylable!(
    Popover,
    PopoverPart,
    parts,
    "Refines `part` while the popover is in `state`: `Open` (not while it fades out after closing).",
    PopoverMotion,
    motion,
    "Changes the popover's transitions, starting from the theme's.",
);

/// Styles the trigger container: the element that takes part in the parent
/// layout and whose bounds the popup is anchored to.
impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Popover {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.popover.then(&self.parts);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
            PopoverState::new(self.default_open, cx)
        });
        let motion = PopoverMotion::from_theme(&cx.theme().motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        state.update(cx, |state, cx| {
            state.motion = motion;
            state.track_focus(self.tracked_focus_handle);
            state.set_on_open_change(self.on_open_change);
            if let Some(open) = self.open {
                state.sync_open(open, window, cx);
            }
        });

        let reveal = state.update(cx, |state, cx| state.reveal.sample(window, cx));
        let open = state.read(cx).is_open();
        let shown = state.read(cx).is_shown();
        let focus_handle = state.read(cx).focus_handle(cx);
        let theme = cx.theme();
        // The surface paints the tier above its trigger's; its text and lines resolve against it.
        let inner = self.tier.up();
        let (colors, size, radius) = (theme.colors_on(inner), theme.size, theme.radius);
        let (surface, shadow) = (
            theme.material_on(theme.material.popover, self.tier),
            theme.shadow.md.clone(),
        );
        let (arrow, menu_open) = (theme.parts.arrow.size, theme.parts.menu_open);
        let anchored = state.read(cx).anchored.clone();
        let surface = match (theme.material.glass.morph, anchored.get()) {
            (true, Some(placed)) => {
                morph_material(surface, placed.target, placed.popup, radius.md, reveal)
            }
            (false, _) | (true, None) => surface,
        };
        let Some(trigger) = self.trigger else {
            return div().id("empty").into_any_element();
        };
        let parent_view_id = window.current_view();
        let popup = Popup::new(self.id, trigger(open, window, cx))
            .refine_style(&self.style)
            .anchor(self.anchor)
            // The arrow takes the gap's first part: its tip stays the usual distance from the trigger.
            .offset(self.offset.unwrap_or(size.overlay_offset) + arrow)
            .when_some(self.boundary, |this, boundary| this.boundary(boundary))
            .on_position(record_anchor(&anchored, self.on_position))
            .key_context(CONTEXT)
            .on_action({
                let state = state.clone();
                move |_: &Confirm, window, cx| {
                    state.update(cx, |state, cx| state.toggle_open(window, cx));
                    cx.notify(parent_view_id);
                }
            })
            .on_mouse_down(self.mouse_button, {
                let state = state.clone();
                move |_, window, cx| {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        if state.is_open() == open {
                            state.toggle_open(window, cx);
                        }
                    });
                    cx.notify(parent_view_id);
                }
            });
        if !shown {
            return popup.into_any_element();
        }

        let content = div()
            .id("content")
            // A popover surface is a non-modal dialog: it takes focus and is
            // dismissed with Escape, which is what this role tells assistive
            // technology to expect.
            .role(Role::Dialog)
            .when_some(self.label, |this, label| this.aria_label(label))
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .opacity(reveal)
            .when(self.appearance, |this| {
                this.material(surface)
                    .text_color(colors.surface_foreground)
                    .border(size.border_width)
                    .border_color(colors.border)
                    .rounded(radius.lg)
                    .shadow(shadow)
                    .p(size.overlay_padding)
            })
            .refine_style(&self.parts.resolve(
                PopoverPart::Surface,
                if open { &[State::Open] } else { &[] },
            ))
            // Shrinks to the room the popup leaves beside the trigger and scrolls the rest.
            .overflow_y_scroll()
            .occlude()
            .tab_group()
            .track_focus(&focus_handle)
            .key_context(CONTENT_CONTEXT)
            .on_action(window.listener_for(&state, PopoverState::on_action_cancel))
            .when_some(self.content, |this, content| {
                this.child(state.update(cx, |state, cx| (content)(inner, state, window, cx)))
            })
            .when(self.overlay_closable, |this| {
                this.on_mouse_down_out({
                    let state = state.clone();
                    move |_, window, cx| {
                        if !state.read(cx).has_nested_popup(cx) {
                            state.update(cx, |state, cx| state.dismiss(window, cx));
                            cx.notify(parent_view_id);
                            return;
                        }
                        // A popup opened from inside is drawn outside these
                        // bounds. A press outside it too closes it during this
                        // event; one inside it leaves it open, and is not a
                        // press outside the popover.
                        let state = state.clone();
                        window.defer(cx, move |window, cx| {
                            if !state.read(cx).has_nested_popup(cx) {
                                state.update(cx, |state, cx| state.dismiss(window, cx));
                                cx.notify(parent_view_id);
                            }
                        });
                    }
                })
            });
        // G23: the arrow outside the surface's edge, in a box that does not scroll or clip it; G9: both grow from the
        // anchor with the reveal.
        let place = (arrow > Pixels::ZERO)
            .then(|| anchored.get())
            .flatten()
            .and_then(|anchored| arrow_place(anchored, arrow, radius.lg));
        let content = match place {
            None => content.into_any_element(),
            Some(place) => {
                let style = self.parts.resolve(PopoverPart::Arrow, &[]);
                let color = solid_background(&style).unwrap_or(colors.surface);
                div()
                    .relative()
                    .child(content)
                    .child(arrow_element(place, arrow, color, &style).opacity(reveal))
                    .into_any_element()
            }
        };
        popup
            .content(grow_from_anchor(content, menu_open, reveal, &anchored))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
