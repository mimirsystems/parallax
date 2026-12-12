// Ported from longbridge/gpui-kit crates/base/src/tooltip.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Also ports the trigger side of crates/component/src/tooltip.rs (`ManagedTooltipExt`) and the tooltip part of
// crates/component/src/root.rs (`WindowState`: the overlay per window, a press keeps the tooltip away).
// Changed: the overlay's flags (`content`, `had_recent_tooltip`, `is_switching`, two tasks, an epoch) are one `Phase`
// enum, and dropping a phase's timer cancels it; the delays are theme tokens, not a `TooltipDefaults` global; the
// overlay is a `RootPlugin`. Touch is decided by the pointer, not the OS (`is_mobile`): a tap's synthesized hover never
// shows a tooltip, a long press does. Added: keyboard focus shows it, Escape hides it, the trigger is described by
// its text, the look comes from the theme, it fades in with `motion.open`.
// Dropped: the app-supplied renderer and its `TooltipTransition` (the look is the theme's), the placeholder that held
// GPUI's native tooltip slot (Parallax widgets never use `.tooltip()`), rich tooltip content (text only).
// Fix round: gpui-kit component's lifetime rule (a request dies with its trigger, `TooltipLifetime`), its max width
// with wrapping (`long_text_wraps_within_max_width`), and its per-trigger `show_delay`; the tooltip follows its
// trigger's bounds each frame and stays while hovered (Radix `disableHoverableContent = false`, WCAG 1.4.13); the
// shared styling contract (`TooltipPart`, `TooltipMotion`, root `Styled`; docs/widgets-styling.md).

//! Tooltips: a short text that describes a trigger, shown after the pointer or keyboard focus rests on it, or at
//! once on a long press. See docs/widgets-tooltip.md.

use std::{cell::RefCell, rc::Rc, time::Duration};

use std::cell::Cell;

use gpui::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, HitboxBehavior,
    InteractiveElement as _, IntoElement, LongPressEvent, MouseButton, ParentElement as _, Pixels,
    Render, RenderOnce, Role, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Subscription, Task, TouchPhase, WeakEntity, Window, canvas, deferred, div,
    prelude::FluentBuilder as _,
};
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, Customize, MotionTokens, Placement, Positioner, Root, RootPlugin, StyleSheet,
    StyledExt as _,
    measure::measure,
    pointer::{hover_by_touch, press_by_touch},
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
};

/// Deferred paint priority of the tooltip: above popups and dialogs.
pub const TOOLTIP_PRIORITY: usize = 200;

pub(crate) fn init(cx: &mut App) {
    Root::register_plugin(cx, TooltipLayer::new);
}

/// A tooltip's pieces, for [`Tooltip::part`]. GPUI's [`Styled`] on the tooltip styles the box around the trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TooltipPart {
    /// The tooltip itself: fill, border, radius, shadow, padding, text, max width.
    Surface,
}

/// The transitions a tooltip runs; defaults from `theme.motion`. Change them with [`Tooltip::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct TooltipMotion {
    /// The tooltip fading in (`theme.motion.open`). It goes at once: WAI-ARIA wants it gone when dismissed.
    pub open: Transition,
}

impl TooltipMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            open: motion.open.clone(),
        }
    }

    /// The tooltip fading in.
    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }
}

/// What a trigger asks the window's tooltip layer to show: the trigger itself, read live (text, bounds, look) while
/// shown. The request dies with its trigger (gpui-kit's `TooltipLifetime`): a trigger removed while its tooltip shows
/// takes the tooltip with it.
#[derive(Clone)]
struct TooltipRequest {
    trigger: WeakEntity<TriggerState>,
}

impl TooltipRequest {
    fn trigger_id(&self) -> gpui::EntityId {
        self.trigger.entity_id()
    }

    fn is_alive(&self) -> bool {
        self.trigger.upgrade().is_some()
    }
}

