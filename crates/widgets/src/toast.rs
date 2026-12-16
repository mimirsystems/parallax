// Ported from longbridge/gpui-kit crates/base/src/toast.rs @ 57db94a (`ToastStack`: measured heights, the
// collapsed/expanded stack on springs, hover and focus expanding it; `Toast`'s alert semantics) and
// crates/component/src/notification.rs (`NotificationList`: the per-window host, placement from the window's
// anchor in the layout direction, close by id, the title/message/action/close content). Copyright 2024 - 2026
// Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The swipe to dismiss uses Flutter's `Dismissible` (swipe.rs, `Dismiss`) and ports `SnackBar` (a live region
// that announces without taking focus; with an action it does not time out while a screen reader runs,
// `accessibleNavigation`): flutter/flutter packages/flutter/lib/src/widgets/dismissible.dart and
// packages/flutter/lib/src/material/snack_bar.dart @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE. Behaviour after Sonner (emilkowalski/sonner, MIT, see third_party/sonner/LICENSE):
// pause on hover, focus, a held pointer and a hidden page; update by id; `toast.promise` (loading → success or
// error); a hotkey that moves focus to the toasts (Radix Toast's F8 viewport hotkey, here F6 by default).
//
// Changed: the host is a `RootPlugin` painting above dialogs; one timer armed for the next deadline replaces the
// notification list's polling clock; enter, exit, reflow and swipe are parallax-motion motions (`ToastMotion`); the
// look comes from the theme (`theme.feedback`), styled per part and state. Dropped: system (OS) notifications,
// per-toast placement and `id1` type-keyed ids (an id is a string), the `Notification` entity per toast.

//! Toasts and snack bars: short messages shown above the app, one at a time or stacked, that go by themselves.
//! `Toasts::show(window, cx, Toast::new("Saved"))`. See docs/widgets-toast.md.

use crate::i18n::{Text, text};
use std::{cell::Cell, future::Future, rc::Rc, time::Duration};

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement, Keystroke, Modifiers, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, PointerDevice, Render, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Task, TouchEvent,
    TouchPhase, Window, accesskit::Live, anchored, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px, relative,
};
use parallax_motion::{Motion, Release, Transition};
use web_time::Instant;

mod manager;

pub use manager::{Life, ToastCloseReason, ToastId, ToastMode};
pub(crate) use manager::{PauseReason, ToastManager, stack_geometry};

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ControlSize, Customize, Error,
    LayoutDirection, Root, RootPlugin, State, Status, StyleSheet, StyledExt as _,
    animate::Tracked,
    glass::{Arrival, arrive_material},
    logical_anchor,
    measure::measure,
    part_draw::ring_style,
    part_style::{apply_part, ring_and_press},
    pointer::{Holder, hover_by_touch, press_by_touch},
    positioner::window_margin,
    spinner::Spinner,
    theme_feedback::FeedbackMotionTokens,
    theme_text::Typeset as _,
    theme_tokens::{Material, MaterialExt as _},
};

/// Deferred paint priority of toasts: above popups and dialogs, below tooltips.
pub const TOAST_PRIORITY: usize = 150;

pub(crate) fn init(cx: &mut App) {
    Root::register_plugin(cx, Toasts::new);
}

type Slot = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type CloseHandler = Rc<dyn Fn(ToastCloseReason, &mut Window, &mut App)>;

/// A toast's pieces, for [`Toast::part`] and [`ToastConfig::part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToastPart {
    /// The box that holds every toast (placed at the configured corner). GPUI's `Styled` on [`ToastConfig`] too.
    Region,
    /// One toast: fill, border, radius, shadow, padding. GPUI's `Styled` on [`Toast`] styles it too.
    Surface,
    /// The status glyph, spinner or the app's icon.
    Icon,
    /// The title text.
    Title,
    /// The description text under the title.
    Description,
    /// The action button's surface: fill, label colour, radius, padding (its rows reach the [`Button`] as
    /// `ButtonPart::Surface`, in the button's own states).
    Action,
    /// The close button's surface, as `Action`.
    Close,
}

/// The transitions toasts run; defaults from `theme.feedback.motion`. Change them per toast with [`Toast::motion`]
/// or for every toast with [`ToastConfig::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ToastMotion {
    /// Coming in: fades in and slides from its edge.
    pub enter: Transition,
    /// Going: fades out (and keeps moving the way it was swiped).
    pub exit: Transition,
    /// Moving to a new place in the stack.
    pub reflow: Transition,
    /// Going back after a swipe that did not dismiss.
    pub settle: Transition,
}

impl ToastMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &FeedbackMotionTokens) -> Self {
        Self {
            enter: motion.toast_enter.clone(),
            exit: motion.toast_exit.clone(),
            reflow: motion.toast_reflow.clone(),
            settle: motion.toast_settle.clone(),
        }
    }

    /// Brings a toast in with `transition`.
    pub fn enter(mut self, transition: impl Into<Transition>) -> Self {
        self.enter = transition.into();
        self
    }

    /// Takes a toast out with `transition`.
    pub fn exit(mut self, transition: impl Into<Transition>) -> Self {
        self.exit = transition.into();
        self
    }

    /// Moves a toast to its new place in the stack with `transition`.
    pub fn reflow(mut self, transition: impl Into<Transition>) -> Self {
        self.reflow = transition.into();
        self
    }

    /// Brings a toast back after a swipe that did not dismiss it with `transition`.
    pub fn settle(mut self, transition: impl Into<Transition>) -> Self {
        self.settle = transition.into();
        self
    }
}

/// What a toast shows before its text.
#[derive(Clone)]
#[non_exhaustive]
pub enum ToastIcon {
    /// Its status's glyph (none for `Status::Neutral`).
    Status,
    /// A spinner: work in progress ([`Toasts::promise`] shows one while it waits).
    Spinner,
    /// Nothing.
    None,
    /// The app's element.
    Custom(Slot),
}

