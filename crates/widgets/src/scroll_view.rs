// Pull to refresh after flutter/flutter packages/flutter/lib/src/material/refresh_indicator.dart and
// packages/flutter/lib/src/cupertino/refresh.dart @ 3.50.1 (the rules are ported in refresh.rs; the indicator's
// snap and dismiss timings). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// React Native's `RefreshControl` is the API reference only (an `onRefresh` that ends with the work), no code.

//! A vertical scroll view: GPUI's scroll container (with the fork's Flutter physics and overscroll, patches 0012 and
//! 0017), focusable and scrolled by keys, with an optional pull to refresh. See docs/widgets-lists.md.

use crate::i18n::{Text, text};
use std::{f32::consts::TAU, rc::Rc};

use gpui::{
    AnyElement, App, AppContext as _, Context, DispatchPhase, Div, ElementId, Entity, FocusHandle,
    Hsla, InteractiveElement as _, IntoElement, KeyBinding, ParentElement, PathBuilder, Pixels,
    Point, RenderOnce, Role, ScrollEvent, ScrollHandle, ScrollSource, SharedString, Stateful,
    StatefulInteractiveElement as _, StatusBarTapEvent, StyleRefinement, Styled, Task, TouchPhase,
    Window, accesskit::Action, actions, canvas, div, point, prelude::FluentBuilder as _, px,
};
use parallax_motion::{Motion, Transition};
use web_time::Instant;

use crate::{
    ActiveTheme as _, Customize, MotionTokens, ScrollbarAxis, Scrollbars, State, StyleSheet,
    StyledExt as _,
    actions::{SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp},
    part_draw::ring_style,
    part_style::{apply_pointer, ring_and_press},
    refresh::{RefreshEffect, RefreshInput, RefreshState},
    theme_lists::RefreshRule,
};

actions!(
    scroll_view,
    [
        /// Refreshes the focused scroll view or list (F5, or Ctrl+R / Cmd+R).
        Refresh
    ]
);

/// The key context of a scroll view; its keys scroll it and refresh it.
pub(crate) const CONTEXT: &str = "ScrollView";

/// The keys a scroll view answers: arrows a line, Page Up and Down a page, Home and End the ends (WCAG 2.1.1: a
/// scrollable region scrolls by keyboard), F5 and the platform's Ctrl or Cmd + R refresh.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("f5", Refresh, Some(CONTEXT)),
        KeyBinding::new("ctrl-r", Refresh, Some(CONTEXT)),
        KeyBinding::new("cmd-r", Refresh, Some(CONTEXT)),
    ]);
}

/// The app's refresh: starts the work and returns the task that finishes with it (Flutter's `onRefresh` future).
pub type RefreshHandler = Rc<dyn Fn(&mut Window, &mut App) -> Task<()>>;

/// Draws the refresh indicator in place of the default spinner: given the state and the pull's progress (0 to 1).
pub type IndicatorSlot = Rc<dyn Fn(RefreshState, f32, &mut Window, &mut App) -> AnyElement>;

/// A scroll view's pieces, for [`ScrollView::part`] and [`ScrollView::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScrollViewPart {
    /// The outer box (GPUI's [`Styled`] on the scroll view styles it too).
    Root,
    /// The scrolled box inside it: padding and gap between the children.
    Content,
    /// The refresh indicator's box: its background, border, shadow and size.
    Indicator,
    /// The default spinner's stroke colour (`text_color`) inside the indicator.
    Spinner,
}

/// The transitions a scroll view runs; defaults from `theme.motion`. Change them with [`ScrollView::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ScrollViewMotion {
    /// The indicator moving to where it rests while refreshing, and the content making room for it
    /// (`theme.motion.refresh_snap`).
    pub snap: Transition,
    /// The indicator going away after a refresh or a cancelled pull (`theme.motion.refresh_dismiss`).
    pub dismiss: Transition,
    /// The content going back to its top when the status bar is tapped, iOS (`theme.motion.scroll_to_top`).
    pub to_top: Transition,
}