/// The tooltip layer's lifecycle. Each phase owns the timer that ends it; replacing the phase drops (cancels) it.
enum Phase {
    /// Nothing shown and none shown recently: the next request waits for the show delay.
    Idle,
    /// A request waits for its show delay.
    Waiting {
        request: TooltipRequest,
        _show: Task<()>,
    },
    /// Shown until its trigger lets go.
    Shown { request: TooltipRequest },
    /// Shown while the pointer rests on the tooltip itself (WCAG 1.4.13 "hoverable"): its trigger letting go does
    /// not end it; the pointer leaving the tooltip does.
    Held { request: TooltipRequest },
    /// Still shown after its trigger let go, until the timer hides it. A request now switches at once.
    Lingering {
        request: TooltipRequest,
        _hide: Task<()>,
    },
}

impl Phase {
    fn request(&self) -> Option<&TooltipRequest> {
        match self {
            Phase::Idle => None,
            Phase::Waiting { request, .. }
            | Phase::Shown { request }
            | Phase::Held { request }
            | Phase::Lingering { request, .. } => Some(request),
        }
    }

    /// The request shown, while its trigger lives.
    fn shown(&self) -> Option<&TooltipRequest> {
        match self {
            Phase::Shown { request }
            | Phase::Held { request }
            | Phase::Lingering { request, .. } => Some(request),
            Phase::Idle | Phase::Waiting { .. } => None,
        }
        .filter(|request| request.is_alive())
    }
}

/// The window's tooltip: one at a time, mounted by [`Root`] above the content. Triggers reach it through
/// [`Tooltip`].
pub struct TooltipLayer {
    phase: Phase,
    /// The fade in, 0 to 1, restarted whenever a tooltip appears from nothing.
    reveal: Motion<f32>,
    _escape: Subscription,
}

impl TooltipLayer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Escape hides a shown tooltip wherever focus is (WAI-ARIA tooltip), and only the tooltip: it is taken
        // before any key binding sees it.
        let (layer, this_window) = (cx.weak_entity(), window.window_handle());
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != this_window || event.keystroke.key != "escape" {
                return;
            }
            let hid = layer.update(cx, |layer, cx| {
                let shown = layer.phase.shown().is_some();
                layer.dismiss(cx);
                shown
            });
            if hid.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Self {
            phase: Phase::Idle,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            _escape: escape,
        }
    }

    /// The text shown now, if any.
    pub fn shown_text(&self, cx: &App) -> Option<SharedString> {
        let trigger = self.phase.shown()?.trigger.upgrade()?;
        Some(trigger.read(cx).info.borrow().text.clone())
    }

    pub(crate) fn layer(window: &Window, cx: &App) -> Option<Entity<Self>> {
        Root::read(window, cx).ok()?.plugin::<Self>()
    }

    /// A trigger asks for its tooltip: at once while one shows (a switch) or with no delay, else after `delay`.
    fn show(
        &mut self,
        request: TooltipRequest,
        delay: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let showing = self.phase.shown().is_some();
        if showing || delay.is_zero() {
            if !showing {
                self.appear(&request, cx);
            }
            self.phase = Phase::Shown { request };
        } else {
            let show = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(delay).await;
                _ = this.update(cx, |this, cx| {
                    if let Phase::Waiting { request, .. } = &this.phase {
                        let request = request.clone();
                        this.appear(&request, cx);
                        this.phase = Phase::Shown { request };
                        cx.notify();
                    }
                });
            });
            self.phase = Phase::Waiting {
                request,
                _show: show,
            };
        }
        cx.notify();
    }

    /// The trigger let go (pointer left, focus left, finger lifted): a waiting request is dropped, a shown one stays
    /// for `linger`. Another trigger's request is left alone: hover leave and enter arrive in either order.
    fn leave(
        &mut self,
        trigger: gpui::EntityId,
        linger: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .phase
            .request()
            .is_none_or(|request| request.trigger_id() != trigger)
            || matches!(self.phase, Phase::Held { .. })
        {
            return;
        }
        self.phase = match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Shown { request } | Phase::Lingering { request, .. } => {
                let hide = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(linger).await;
                    _ = this.update(cx, |this, cx| {
                        if matches!(this.phase, Phase::Lingering { .. }) {
                            this.phase = Phase::Idle;
                            cx.notify();
                        }
                    });
                });
                Phase::Lingering {
                    request,
                    _hide: hide,
                }
            }
            Phase::Idle | Phase::Waiting { .. } => Phase::Idle,
            held @ Phase::Held { .. } => held,
        };
        cx.notify();
    }

    /// Hides at once and forgets the recent tooltip (Escape, a press).
    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Idle) {
            self.phase = Phase::Idle;
            cx.notify();
        }
    }

    /// The pointer moved onto the shown tooltip (`true`) or off it (`false`): held, it stays whatever its trigger
    /// does; let go, it lingers as if the pointer had left the trigger.
    fn hold(&mut self, held: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = match (std::mem::replace(&mut self.phase, Phase::Idle), held) {
            (
                Phase::Shown { request }
                | Phase::Held { request }
                | Phase::Lingering { request, .. },
                true,
            ) => Phase::Held { request },
            (Phase::Held { request }, false) => {
                let (trigger, linger) =
                    (request.trigger_id(), cx.theme().motion.tooltip_grace_period);
                self.phase = Phase::Shown { request };
                self.leave(trigger, linger, window, cx);
                return;
            }
            (phase @ (Phase::Idle | Phase::Waiting { .. }), _)
            | (phase @ (Phase::Shown { .. } | Phase::Lingering { .. }), false) => phase,
        };
        cx.notify();
    }

    fn appear(&mut self, request: &TooltipRequest, cx: &mut Context<Self>) {
        let Some(trigger) = request.trigger.upgrade() else {
            return;
        };
        let transition = trigger.read(cx).info.borrow().motion.open.clone();
        self.reveal.set(0.);
        self.reveal.to(1., transition);
    }
}