/// How long a toast stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTimeout {
    /// The theme's `feedback.toast.duration`; with an action, until closed while a screen reader runs (Flutter).
    Theme,
    /// Goes after this long.
    After(Duration),
    /// Until closed.
    Never,
}

/// Which way a toast is swiped away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastSwipe {
    /// Toward the top edge.
    Up,
    /// Toward the bottom edge.
    Down,
    /// Toward the start edge: left, or right in right to left.
    Start,
    /// Toward the end edge: right, or left in right to left.
    End,
    /// Not swipeable.
    Off,
}

impl ToastSwipe {
    /// The unit vector toward dismissal, for the layout direction.
    fn axis(self, rtl: bool) -> Option<Point<f32>> {
        let start = if rtl { 1. } else { -1. };
        match self {
            ToastSwipe::Up => Some(point(0., -1.)),
            ToastSwipe::Down => Some(point(0., 1.)),
            ToastSwipe::Start => Some(point(start, 0.)),
            ToastSwipe::End => Some(point(-start, 0.)),
            ToastSwipe::Off => None,
        }
    }
}

/// A toast's message, look and behaviour: data the host keeps while it shows. Build with [`Toast::new`], show with
/// [`Toasts::show`].
pub struct Toast {
    id: Option<ToastId>,
    title: SharedString,
    description: Option<SharedString>,
    status: Status,
    icon: ToastIcon,
    action: Option<(SharedString, ActionHandler)>,
    close_button: bool,
    timeout: ToastTimeout,
    politeness: Option<Live>,
    accessibility_label: Option<SharedString>,
    content: Option<Slot>,
    style: StyleRefinement,
    parts: StyleSheet<ToastPart>,
    motion: Option<Customize<ToastMotion>>,
    on_close: Option<CloseHandler>,
}