impl ScrollViewMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            snap: motion.refresh_snap.clone(),
            dismiss: motion.refresh_dismiss.clone(),
            to_top: motion.scroll_to_top.clone(),
        }
    }

    /// The indicator moving to its resting place.
    pub fn snap(mut self, transition: impl Into<Transition>) -> Self {
        self.snap = transition.into();
        self
    }

    /// The indicator going away.
    pub fn dismiss(mut self, transition: impl Into<Transition>) -> Self {
        self.dismiss = transition.into();
        self
    }

    /// The content going back to its top on a status-bar tap.
    pub fn to_top(mut self, transition: impl Into<Transition>) -> Self {
        self.to_top = transition.into();
        self
    }
}

/// Whether a touch or trackpad pan is on (only its scroll events pull; a wheel or the momentum after a fling never
/// does, as Flutter needs `dragDetails`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pan {
    Off,
    On,
}

impl Pan {
    /// The pan after `event`, and the pull input it makes, if any.
    fn step(self, event: &ScrollEvent) -> (Pan, Option<RefreshPan>) {
        let pans = event.source == ScrollSource::Touch || event.delta.precise();
        match (self, event.touch_phase, pans) {
            (_, _, false) => (self, None),
            (_, TouchPhase::Started, true) => (Pan::On, Some(RefreshPan::Move)),
            (Pan::On, TouchPhase::Moved, true) => (Pan::On, Some(RefreshPan::Move)),
            (Pan::On, TouchPhase::Ended | TouchPhase::Cancelled, true) => {
                (Pan::Off, Some(RefreshPan::End))
            }
            (Pan::Off, TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled, true) => {
                (Pan::Off, None)
            }
        }
    }
}

/// What a pan's scroll event means for a pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefreshPan {
    Move,
    End,
}

/// The pull-to-refresh machinery a scroll view and a virtual list share: the state, the pan, the indicator's motions
/// and the running refresh.
pub(crate) struct Refresher {
    state: RefreshState,
    pan: Pan,
    top: Motion<f32>,
    inset: Motion<f32>,
    opacity: Motion<f32>,
    targets: (f32, f32, f32),
    viewport: Pixels,
    spin_since: Option<Instant>,
    _task: Option<Task<()>>,
}

impl Refresher {
    pub(crate) fn new(motion: &MotionTokens) -> Self {
        let motion = |value| Motion::new(value).with_reduce_motion(motion.reduce_motion);
        Self {
            state: RefreshState::Idle,
            pan: Pan::Off,
            top: motion(-1000.),
            inset: motion(0.),
            opacity: motion(1.),
            targets: (-1000., 0., 1.),
            viewport: px(0.),
            spin_since: None,
            _task: None,
        }
    }

    /// A scroll event reached the scroll view after its container scrolled; `at_top`: the content is at (or past) its
    /// top now.
    pub(crate) fn scroll(
        &mut self,
        event: &ScrollEvent,
        at_top: bool,
        refresh: Option<&RefreshHandler>,
        rule: &RefreshRule,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (pan, input) = self.pan.step(event);
        self.pan = pan;
        let delta = event.delta.pixel_delta(window.line_height()).y;
        let input = match input {
            Some(RefreshPan::Move) => RefreshInput::Pull { delta, at_top },
            Some(RefreshPan::End) => RefreshInput::Release,
            None => return,
        };
        self.input(input, refresh, rule, window, cx);
    }