impl RootPlugin for TooltipLayer {
    fn has_open_layers(&self, _: &App) -> bool {
        self.phase.shown().is_some()
    }
}

impl Render for TooltipLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A trigger removed while its tooltip showed or waited took the request with it.
        if self
            .phase
            .request()
            .is_some_and(|request| !request.is_alive())
        {
            self.phase = Phase::Idle;
        }
        let Some(trigger) = self
            .phase
            .shown()
            .and_then(|request| request.trigger.upgrade())
        else {
            return div().into_any_element();
        };
        let info = trigger.read(cx).info.clone();
        let info = info.borrow();
        let reveal = self.reveal.sample(window, cx);
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let metrics = size.control(crate::ControlSize::Small);
        let (text, scale) = (theme.text.label_small, cx.text_scale_factor());
        let (surface, shadow) = (theme.material.tooltip, theme.shadow.sm.clone());
        let parts = theme.styles.tooltip.then(&info.parts);
        let layer = cx.weak_entity();
        deferred(
            div().child(
                // Placed from the trigger's bounds as it paints this frame: the tooltip follows a scroll, a resize
                // or a layout change.
                Positioner::side(info.bounds.get())
                    .tracked_trigger_bounds(info.bounds.clone())
                    .placement(info.placement)
                    .offset(size.overlay_offset)
                    .margin(size.overlay_margin)
                    .child(
                        div()
                            .id("tooltip")
                            .debug_selector(|| "tooltip".into())
                            .role(Role::Tooltip)
                            .when_some(info.accessibility_id.clone(), |this, id| {
                                this.accessibility_id(id)
                            })
                            .aria_label(info.text.clone())
                            .opacity(reveal)
                            .material(surface)
                            .text_color(colors.surface_foreground)
                            .typeset(text, scale)
                            .border(size.border_width)
                            .border_color(colors.border)
                            .rounded(radius.md)
                            .shadow(shadow)
                            .px(metrics.padding_x)
                            .py(metrics.gap)
                            // Long text wraps instead of running off the window.
                            .max_w(size.tooltip_max_width)
                            .refine_style(
                                &parts.resolve(TooltipPart::Surface, &[crate::State::Open]),
                            )
                            .on_hover(move |hovered, window, cx| {
                                if hover_by_touch(window) {
                                    return;
                                }
                                _ = layer.update(cx, |layer, cx| layer.hold(*hovered, window, cx));
                            })
                            .child(info.text.clone()),
                    ),
            ),
        )
        .with_priority(TOOLTIP_PRIORITY)
        .into_any_element()
    }
}