impl Toast {
    /// A neutral toast with `title`, a close button and the theme's duration.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            title: title.into(),
            description: None,
            status: Status::Neutral,
            icon: ToastIcon::Status,
            action: None,
            close_button: true,
            timeout: ToastTimeout::Theme,
            politeness: None,
            accessibility_label: None,
            content: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            on_close: None,
        }
    }

    /// Its id: showing an id that shows updates that toast in place (dedupe). Also its accessibility id; its buttons
    /// are `{id}-action` and `{id}-close`.
    pub fn id(mut self, id: impl Into<ToastId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// A second, longer line of text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Info, success, warning or danger: the theme's colour row and glyph; danger announces assertively.
    pub fn status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    /// What shows before its text (default: the status's glyph).
    pub fn icon(mut self, icon: ToastIcon) -> Self {
        self.icon = icon;
        self
    }

    /// An action button; pressing it runs `handler` and closes the toast.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Whether it has a close button (default: yes).
    pub fn close_button(mut self, shown: bool) -> Self {
        self.close_button = shown;
        self
    }

    /// How long it stays (default: the theme's duration).
    pub fn timeout(mut self, timeout: ToastTimeout) -> Self {
        self.timeout = timeout;
        self
    }

    /// How screen readers announce it: polite (after what they are reading) or assertive (at once). Default: the
    /// status's, assertive only for danger.
    pub fn politeness(mut self, live: Live) -> Self {
        self.politeness = Some(live);
        self
    }

    /// What screen readers read (default: the title, then the description).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The app's own body in place of the title and description (they still name it for screen readers).
    pub fn content(
        mut self,
        content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.content = Some(Rc::new(content));
        self
    }

    /// Runs when it starts going, with why.
    pub fn on_close(
        mut self,
        handler: impl Fn(ToastCloseReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    fn live(&self) -> Live {
        self.politeness.unwrap_or(match self.status {
            Status::Danger => Live::Assertive,
            Status::Neutral | Status::Info | Status::Success | Status::Warning => Live::Polite,
        })
    }

    fn label(&self) -> SharedString {
        match (&self.accessibility_label, &self.description) {
            (Some(label), _) => label.clone(),
            (None, Some(description)) => format!("{}. {description}", self.title).into(),
            (None, None) => self.title.clone(),
        }
    }

    /// The countdown: the theme's unless set; none for a toast with an action while a screen reader runs.
    fn countdown(&self, theme: Duration, screen_reader: bool) -> Option<Duration> {
        match (self.timeout, self.action.is_some() && screen_reader) {
            (ToastTimeout::Never, _) | (ToastTimeout::Theme, true) => None,
            (ToastTimeout::Theme, false) => Some(theme),
            (ToastTimeout::After(duration), _) => Some(duration),
        }
    }
}

crate::state_style::stylable!(
    Toast,
    ToastPart,
    parts,
    "Refines `part` while the toast is `Hovered`, `Pressed` (held or swiped) or `FocusVisible` (surface).",
    ToastMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl Styled for Toast {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The window's toast settings: where, how many, which way they swipe, the hotkey, and styles and motion for every
/// toast. Change with [`Toasts::configure`].
pub struct ToastConfig {
    placement: Anchor,
    mode: ToastMode,
    max_visible: Option<usize>,
    swipe: Option<ToastSwipe>,
    hotkey: Option<Keystroke>,
    label: SharedString,
    close_label: SharedString,
    style: StyleRefinement,
    parts: StyleSheet<ToastPart>,
    motion: Option<Rc<dyn Fn(ToastMotion) -> ToastMotion>>,
}

impl Default for ToastConfig {
    fn default() -> Self {
        Self {
            placement: Anchor::BottomCenter,
            mode: ToastMode::Stack,
            max_visible: None,
            swipe: None,
            hotkey: Some(Keystroke {
                modifiers: Modifiers::none(),
                key: "f6".into(),
                key_char: None,
            }),
            label: text(Text::Notifications).into(),
            close_label: text(Text::Close).into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
        }
    }
}

impl ToastConfig {
    /// The corner or edge toasts show at (written left to right; mirrored in right to left). Default: bottom
    /// centre.
    pub fn placement(mut self, placement: Anchor) -> Self {
        self.placement = placement;
        self
    }

    /// One at a time (`Queue`), stacked (`Stack`, default) or spread out (`Expanded`).
    pub fn mode(mut self, mode: ToastMode) -> Self {
        self.mode = mode;
        self
    }

    /// How many show at once in a stack (default: the theme's `feedback.toast.max_visible`).
    pub fn max_visible(mut self, count: usize) -> Self {
        self.max_visible = Some(count.max(1));
        self
    }

    /// Which way toasts swipe away (default: toward the placement's edge, up at the top and down at the bottom).
    pub fn swipe(mut self, swipe: ToastSwipe) -> Self {
        self.swipe = Some(swipe);
        self
    }

    /// The key that moves focus to the newest toast (default F6); `None` for none.
    pub fn hotkey(mut self, hotkey: Option<Keystroke>) -> Self {
        self.hotkey = hotkey;
        self
    }

    /// The toast region's name for screen readers (default "Notifications").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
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

    /// The close buttons' name for screen readers (default "Close").
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }

    fn swipe_or_default(&self) -> ToastSwipe {
        self.swipe.unwrap_or(match self.placement {
            Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => ToastSwipe::Up,
            Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => ToastSwipe::Down,
            Anchor::LeftCenter => ToastSwipe::Start,
            Anchor::RightCenter => ToastSwipe::End,
        })
    }
}

crate::state_style::stylable!(
    ToastConfig,
    ToastPart,
    parts,
    "Styles `part` of every toast while it is in `state` (the states [`Toast::part_state`] lists), under a toast's own styles.",
    ToastMotion,
    motion,
    "Every toast's transitions, before a toast's own [`Toast::motion`].",
);

impl Styled for ToastConfig {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A pointer on a toast, from press to release.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Idle,
    /// A finger or mouse button down on it, not yet past the pan slop: a tap on a button inside still clicks.
    Pressed {
        by: Holder,
        start: Point<Pixels>,
        device: PointerDevice,
    },
    /// Following the pointer: its travel since `origin`, where it passed the slop (Flutter's
    /// `DragStartBehavior.start`: the slop is not part of the swipe).
    Swiping {
        by: Holder,
        origin: Point<Pixels>,
        device: PointerDevice,
    },
}

impl Drag {
    fn holder(self) -> Option<Holder> {
        match self {
            Drag::Idle => None,
            Drag::Pressed { by, .. } | Drag::Swiping { by, .. } => Some(by),
        }
    }
}

/// A toast the host keeps: its data, resolved motion and the motions that place it.
struct Entry {
    toast: Toast,
    motion: ToastMotion,
    focus: FocusHandle,
    /// 0 gone, 1 in.
    presence: Tracked<f32>,
    /// Top offset in the stack; placed without motion the first time it shows measured.
    top: Option<Tracked<Pixels>>,
    inset: Tracked<Pixels>,
    /// The pointer's travel while swiped, then the way back or out.
    swipe: Motion<Point<Pixels>>,
    drag: Drag,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

/// The window's toasts: mounted by [`Root`] above the content (and above dialogs); show one with
/// [`Toasts::show`].
pub struct Toasts {
    manager: ToastManager<Entry>,
    config: ToastConfig,
    next_id: u64,
    region: FocusHandle,
    /// Where focus was before the hotkey moved it to a toast; it goes back there when the toasts are gone.
    before: Option<FocusHandle>,
    height: Tracked<Pixels>,
    timer: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Toasts {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let region = cx.focus_handle();
        let (this, this_window) = (cx.weak_entity(), window.window_handle());
        // The hotkey and Escape, wherever focus is, before any key binding sees them.
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != this_window {
                return;
            }
            let handled = this.update(cx, |toasts, cx| toasts.key(&event.keystroke, window, cx));
            if handled.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let focus_in = cx.on_focus_in(&region, window, |toasts, window, cx| {
            toasts.pause(PauseReason::Focus, true, window, cx)
        });
        let focus_out = cx.on_focus_out(&region, window, |toasts, _, window, cx| {
            toasts.pause(PauseReason::Focus, false, window, cx)
        });
        let this = cx.weak_entity();
        let visibility = window.observe_window_visibility(move |visibility, window, cx| {
            _ = this.update(cx, |toasts, cx| {
                toasts.pause(PauseReason::Hidden, !visibility.is_visible(), window, cx)
            });
        });
        let theme = cx.theme();
        let config = ToastConfig::default();
        let mut manager = ToastManager::new(config.mode);
        if !window.is_visible() {
            manager.pause(PauseReason::Hidden, true, cx.background_executor().now());
        }
        Self {
            manager,
            config,
            next_id: 0,
            region,
            before: None,
            height: Tracked::at(px(0.), theme.motion.reduce_motion),
            timer: None,
            _subscriptions: vec![keys, focus_in, focus_out, visibility],
        }
    }

    fn layer(window: &Window, cx: &App) -> Result<gpui::Entity<Self>, Error> {
        Root::read(window, cx)?
            .plugin::<Self>()
            .ok_or(Error::NoRoot)
    }

    /// Shows `toast` in `window`, or updates the toast with its id in place. Returns its id.
    pub fn show(window: &mut Window, cx: &mut App, toast: Toast) -> Result<ToastId, Error> {
        let layer = Self::layer(window, cx)?;
        Ok(layer.update(cx, |toasts, cx| toasts.push(toast, window, cx)))
    }

    /// Starts the toast with `id` going, as if closed by the app.
    pub fn dismiss(window: &mut Window, cx: &mut App, id: &ToastId) -> Result<(), Error> {
        let layer = Self::layer(window, cx)?;
        layer.update(cx, |toasts, cx| {
            toasts.leave(id, ToastCloseReason::Dismissed, window, cx)
        });
        Ok(())
    }

    /// Starts every toast going, waiting ones too.
    pub fn dismiss_all(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let layer = Self::layer(window, cx)?;
        layer.update(cx, |toasts, cx| {
            let had_focus = toasts.region.contains_focused(window, cx);
            let ids = toasts.manager.dismiss_all(ToastCloseReason::Dismissed);
            for id in ids {
                toasts.closed(&id, ToastCloseReason::Dismissed, window, cx);
            }
            if had_focus {
                match toasts.before.take() {
                    Some(handle) => window.focus(&handle, cx),
                    None => window.blur(cx),
                }
            }
            toasts.schedule(window, cx);
            cx.notify();
        });
        Ok(())
    }

    /// Changes the window's toast settings.
    pub fn configure(
        window: &mut Window,
        cx: &mut App,
        build: impl FnOnce(ToastConfig) -> ToastConfig,
    ) -> Result<(), Error> {
        let layer = Self::layer(window, cx)?;
        layer.update(cx, |toasts, cx| {
            toasts.config = build(std::mem::take(&mut toasts.config));
            toasts
                .manager
                .set_mode(toasts.config.mode, cx.background_executor().now());
            toasts.schedule(window, cx);
            cx.notify();
        });
        Ok(())
    }

    /// Sonner's `toast.promise`: shows `loading` with a spinner until `work` ends, then updates the same toast to
    /// `success(&value)` or `failure(&error)`.
    pub fn promise<T: 'static, E: 'static>(
        window: &mut Window,
        cx: &mut App,
        loading: Toast,
        work: impl Future<Output = Result<T, E>> + 'static,
        success: impl FnOnce(&T) -> Toast + 'static,
        failure: impl FnOnce(&E) -> Toast + 'static,
    ) -> Result<ToastId, Error> {
        let layer = Self::layer(window, cx)?;
        let loading = loading
            .icon(ToastIcon::Spinner)
            .timeout(ToastTimeout::Never);
        let id = layer.update(cx, |toasts, cx| toasts.push(loading, window, cx));
        let done = id.clone();
        layer.update(cx, |_, cx| {
            cx.spawn_in(window, async move |toasts, cx| {
                let next = match work.await {
                    Ok(value) => success(&value),
                    Err(error) => failure(&error),
                };
                _ = toasts.update_in(cx, |toasts, window, cx| {
                    // Closed meanwhile: nothing to update.
                    let open = toasts
                        .manager
                        .get(&done)
                        .is_some_and(|(_, life)| !matches!(life, Life::Leaving(_)));
                    if open {
                        toasts.push(next.id(done), window, cx);
                    }
                });
            })
            .detach()
        });
        Ok(id)
    }

    /// The toasts, oldest first, with their phase (for tests and the app's own lists).
    pub fn toasts(&self) -> Vec<(ToastId, Life)> {
        self.manager
            .iter()
            .map(|(id, _, life)| (id.clone(), life))
            .collect()
    }

    fn push(&mut self, mut toast: Toast, window: &mut Window, cx: &mut Context<Self>) -> ToastId {
        let id = toast.id.clone().unwrap_or_else(|| {
            self.next_id += 1;
            format!("toast-{}", self.next_id).into()
        });
        toast.id = Some(id.clone());
        let theme = cx.theme();
        let reduce = theme.motion.reduce_motion;
        let countdown = toast.countdown(theme.feedback.toast.duration, window.is_a11y_active());
        let mut motion = ToastMotion::from_theme(&theme.feedback.motion);
        if let Some(all) = &self.config.motion {
            motion = all(motion);
        }
        if let Some(own) = toast.motion.take() {
            motion = own(motion);
        }
        let now = cx.background_executor().now();
        // An update keeps the shown toast's focus, place and motions.
        let kept = self
            .manager
            .iter_mut()
            .find(|(i, _, life)| **i == id && !matches!(life, Life::Leaving(_)));
        let entry = match kept {
            Some((_, entry, _)) => Entry {
                toast,
                motion,
                focus: entry.focus.clone(),
                presence: std::mem::replace(&mut entry.presence, Tracked::at(0., reduce)),
                top: entry.top.take(),
                inset: std::mem::replace(&mut entry.inset, Tracked::at(px(0.), reduce)),
                swipe: std::mem::replace(&mut entry.swipe, Motion::new(Point::default())),
                drag: entry.drag,
                bounds: entry.bounds.clone(),
            },
            None => Entry {
                toast,
                motion,
                focus: cx.focus_handle().tab_stop(true),
                presence: Tracked::at(0., reduce),
                top: None,
                inset: Tracked::at(px(0.), reduce),
                swipe: Motion::new(Point::default()).with_reduce_motion(reduce),
                drag: Drag::Idle,
                bounds: Rc::default(),
            },
        };
        self.manager.push(id.clone(), entry, countdown, now);
        self.schedule(window, cx);
        cx.notify();
        id
    }

    /// Starts toast `id` going for `reason`; focus in it moves to the next toast or back where it was.
    fn leave(
        &mut self,
        id: &ToastId,
        reason: ToastCloseReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_focus = self
            .manager
            .get(id)
            .is_some_and(|(entry, _)| entry.focus.contains_focused(window, cx));
        if !self
            .manager
            .dismiss(id, reason, cx.background_executor().now())
        {
            return;
        }
        self.closed(id, reason, window, cx);
        if had_focus {
            let next = self
                .manager
                .iter()
                .rev()
                .find(|(_, _, life)| matches!(life, Life::Shown { .. }))
                .map(|(_, entry, _)| entry.focus.clone());
            match next.or_else(|| self.before.take()) {
                Some(handle) => window.focus(&handle, cx),
                None => window.blur(cx),
            }
        }
        self.schedule(window, cx);
        cx.notify();
    }

    /// Tells the toast's `on_close`, once this update is done (it may show another toast).
    fn closed(&self, id: &ToastId, reason: ToastCloseReason, window: &mut Window, cx: &mut App) {
        if let Some(on_close) = self
            .manager
            .get(id)
            .and_then(|(entry, _)| entry.toast.on_close.clone())
        {
            window.defer(cx, move |window, cx| on_close(reason, window, cx));
        }
    }

    fn pause(
        &mut self,
        reason: PauseReason,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.manager.is_paused_by(reason) == on {
            return;
        }
        self.manager
            .pause(reason, on, cx.background_executor().now());
        self.schedule(window, cx);
        cx.notify();
    }

    /// Arms one timer for the next countdown to end (none while paused or nothing is timed).
    fn schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.timer = self.manager.next_deadline(now).map(|wait| {
            cx.spawn_in(window, async move |toasts, cx| {
                cx.background_executor().timer(wait).await;
                _ = toasts.update_in(cx, |toasts, window, cx| toasts.expire(window, cx));
            })
        });
    }

    fn expire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let expired = self.manager.advance(cx.background_executor().now());
        for id in &expired {
            self.closed(id, ToastCloseReason::Timeout, window, cx);
        }
        self.schedule(window, cx);
        cx.notify();
    }

    /// The hotkey moves focus to the newest toast; Escape closes the toast that has focus.
    fn key(&mut self, keystroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let newest = self
            .manager
            .iter()
            .rev()
            .find(|(_, _, life)| matches!(life, Life::Shown { .. }))
            .map(|(_, entry, _)| entry.focus.clone());
        let hotkey = self.config.hotkey.as_ref().is_some_and(|hotkey| {
            hotkey.key == keystroke.key && hotkey.modifiers == keystroke.modifiers
        });
        if hotkey && let Some(newest) = newest {
            if !self.region.contains_focused(window, cx) {
                self.before = window.focused(cx);
            }
            window.focus(&newest, cx);
            return true;
        }
        if keystroke.key != "escape" || keystroke.modifiers != Modifiers::none() {
            return false;
        }
        let focused = self
            .manager
            .iter()
            .find(|(_, entry, life)| {
                !matches!(life, Life::Leaving(_)) && entry.focus.contains_focused(window, cx)
            })
            .map(|(id, _, _)| id.clone());
        match focused {
            Some(id) => {
                self.leave(&id, ToastCloseReason::Escape, window, cx);
                true
            }
            None => false,
        }
    }

    /// Ends leaving toasts whose exit finished, then lets queued ones in.
    fn remove_finished(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let finished: Vec<ToastId> = self
            .manager
            .iter()
            .filter(|(_, entry, life)| {
                matches!(life, Life::Leaving(_))
                    && !entry.presence.motion.is_animating()
                    && entry.presence.motion.value() <= 0.
            })
            .map(|(id, _, _)| id.clone())
            .collect();
        if finished.is_empty() {
            return;
        }
        let now = cx.background_executor().now();
        for id in &finished {
            self.manager.remove(id, now);
        }
        if self.manager.is_empty() {
            self.before = None;
            // Nothing under the pointer or the finger any more.
            for reason in [PauseReason::Hover, PauseReason::Hold] {
                self.manager.pause(reason, false, now);
            }
            // The next toast starts a new stack, from no height.
            self.height.motion.set(px(0.));
            self.height.target = px(0.);
        }
        self.schedule(window, cx);
    }

    /// A finger or mouse button went down on toast `id` at `start`: every countdown holds until it lifts (Sonner's
    /// "interacting"), and a swipe may start.
    fn press(
        &mut self,
        id: &ToastId,
        start: Point<Pixels>,
        device: PointerDevice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((entry, _)) = self.entry_mut(id)
            && (entry.drag.holder()).is_none_or(|holder| !holder.blocks(window))
        {
            let by = Holder::current(window);
            entry.drag = Drag::Pressed { by, start, device };
        }
        self.pause(PauseReason::Hold, true, window, cx);
    }

    fn entry_mut(&mut self, id: &ToastId) -> Option<(&mut Entry, Life)> {
        self.manager
            .iter_mut()
            .find(|(i, _, _)| *i == id)
            .map(|(_, entry, life)| (entry, life))
    }

    /// The pointer moved to `at` during a press or swipe on toast `id`; past the pointer's pan slop it swipes.
    fn swipe_move(
        &mut self,
        id: &ToastId,
        at: Point<Pixels>,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.config.swipe_or_default() == ToastSwipe::Off {
            return;
        }
        let Some((entry, _)) = self.entry_mut(id) else {
            return;
        };
        if entry.drag.holder() != Some(Holder::current(window)) {
            return;
        }
        let origin = match entry.drag {
            Drag::Pressed { by, start, device }
                if (at - start).magnitude() > f64::from(gpui::slops(device, None).pan) =>
            {
                entry.drag = Drag::Swiping {
                    by,
                    origin: at,
                    device,
                };
                at
            }
            Drag::Swiping { origin, .. } => origin,
            Drag::Idle | Drag::Pressed { .. } => return,
        };
        entry.swipe.track(at - origin, now);
        cx.notify();
    }

    /// The pointer let go: a swipe dismisses or goes back by Flutter's `Dismissible` rule.
    fn release(&mut self, id: &ToastId, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let axis = self.config.swipe_or_default().axis(rtl);
        let dismiss = cx.theme().feedback.toast.swipe_dismiss;
        let mut dismissed = false;
        let current = Some(Holder::current(window));
        if let Some((entry, _)) = self
            .entry_mut(id)
            .filter(|(entry, _)| entry.drag.holder() == current)
        {
            let swiped = matches!(entry.drag, Drag::Swiping { .. });
            entry.drag = Drag::Idle;
            if let (true, Some(axis)) = (swiped, axis) {
                let travel = entry.swipe.value();
                entry.swipe.release(
                    Release::To(Point::default(), entry.motion.settle.clone()),
                    now,
                );
                let velocity = entry.swipe.velocity();
                let (along, across) = along_across(velocity, axis);
                let (extent, _) = along_across(travel, axis);
                let size = entry.bounds.get().size;
                let size = if axis.x != 0. {
                    size.width
                } else {
                    size.height
                };
                if dismiss.dismissed(extent.max(0.), f32::from(size), along, across) {
                    // Keep going out the way it was swiped, while it fades.
                    let out = point(px(axis.x), px(axis.y)) * f32::from(size);
                    entry.swipe.to(out, entry.motion.exit.clone());
                    dismissed = true;
                }
            }
        }
        if dismissed {
            self.leave(id, ToastCloseReason::Swipe, window, cx);
        }
        // Another finger may hold another toast.
        let held = (self.manager.iter()).any(|(_, entry, _)| entry.drag != Drag::Idle);
        self.pause(PauseReason::Hold, held, window, cx);
        cx.notify();
    }

    /// A raw touch on toast `id` (the surface claims its touches; a button inside still takes its taps).
    fn touch(
        &mut self,
        id: &ToastId,
        event: &TouchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = event
            .timestamp
            .unwrap_or_else(|| cx.background_executor().now());
        match event.phase {
            TouchPhase::Started => self.press(id, event.position, PointerDevice::Touch, window, cx),
            TouchPhase::Moved => self.swipe_move(id, event.position, now, window, cx),
            TouchPhase::Ended | TouchPhase::Cancelled => self.release(id, window, cx),
        }
    }
}

/// `v`'s component along `axis` (a unit vector) and the size of the rest.
fn along_across(v: Point<Pixels>, axis: Point<f32>) -> (f32, f32) {
    let (x, y) = (f32::from(v.x), f32::from(v.y));
    let along = x * axis.x + y * axis.y;
    let across = x * axis.y.abs() + y * axis.x.abs();
    (along, across)
}

impl RootPlugin for Toasts {
    fn has_open_layers(&self, _: &App) -> bool {
        !self.manager.is_empty()
    }
}

/// A glyph as strokes in a unit box, one polyline each. To add one, add a row and draw it with [`glyph`].
type Strokes = &'static [&'static [(f32, f32)]];

/// Status → glyph (none for neutral). The close button draws the danger cross.
fn status_strokes(status: Status) -> Strokes {
    match status {
        Status::Neutral => &[],
        Status::Info => &[&[(0.5, 0.22), (0.5, 0.26)], &[(0.5, 0.42), (0.5, 0.78)]],
        Status::Success => &[&[(0.22, 0.52), (0.42, 0.72), (0.8, 0.3)]],
        Status::Warning => &[&[(0.5, 0.2), (0.5, 0.58)], &[(0.5, 0.74), (0.5, 0.8)]],
        Status::Danger => &[&[(0.28, 0.28), (0.72, 0.72)], &[(0.72, 0.28), (0.28, 0.72)]],
    }
}

/// Paints `strokes` in `color` across the element's box.
fn glyph(strokes: Strokes, color: gpui::Hsla, width: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for line in strokes {
                crate::part_draw::stroke_polyline(window, bounds, line, false, width, color);
            }
        },
    )
    .size_full()
}