    /// Feeds `input` to the state machine and runs its effect: a refresh calls `refresh` (none: the view has no
    /// pull to refresh, so nothing starts one) and feeds `Finished` when its task ends.
    pub(crate) fn input(
        &mut self,
        input: RefreshInput,
        refresh: Option<&RefreshHandler>,
        rule: &RefreshRule,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (next, effect) = self.state.next(input, rule, self.viewport);
        let refresh = match (effect, refresh) {
            (RefreshEffect::None, _) => None,
            (RefreshEffect::Refresh { .. }, Some(refresh)) => Some(refresh),
            (RefreshEffect::Refresh { .. }, None) => return,
        };
        if next == self.state {
            return;
        }
        self.state = next;
        if let (Some(refresh), RefreshEffect::Refresh { haptic }) = (refresh, effect) {
            if let Some(haptic) = rule.haptic.filter(|_| haptic) {
                window.perform_haptic(haptic);
            }
            let task = refresh(window, cx);
            let rule = *rule;
            self._task = Some(cx.spawn_in(window, async move |this, cx| {
                task.await;
                this.update_in(cx, |this, window, cx| {
                    this.input(RefreshInput::Finished, None, &rule, window, cx)
                })
                .ok();
            }));
        }
        cx.notify();
        window.refresh();
    }

    /// This frame's indicator top, content inset and opacity, moved toward the state's targets, and the spinner's
    /// angle. A drag sets them directly; every other change animates by `motion`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn frame(
        &mut self,
        viewport: Pixels,
        size: Pixels,
        rule: &RefreshRule,
        motion: &ScrollViewMotion,
        reduce: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> IndicatorFrame {
        self.viewport = viewport;
        let state = self.state;
        let top = f32::from(state.indicator_top(rule, viewport, size));
        let inset = f32::from(state.inset(rule));
        let opacity = match state {
            RefreshState::Done => 0.,
            _ => 1.,
        };
        let targets = (top, inset, opacity);
        if targets != self.targets {
            let following = matches!(
                state,
                RefreshState::Dragging { .. } | RefreshState::Armed { .. }
            );
            let transition = match state {
                RefreshState::Refreshing => motion.snap.clone(),
                _ => motion.dismiss.clone(),
            };
            for (motion, (old, new)) in [
                (&mut self.top, (self.targets.0, top)),
                (&mut self.inset, (self.targets.1, inset)),
                (&mut self.opacity, (self.targets.2, opacity)),
            ] {
                match (following, old == new) {
                    (_, true) => {}
                    (true, false) => motion.set(new),
                    (false, false) => motion.to(new, transition.clone()),
                }
            }
            self.targets = targets;
        }
        let frame = IndicatorFrame {
            state,
            progress: state.progress(rule, viewport),
            top: px(self.top.sample(window, cx)),
            inset: px(self.inset.sample(window, cx)),
            opacity: self.opacity.sample(window, cx),
            angle: self.spin(reduce, window, cx),
        };
        let resting =
            !self.top.is_animating() && !self.inset.is_animating() && !self.opacity.is_animating();
        if state == RefreshState::Done && resting {
            // `_dismiss`'s end: the indicator is gone, so the next pull starts fresh.
            (self.state, _) = state.next(RefreshInput::Settled, rule, viewport);
            self.opacity.set(1.);
            self.top
                .set(f32::from(self.state.indicator_top(rule, viewport, size)));
            // Done still holds an inset style's content down; Idle does not. Move it back with the rest.
            self.inset.set(f32::from(self.state.inset(rule)));
            self.targets = (self.top.value(), self.inset.value(), 1.);
            cx.notify();
        }
        frame
    }

    /// The spinner's angle while refreshing: a turn a second, still under reduced motion.
    fn spin(&mut self, reduce: bool, window: &mut Window, cx: &App) -> f32 {
        match (self.state.is_refreshing(), reduce) {
            (true, false) => {
                let now = cx.background_executor().now();
                let since = *self.spin_since.get_or_insert(now);
                window.request_animation_frame();
                (now - since).as_secs_f32() * TAU
            }
            (true, true) | (false, _) => {
                self.spin_since = None;
                0.
            }
        }
    }
}