/// What a trigger's handlers and the layer read: refreshed every render (bounds every paint).
struct TriggerInfo {
    text: SharedString,
    accessibility_id: Option<SharedString>,
    placement: Placement,
    /// The trigger's bounds as it last painted, shared with the layer's positioner.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// A press hid the tooltip; it stays away until the pointer leaves the trigger.
    pressed: bool,
    /// This trigger's show delay, if not the theme's.
    show_delay: Option<Duration>,
    parts: StyleSheet<TooltipPart>,
    motion: TooltipMotion,
}

impl TriggerInfo {
    fn show_delay(&self, cx: &App) -> Duration {
        self.show_delay
            .unwrap_or(cx.theme().motion.tooltip_show_delay)
    }
}

/// A trigger's state across frames: its focus scope and the subscriptions that show the tooltip on keyboard focus.
struct TriggerState {
    focus: FocusHandle,
    info: Rc<RefCell<TriggerInfo>>,
    _focus: [Subscription; 2],
}

impl TriggerState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(false);
        let info = Rc::new(RefCell::new(TriggerInfo {
            text: SharedString::default(),
            accessibility_id: None,
            placement: Placement::Top,
            bounds: Rc::default(),
            pressed: false,
            show_delay: None,
            parts: StyleSheet::default(),
            motion: TooltipMotion::from_theme(&cx.theme().motion),
        }));
        let (weak, trigger) = (cx.weak_entity(), cx.entity_id());
        let focus_in = window.on_focus_in(&focus, cx, {
            let (info, weak) = (info.clone(), weak.clone());
            move |window, cx| {
                // Keyboard focus only (focus-visible): a click focuses its button too, and must not show it.
                if window.last_input_was_keyboard() {
                    let delay = info.borrow().show_delay(cx);
                    request_show(weak.clone(), delay, window, cx);
                }
            }
        });
        let focus_out = window.on_focus_out(&focus, cx, move |_, window, cx| {
            let linger = cx.theme().motion.tooltip_grace_period;
            request_leave(trigger, linger, window, cx);
        });
        Self {
            focus,
            info,
            _focus: [focus_in, focus_out],
        }
    }
}

fn request_show(
    trigger: WeakEntity<TriggerState>,
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(layer) = TooltipLayer::layer(window, cx) else {
        return;
    };
    let request = TooltipRequest { trigger };
    layer.update(cx, |layer, cx| layer.show(request, delay, window, cx));
}

fn request_leave(trigger: gpui::EntityId, linger: Duration, window: &mut Window, cx: &mut App) {
    if let Some(layer) = TooltipLayer::layer(window, cx) {
        layer.update(cx, |layer, cx| layer.leave(trigger, linger, window, cx));
    }
}

/// A tooltip on a trigger.
///
/// ```ignore
/// Tooltip::new("save-tip", "Save the file").trigger(Button::new("save").child("Save"))
/// ```
///
/// | Input | Result |
/// |---|---|
/// | Pointer rests on the trigger | Shows after `motion.tooltip_show_delay`; leaving keeps it `tooltip_grace_period`, and a trigger entered meanwhile switches at once |
/// | Keyboard focus moves onto it | Shows after the same delay; focus leaving hides it |
/// | Long press (touch) | Shows at once; stays `tooltip_touch_duration` after the finger lifts. A tap never shows it |
/// | Escape, a press on the trigger | Hides it |
/// | Screen reader | The trigger is described by the text (`aria_description`); the tooltip is a `Tooltip` node |
///
/// The window's root view must be a [`Root`]; without one only the description is set.
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    text: SharedString,
    accessibility_id: Option<SharedString>,
    placement: Placement,
    show_delay: Option<Duration>,
    style: StyleRefinement,
    parts: StyleSheet<TooltipPart>,
    motion: Option<Customize<TooltipMotion>>,
    trigger: Option<AnyElement>,
}