impl Render for Toasts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Sample last frame's exits first: a finished one goes, and may let a waiting toast in.
        for (_, entry, _) in self.manager.iter_mut() {
            entry.presence.motion.sample(window, cx);
        }
        self.remove_finished(window, cx);
        if self.manager.is_empty() {
            return div().into_any_element();
        }

        let theme = cx.theme().clone();
        let tokens = theme.feedback.toast;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let placement = logical_anchor(self.config.placement, LayoutDirection::global(cx));
        let anchored_bottom = matches!(
            placement,
            Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight
        );
        let mode = self.manager.mode();
        let expanded = mode == ToastMode::Expanded
            || self.manager.is_paused_by(PauseReason::Hover)
            || self.manager.is_paused_by(PauseReason::Focus);
        let limit = match mode {
            ToastMode::Queue => 1,
            ToastMode::Stack | ToastMode::Expanded => {
                self.config.max_visible.unwrap_or(tokens.max_visible)
            }
        };
        let swipe = self.config.swipe_or_default();
        let swipe_axis = swipe.axis(rtl);

        // Layout: the window's insets (safe area, keyboard) and the theme's margin; width capped by the window.
        let viewport = window.viewport_size();
        let margin = window_margin(window, theme.size.overlay_margin, None);
        let width = tokens
            .width
            .min(viewport.width - margin.left - margin.right)
            .max(px(0.));

        let visible: Vec<ToastId> = self
            .manager
            .visible(limit)
            .map(|(id, _, _)| id.clone())
            .collect();
        let heights: Vec<Pixels> = visible
            .iter()
            .filter_map(|id| self.manager.get(id))
            .map(|(entry, _)| entry.bounds.get().size.height)
            .collect();
        let (collapsed_height, expanded_height, offsets) =
            stack_geometry(&heights, tokens.gap, tokens.peek, anchored_bottom);
        let measured = heights.iter().all(|height| *height > px(0.));
        let stack_target = if expanded {
            expanded_height
        } else {
            collapsed_height
        };
        let reflow = ToastMotion::from_theme(&theme.feedback.motion).reflow;
        self.height.aim(
            stack_target,
            &reflow,
            measured && self.height.target > px(0.),
        );
        let stack_height = self.height.motion.sample(window, cx);

        let count = visible.len();
        let hovered = self.manager.is_paused_by(PauseReason::Hover);
        let close_label = self.config.close_label.clone();
        let this = cx.weak_entity();
        let mut items = Vec::new();
        for (index, id) in visible.iter().enumerate() {
            let Some((_, entry, life)) = self.manager.iter_mut().find(|(i, _, _)| *i == id) else {
                continue;
            };
            let rank = count - 1 - index;
            let (collapsed, spread) = offsets.get(index).copied().unwrap_or_default();
            let top_target = if expanded { spread } else { collapsed };
            let inset_target = if expanded {
                px(0.)
            } else {
                width * (tokens.scale_step * rank as f32 / 2.)
            };
            let motion = entry.motion.clone();
            let height = entry.bounds.get().size.height;
            match &mut entry.top {
                Some(top) => top.aim(top_target, &motion.reflow, height > px(0.)),
                None => {
                    entry.top = (height > px(0.))
                        .then(|| Tracked::at(top_target, theme.motion.reduce_motion))
                }
            }
            entry.inset.aim(inset_target, &motion.reflow, true);
            let leaving = matches!(life, Life::Leaving(_));
            let (presence_target, presence_motion) = match leaving {
                true => (0., &motion.exit),
                false => (1., &motion.enter),
            };
            entry.presence.aim(presence_target, presence_motion, true);
            let presence = entry.presence.motion.sample(window, cx);
            let top = entry
                .top
                .as_mut()
                .map(|top| top.motion.sample(window, cx))
                .unwrap_or(top_target);
            let inset = entry.inset.motion.sample(window, cx);
            let travel = entry.swipe.sample(window, cx);
            // Shown along the swipe only, never the other way (Flutter's `_handleDragUpdate`); a dismissed toast
            // keeps its course.
            let shift = match (swipe_axis, leaving) {
                (_, true) => travel,
                (Some(axis), false) => {
                    let (along, _) = along_across(travel, axis);
                    point(px(axis.x), px(axis.y)) * along.max(0.)
                }
                (None, false) => Point::default(),
            };
            // Slides in from its edge as it appears.
            let enter_from = if anchored_bottom { height } else { -height };
            let y = top + shift.y + enter_from * (1. - presence);
            let states: Vec<State> = [
                hovered.then_some(State::Hovered),
                matches!(entry.drag, Drag::Swiping { .. } | Drag::Pressed { .. })
                    .then_some(State::Pressed),
            ]
            .into_iter()
            .flatten()
            .collect();
            items.push(render_toast(
                id,
                entry,
                &self.config,
                ToastLayout {
                    y,
                    left: inset + shift.x,
                    right: inset - shift.x,
                    presence,
                    leaving,
                    states,
                },
                close_label.clone(),
                this.clone(),
                window,
                cx,
            ));
        }

        // A mouse swipe, followed across the window.
        let listeners = {
            let this = this.clone();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let moving = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if !phase.bubble() || event.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let now = cx.background_executor().now();
                        _ = moving.update(cx, |toasts, cx| {
                            if let Some(id) = toasts.mouse_drag() {
                                toasts.swipe_move(&id, event.position, now, window, cx);
                            }
                        });
                    });
                    let up = this.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                        if phase.bubble() {
                            _ = up.update(cx, |toasts, cx| {
                                if let Some(id) = toasts.mouse_drag() {
                                    toasts.release(&id, window, cx);
                                }
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        };

        let (horizontal, vertical) = placement_sides(placement);
        let region = div()
            .id("toasts")
            .track_focus(&self.region)
            .role(Role::Group)
            .aria_label(self.config.label.clone())
            .absolute()
            .w(width)
            .h(stack_height)
            .map(|this| match vertical {
                Edge::Start => this.top(margin.top),
                Edge::End => this.bottom(margin.bottom),
                Edge::Center => this.top(relative(0.5)).mt(-stack_height / 2.),
            })
            .map(|this| match horizontal {
                Edge::Start => this.left(margin.left),
                Edge::End => this.right(margin.right),
                Edge::Center => this.left(relative(0.5)).ml(-width / 2.),
            })
            .on_hover(cx.listener(|toasts, hovered: &bool, window, cx| {
                if !(*hovered && hover_by_touch(window)) {
                    toasts.pause(PauseReason::Hover, *hovered, window, cx);
                }
            }))
            // The stack's hitbox blocks the mouse from what it covers, as every overlay's does: a native view under it
            // (a web view, an iframe) would otherwise take the clicks (upstream 48293a7). On the region, not each
            // toast, so the region's own hover (which pauses the countdown) still sees the pointer.
            .occlude()
            .refine_style(
                &cx.theme()
                    .styles
                    .toast
                    .then(&StyleSheet::instance(ToastPart::Region, &self.config.style))
                    .then(&self.config.parts)
                    .resolve(ToastPart::Region, &[]),
            )
            .children(items)
            .child(listeners);

        let host = div()
            .absolute()
            .top_0()
            .left_0()
            .w(viewport.width)
            .h(viewport.height)
            .child(region);
        deferred(anchored().position(point(px(0.), px(0.))).child(host))
            .with_priority(TOAST_PRIORITY)
            .into_any_element()
    }
}