/// What the indicator draws this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IndicatorFrame {
    pub state: RefreshState,
    pub progress: f32,
    pub top: Pixels,
    pub inset: Pixels,
    pub opacity: f32,
    pub angle: f32,
}

/// Hears every scroll event over `bounds` in the capture phase, before the container scrolls (patch 0111 stops a
/// moving container's events, so a pushed-back pull would never bubble out) and feeds the pull. `at_top`: the content
/// is at (or past) its top before the event, Flutter's `extentBefore == 0`.
pub(crate) fn pull_layer(
    refresher: Entity<Refresher>,
    refresh: Option<RefreshHandler>,
    rule: RefreshRule,
    at_top: impl Fn(&App) -> bool + 'static,
) -> impl IntoElement {
    let at_top = Rc::new(at_top);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (refresher, refresh, at_top) = (refresher.clone(), refresh.clone(), at_top.clone());
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !bounds.contains(&event.position) {
                    return;
                }
                let at_top = at_top(cx);
                refresher.update(cx, |refresher, cx| {
                    refresher.scroll(event, at_top, refresh.as_ref(), &rule, window, cx)
                })
            });
        },
    )
    .absolute()
    .size_full()
    .top_0()
    .left_0()
}

/// Hears a status-bar tap (iOS, fork patch 0171) for a scroll view that scrolls to the top. The tap has no position,
/// so every scroll view's listener hears it in the bubble phase, the frontmost first (of nested views, the outer one,
/// whose layer paints after its content); the first `take`s it and stops it, as Flutter's foreground primary scroll
/// view takes it alone.
pub(crate) fn status_bar_layer(take: impl Fn(&mut Window, &mut App) + 'static) -> impl IntoElement {
    let take = Rc::new(take);
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let take = take.clone();
            window.on_mouse_event(move |_: &StatusBarTapEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    take(window, cx);
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// A refresh indicator: the app's slot or the default spinner, in the indicator box, as a screen reader's "Refresh"
/// button (busy while refreshing). Shared by the scroll view and the virtual list.
#[allow(clippy::too_many_arguments)]
pub(crate) fn indicator(
    id: &ElementId,
    accessibility_id: Option<SharedString>,
    frame: IndicatorFrame,
    label: SharedString,
    slot: Option<&IndicatorSlot>,
    parts: &StyleSheet<ScrollViewPart>,
    request: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let busy = frame.state.is_refreshing();
    let states: Vec<State> = busy.then_some(State::Busy).into_iter().collect();
    let content = match slot {
        Some(slot) => slot(frame.state, frame.progress, window, cx),
        None => {
            let color: Hsla = parts
                .resolve(ScrollViewPart::Spinner, &states)
                .text
                .color
                .unwrap_or(cx.theme().colors.primary);
            spinner(frame, cx.theme().lists.spinner_size, color).into_any_element()
        }
    };
    let theme = cx.theme();
    let (colors, size) = (theme.colors, theme.lists.spinner_size);
    div()
        .id(ElementId::Name(format!("{id}-refresh").into()))
        .role(Role::Button)
        .when_some(accessibility_id, |this, id| {
            this.accessibility_id(format!("{id}-refresh"))
        })
        .aria_label(label)
        .aria_busy(busy)
        // A listener, not a click: an idle indicator sits above the viewport, where a click at its centre lands on
        // nothing.
        .on_a11y_action(Action::Click, move |_, window, cx| request(window, cx))
        .absolute()
        .top(frame.top)
        .left_0()
        .right_0()
        .mx_auto()
        .size(size + theme.size.border_width * 2.)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius.full)
        .bg(colors.surface)
        .border(theme.size.border_width)
        .border_color(colors.border)
        .shadow(theme.shadow.sm.clone())
        .opacity(frame.opacity)
        .child(content)
        .refine_style(&parts.resolve(ScrollViewPart::Indicator, &states))
}

/// The default spinner: an arc that grows with the pull (Material's progress indicator) and turns while refreshing.
fn spinner(frame: IndicatorFrame, size: Pixels, color: Hsla) -> impl IntoElement {
    let sweep = match frame.state.is_refreshing() {
        true => 0.75,
        false => 0.8 * frame.progress,
    };
    let (start, stroke) = (frame.angle, size / 9.);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if sweep <= 0. {
                return;
            }
            let radius = (bounds.size.width.min(bounds.size.height) - stroke) / 2.;
            let center = bounds.center();
            let at = |turn: f32| -> Point<Pixels> {
                let angle = start + turn * TAU - TAU / 4.;
                point(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            };
            // A polyline of 48 segments a turn draws the arc smoothly at indicator sizes.
            let steps = (48. * sweep).ceil().max(2.) as usize;
            let mut path = PathBuilder::stroke(stroke);
            path.move_to(at(0.));
            for step in 1..=steps {
                path.line_to(at(sweep * step as f32 / steps as f32));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(size)
}

/// A vertical scroll view: its children in GPUI's scroll container, a Tab stop that arrows, Page Up and Down, Home
/// and End scroll, and with [`ScrollView::on_refresh`] a pull to refresh (touch or trackpad, F5 or Ctrl/Cmd+R, a
/// screen reader's "Refresh" button).
///
/// ```ignore
/// ScrollView::new("feed")
///     .on_refresh(|_, cx| cx.spawn(async move |cx| load(cx).await))
///     .children(posts)
/// ```
#[derive(IntoElement)]
pub struct ScrollView {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<ScrollViewPart>,
    motion: Option<Customize<ScrollViewMotion>>,
    children: Vec<AnyElement>,
    refresh: Option<RefreshHandler>,
    indicator: Option<IndicatorSlot>,
    label: Option<SharedString>,
    refresh_label: SharedString,
    handle: Option<ScrollHandle>,
    focus: Option<FocusHandle>,
    accessibility_id: Option<SharedString>,
    scrollbars: Scrollbars,
    scrolls_to_top: bool,
}

/// Per-scroll-view state kept across frames.
struct ScrollViewState {
    handle: ScrollHandle,
    focus: FocusHandle,
    refresher: Entity<Refresher>,
    /// The offset's way back to the top after a status-bar tap; it drives the offset while it animates.
    to_top: Motion<f32>,
}

impl ScrollView {
    /// An empty vertical scroll view.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            children: Vec::new(),
            refresh: None,
            indicator: None,
            label: None,
            refresh_label: text(Text::Refresh).into(),
            handle: None,
            focus: None,
            accessibility_id: None,
            scrollbars: Scrollbars::Auto,
            scrolls_to_top: true,
        }
    }

    /// Turns pull to refresh on: `refresh` starts the work and returns the task that ends with it; the indicator
    /// spins until then.
    pub fn on_refresh(
        mut self,
        refresh: impl Fn(&mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.refresh = Some(Rc::new(refresh));
        self
    }

    /// Draws the refresh indicator's content instead of the default spinner (a render prop: state and progress in).
    pub fn indicator(
        mut self,
        slot: impl Fn(RefreshState, f32, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.indicator = Some(Rc::new(slot));
        self
    }

    /// The scroll view's accessible name.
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

    /// The identifier accessibility clients and UI tests see for the scroll view (its refresh button: the id and `-refresh`).
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// The refresh button's accessible name (default "Refresh"), for the app's language.
    pub fn refresh_label(mut self, label: impl Into<SharedString>) -> Self {
        self.refresh_label = label.into();
        self
    }

    /// Scrolls with the app's handle (to read or set the offset) instead of its own.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Whether it shows a scrollbar (default by pointer type: auto-hiding for a finger, always for a mouse).
    pub fn scrollbar(mut self, scrollbars: Scrollbars) -> Self {
        self.scrollbars = scrollbars;
        self
    }

    /// Uses the app's focus handle for the scroll view's Tab stop.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// Whether a tap on the status bar (iOS) scrolls it to the top (default true, as React Native's `scrollsToTop`).
    /// The frontmost scroll view that has it on takes the tap; turn it off on the others to pick one.
    pub fn scrolls_to_top(mut self, on: bool) -> Self {
        self.scrolls_to_top = on;
        self
    }
}

crate::state_style::stylable!(
    ScrollView,
    ScrollViewPart,
    parts,
    "Refines `part` while the scroll view is in `state`: `FocusVisible` (root) or `Busy` (refreshing).",
    ScrollViewMotion,
    motion,
    "Changes the scroll view's transitions, starting from the theme's.",
);

impl Styled for ScrollView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ScrollView {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// How far a key scrolls a view: (offset now, max offset (negative), viewport height, line) → new offset. GPUI's
/// offsets are negative going down.
pub(crate) fn key_scroll(
    key: KeyScroll,
    offset: Pixels,
    max: Pixels,
    viewport: Pixels,
    line: Pixels,
) -> Pixels {
    // Key → distance (positive moves the content up, showing what is below). Flutter's `ScrollAction` pages by
    // 80% of the viewport; a line is the window's line height times three, as browsers do.
    let target = match key {
        KeyScroll::Up => offset + line * 3.,
        KeyScroll::Down => offset - line * 3.,
        KeyScroll::PageUp => offset + viewport * 0.8,
        KeyScroll::PageDown => offset - viewport * 0.8,
        KeyScroll::Home => px(0.),
        KeyScroll::End => -max,
    };
    target.clamp(-max, px(0.))
}

/// A key that scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyScroll {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

impl RenderOnce for ScrollView {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx
            .theme()
            .styles
            .scroll_view
            .then(&StyleSheet::instance(ScrollViewPart::Root, &self.style))
            .then(&self.parts);
        let theme = cx.theme();
        let rule = theme.lists.refresh.rule();
        let size = theme.size;
        let ring_look = ring_style(theme, false);
        let spinner_size = theme.lists.spinner_size;
        let reduce = theme.motion.reduce_motion.resolve(cx.reduce_motion());
        let motion = ScrollViewMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let tokens = theme.motion.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ScrollViewState {
            handle: ScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
            refresher: cx.new(|_| Refresher::new(&tokens)),
            to_top: Motion::new(0.).with_reduce_motion(tokens.reduce_motion),
        });
        let (handle, focus, refresher) = {
            let state = state.read(cx);
            (
                self.handle.clone().unwrap_or_else(|| state.handle.clone()),
                self.focus.clone().unwrap_or_else(|| state.focus.clone()),
                state.refresher.clone(),
            )
        };
        // While the scroll to the top runs, it sets the offset each frame.
        let to_top = state.update(cx, |state, cx| {
            state
                .to_top
                .is_animating()
                .then(|| state.to_top.sample(window, cx))
        });
        if let Some(y) = to_top {
            handle.set_offset(point(handle.offset().x, px(y)));
        }
        let viewport = handle.bounds().size.height;
        let frame = refresher.update(cx, |refresher, cx| {
            refresher.frame(viewport, spinner_size, &rule, &motion, reduce, window, cx)
        });
        let busy = frame.state.is_refreshing();
        let states: Vec<State> = busy.then_some(State::Busy).into_iter().collect();

        let request = {
            let (refresher, refresh) = (refresher.clone(), self.refresh.clone());
            move |window: &mut Window, cx: &mut App| {
                refresher.update(cx, |refresher, cx| {
                    refresher.input(RefreshInput::Request, refresh.as_ref(), &rule, window, cx)
                })
            }
        };
        let indicator = self.refresh.is_some().then(|| {
            indicator(
                &self.id,
                self.accessibility_id.clone(),
                frame,
                self.refresh_label.clone(),
                self.indicator.as_ref(),
                &self.parts,
                request.clone(),
                window,
                cx,
            )
        });
        let scroll_by_key = |key: KeyScroll| {
            let handle = handle.clone();
            move |window: &mut Window| {
                let to = key_scroll(
                    key,
                    handle.offset().y,
                    handle.max_offset().y,
                    handle.bounds().size.height,
                    window.line_height(),
                );
                handle.set_offset(point(handle.offset().x, to));
                window.refresh();
            }
        };

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .min_h_0()
            .child(
                div()
                    .id(ElementId::Name(format!("{}-viewport", self.id).into()))
                    .role(Role::ScrollView)
                    .when_some(self.label, |this, label| this.aria_label(label))
                    .when_some(self.accessibility_id.clone(), |this, id| {
                        this.accessibility_id(id)
                    })
                    .key_context(CONTEXT)
                    .track_focus(&focus)
                    .track_scroll(&handle)
                    .overflow_y_scroll()
                    .flex_grow(1.)
                    .min_h_0()
                    .border(size.focus_ring_width)
                    .border_color(gpui::transparent_black())
                    // The viewport takes focus, so it shows the root's keyboard ring.
                    .map(|this| {
                        apply_pointer(
                            &self.parts,
                            ScrollViewPart::Root,
                            this,
                            &ring_and_press(ring_look.clone(), None),
                            None,
                        )
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::Up);
                        move |_: &SelectUp, window, _| scroll(window)
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::Down);
                        move |_: &SelectDown, window, _| scroll(window)
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::PageUp);
                        move |_: &SelectPageUp, window, _| scroll(window)
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::PageDown);
                        move |_: &SelectPageDown, window, _| scroll(window)
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::Home);
                        move |_: &SelectFirst, window, _| scroll(window)
                    })
                    .on_action({
                        let scroll = scroll_by_key(KeyScroll::End);
                        move |_: &SelectLast, window, _| scroll(window)
                    })
                    .when(self.refresh.is_some(), |this| {
                        let request = request.clone();
                        this.on_action(move |_: &Refresh, window, cx| request(window, cx))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .pt(frame.inset)
                            .children(self.children)
                            .refine_style(&self.parts.resolve(ScrollViewPart::Content, &states)),
                    ),
            )
            .children(self.refresh.is_some().then(|| {
                let handle = handle.clone();
                pull_layer(refresher.clone(), self.refresh.clone(), rule, move |_| {
                    handle.offset().y >= px(0.)
                })
            }))
            .when(self.scrolls_to_top, |this| {
                let (state, handle, transition) =
                    (state.clone(), handle.clone(), motion.to_top.clone());
                this.child(status_bar_layer(move |_, cx| {
                    state.update(cx, |state, cx| {
                        state.to_top.set(f32::from(handle.offset().y));
                        state.to_top.to(0., transition.clone());
                        cx.notify();
                    });
                }))
            })
            .when(to_top.is_some(), |this| {
                let state = state.clone();
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let state = state.clone();
                            window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                                // A new pan (touch or trackpad) or a wheel notch takes the content back, as a drag
                                // interrupts Flutter's `animateTo`; a fling's momentum does not.
                                let interrupts = event.touch_phase == TouchPhase::Started
                                    || !event.delta.precise();
                                if phase == DispatchPhase::Capture
                                    && bounds.contains(&event.position)
                                    && interrupts
                                {
                                    state.update(cx, |state, _| state.to_top.stop());
                                }
                            });
                        },
                    )
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
                )
            })
            .children(self.scrollbars.bar(
                ElementId::Name(format!("{}-scrollbar", self.id).into()),
                &handle,
                ScrollbarAxis::Vertical,
            ))
            .children(indicator)
            .refine_style(&self.parts.resolve(ScrollViewPart::Root, &states))
    }
}

#[cfg(test)]
mod tests;