impl Tooltip {
    /// A tooltip showing `text`, above its trigger by default.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            accessibility_id: None,
            placement: Placement::Top,
            show_delay: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            trigger: None,
        }
    }

    /// How long the pointer or keyboard focus rests on this trigger before the tooltip shows (gpui-kit's
    /// `show_delay`, Flutter's `waitDuration`); the theme's `motion.tooltip_show_delay` otherwise.
    pub fn show_delay(mut self, delay: Duration) -> Self {
        self.show_delay = Some(delay);
        self
    }

    /// The side the tooltip prefers; it flips when it does not fit. `Top` by default.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The identifier accessibility clients and UI tests see for the tooltip's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// The element the tooltip describes. Its accessibility description becomes the text.
    pub fn trigger(mut self, trigger: impl StatefulInteractiveElement + IntoElement) -> Self {
        self.trigger = Some(
            trigger
                .aria_description(self.text.clone())
                .into_any_element(),
        );
        self
    }
}

crate::state_style::stylable!(
    Tooltip,
    TooltipPart,
    parts,
    "Styles `part` while the tooltip is in `state`: `Open` (whenever it shows), over its base style.",
    TooltipMotion,
    motion,
    "Changes the tooltip's transitions, starting from the theme's.",
);

/// Styles the box around the trigger.
impl Styled for Tooltip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, TriggerState::new);
        let (trigger, weak) = (state.entity_id(), state.downgrade());
        let (focus, info) = {
            let state = state.read(cx);
            (state.focus.clone(), state.info.clone())
        };
        let motion = TooltipMotion::from_theme(&cx.theme().motion);
        {
            let mut info = info.borrow_mut();
            info.text = self.text;
            info.accessibility_id = self.accessibility_id;
            info.placement = self.placement;
            info.show_delay = self.show_delay;
            info.parts = self.parts;
            info.motion = match self.motion {
                Some(build) => build(motion),
                None => motion,
            };
        }
        div()
            .id(self.id)
            .track_focus(&focus)
            .on_hover({
                let (info, weak) = (info.clone(), weak.clone());
                move |hovered, window, cx| {
                    if hover_by_touch(window) {
                        return;
                    }
                    let linger = cx.theme().motion.tooltip_grace_period;
                    if !*hovered {
                        info.borrow_mut().pressed = false;
                        request_leave(trigger, linger, window, cx);
                    } else if !info.borrow().pressed {
                        let delay = info.borrow().show_delay(cx);
                        request_show(weak.clone(), delay, window, cx);
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let info = info.clone();
                move |_, window, cx| {
                    // A finger's synthesized press: the long press that showed the tooltip lifting.
                    if press_by_touch(window) {
                        return;
                    }
                    info.borrow_mut().pressed = true;
                    if let Some(layer) = TooltipLayer::layer(window, cx) {
                        layer.update(cx, |layer, cx| layer.dismiss(cx));
                    }
                }
            })
            .refine_style(&self.style)
            .children(self.trigger)
            // The tooltip is placed by the trigger's bounds in a later frame.
            .child({
                let info = info.clone();
                measure(move |bounds, _, _| info.borrow().bounds.replace(bounds) != bounds)
            })
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, _| {
                        let weak = weak.clone();
                        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                            // Only the topmost element hears the long press: a popup, a dialog or any covering
                            // surface painted over the trigger takes it, as the context menu's own guard does.
                            if !phase.bubble()
                                || !bounds.contains(&event.start_position)
                                || !hitbox.is_hovered(window)
                            {
                                return;
                            }
                            match event.phase {
                                // Claim the press (GPUI then sends its end here, and no tap follows), unless
                                // something inside claimed it first, a context menu say.
                                TouchPhase::Started if !window.default_prevented() => {
                                    window.prevent_default();
                                    request_show(weak.clone(), Duration::ZERO, window, cx)
                                }
                                TouchPhase::Started => {}
                                TouchPhase::Ended | TouchPhase::Cancelled => {
                                    let linger = cx.theme().motion.tooltip_touch_duration;
                                    request_leave(trigger, linger, window, cx);
                                }
                                TouchPhase::Moved => {}
                            }
                        });
                    },
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
    }
}

pub mod elastic;
#[cfg(test)]
mod tests; // the generic tooltip: grows from its anchor after a short delay