impl Toasts {
    /// The toast a mouse presses or swipes, if any.
    fn mouse_drag(&self) -> Option<ToastId> {
        self.manager
            .iter()
            .find_map(|(id, entry, _)| match entry.drag {
                Drag::Pressed {
                    device: PointerDevice::Mouse,
                    ..
                }
                | Drag::Swiping {
                    device: PointerDevice::Mouse,
                    ..
                } => Some(id.clone()),
                Drag::Idle | Drag::Pressed { .. } | Drag::Swiping { .. } => None,
            })
    }
}

/// Where a toast sits this frame and what it shows.
struct ToastLayout {
    y: Pixels,
    left: Pixels,
    right: Pixels,
    presence: f32,
    leaving: bool,
    states: Vec<State>,
}

/// Which side of an axis the region hugs.
#[derive(Clone, Copy)]
enum Edge {
    Start,
    Center,
    End,
}

/// Anchor (physical, after the layout direction) → (horizontal, vertical) sides. A new anchor gets a row.
fn placement_sides(anchor: Anchor) -> (Edge, Edge) {
    match anchor {
        Anchor::TopLeft => (Edge::Start, Edge::Start),
        Anchor::TopCenter => (Edge::Center, Edge::Start),
        Anchor::TopRight => (Edge::End, Edge::Start),
        Anchor::BottomLeft => (Edge::Start, Edge::End),
        Anchor::BottomCenter => (Edge::Center, Edge::End),
        Anchor::BottomRight => (Edge::End, Edge::End),
        Anchor::LeftCenter => (Edge::Start, Edge::Center),
        Anchor::RightCenter => (Edge::End, Edge::Center),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_toast(
    id: &ToastId,
    entry: &Entry,
    config: &ToastConfig,
    layout: ToastLayout,
    close_label: SharedString,
    host: gpui::WeakEntity<Toasts>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme().clone();
    let toast = &entry.toast;
    let tokens = theme.feedback.toast;
    let color = theme.feedback.status.of(toast.status);
    let (size, radius) = (theme.size, theme.radius);
    let body_role = theme.text.body;
    // A neutral toast is the theme's toast material; a status paints its colour.
    let surface = match toast.status {
        Status::Neutral => theme.material.toast,
        Status::Info | Status::Success | Status::Warning | Status::Danger => {
            Material::Solid(color.fill)
        }
    };
    // G19: a glass toast arrives as it slides in, unfaded; a solid one fades.
    let Arrival {
        material: surface,
        surface: presence,
        content: content_opacity,
    } = arrive_material(surface, layout.presence, window.material_tier());
    // The theme's sheet, the app's styles for every toast, then this toast's own.
    let parts = theme.styles.toast.then(&config.parts).then(&toast.parts);
    let resolve = |part: ToastPart| parts.resolve(part, &layout.states);
    let live = toast.live();
    let role = match live {
        Live::Assertive => Role::Alert,
        Live::Off | Live::Polite => Role::Status,
    };

    let icon: Option<AnyElement> = match &toast.icon {
        ToastIcon::Status if toast.status != Status::Neutral => Some(
            div()
                .size_full()
                .rounded(radius.full)
                .border(size.focus_ring_width)
                .border_color(color.foreground)
                .child(glyph(
                    status_strokes(toast.status),
                    color.foreground,
                    size.focus_ring_width,
                ))
                .into_any_element(),
        ),
        ToastIcon::Status | ToastIcon::None => None,
        ToastIcon::Spinner => Some(
            Spinner::new((ElementId::from(id.clone()), "spinner"))
                .size_full()
                .text_color(color.foreground)
                .into_any_element(),
        ),
        ToastIcon::Custom(slot) => Some(slot(window, cx)),
    };
    let icon = icon.map(|icon| {
        div()
            .flex_none()
            .size(tokens.icon)
            .child(icon)
            .refine_style(&resolve(ToastPart::Icon))
            .opacity(content_opacity)
    });

    let body = match &toast.content {
        Some(content) => content(window, cx),
        None => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(size.overlay_offset)
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(toast.title.clone())
                    .refine_style(&resolve(ToastPart::Title)),
            )
            .when_some(toast.description.clone(), |this, description| {
                this.child(
                    div()
                        .opacity(0.9)
                        .child(description)
                        .refine_style(&resolve(ToastPart::Description)),
                )
            })
            .opacity(content_opacity)
            .into_any_element(),
    };

    let action = toast.action.clone().map(|(label, handler)| {
        let (host, id) = (host.clone(), id.clone());
        Button::new(SharedString::from(format!("{id}-action")))
            .accessibility_id(format!("{id}-action"))
            .accessibility_label(label.clone())
            .variant(ButtonVariant::Secondary)
            .size(ControlSize::Small)
            .child(label)
            .on_click(move |_, window, cx| {
                handler(window, cx);
                _ = host.update(cx, |toasts, cx| {
                    toasts.leave(&id, ToastCloseReason::Action, window, cx)
                });
            })
            .parts(parts.forward(ToastPart::Action, ButtonPart::Surface))
            .opacity(content_opacity)
    });
    let close = toast.close_button.then(|| {
        let (host, id) = (host.clone(), id.clone());
        Button::new(SharedString::from(format!("{id}-close")))
            .accessibility_id(format!("{id}-close"))
            .accessibility_label(close_label)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Small)
            .child(div().size(body_role.size).child(glyph(
                status_strokes(Status::Danger),
                color.foreground,
                size.focus_ring_width,
            )))
            .on_click(move |_, window, cx| {
                _ = host.update(cx, |toasts, cx| {
                    toasts.leave(&id, ToastCloseReason::Close, window, cx)
                });
            })
            .parts(parts.forward(ToastPart::Close, ButtonPart::Surface))
            .opacity(content_opacity)
    });

    let bounds = entry.bounds.clone();
    let press = {
        let (host, id) = (host.clone(), id.clone());
        move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
            // A finger's synthesized press: the touch paths handle it.
            if press_by_touch(window) {
                return;
            }
            _ = host.update(cx, |toasts, cx| {
                toasts.press(&id, event.position, PointerDevice::Mouse, window, cx)
            });
        }
    };
    let on_touch = {
        let (host, id) = (host.clone(), id.clone());
        move |event: &TouchEvent, window: &mut Window, cx: &mut App| {
            _ = host.update(cx, |toasts, cx| toasts.touch(&id, event, window, cx));
        }
    };
    let surface = div()
        .id(ElementId::from(id.clone()))
        .debug_selector(|| format!("toast-{id}"))
        .accessibility_id(id.clone())
        .role(role)
        .aria_live(live)
        .aria_label(toast.label())
        .aria_hidden(layout.leaving)
        .track_focus(&entry.focus)
        .flex()
        .items_center()
        .gap(tokens.spacing)
        .p(size.overlay_padding)
        .rounded(radius.lg)
        .border(size.focus_ring_width)
        .border_color(color.fill)
        .material(surface)
        .text_color(color.foreground)
        .typeset(body_role, cx.text_scale_factor())
        .shadow(theme.shadow.lg.clone())
        .on_mouse_down(MouseButton::Left, press)
        // Claims the toast's touches (a button inside still takes its taps): a finger holds and swipes it.
        .on_touch(on_touch)
        .children(icon)
        .child(body)
        .children(action)
        .children(close)
        .refine_style(&toast.style)
        .map(|this| {
            apply_part(
                &parts,
                ToastPart::Surface,
                this,
                &layout.states,
                &ring_and_press(ring_style(&theme, false), None),
                None,
            )
        });
    // Placed in the stack by a box around the surface, which also measures it (border included): the stack places a
    // toast by last frame's size.
    div()
        .absolute()
        .top(layout.y)
        .left(layout.left)
        .right(layout.right)
        .opacity(presence)
        .child(surface)
        .child(measure(move |b, _, _| bounds.replace(b).size != b.size))
        .into_any_element()
}

pub mod elastic;
#[cfg(test)]
mod tests; // the generic toast: enters from the edge, swipes away with a rubber band
