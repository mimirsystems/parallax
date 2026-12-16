//! A small page stack ported from Flutter's `Navigator` core (navigator.dart, routes.dart, pop_scope.dart): push,
//! pop with a result, replace, pop guards, and back buttons and gestures wired to `maybe_pop`. Each [`Route`] owns an
//! animation and sees the next route's; page transitions read them from [`RouteContext`]. See docs/motion-navigator.md.
//!
//! ```ignore
//! let navigator = cx.new(|cx| Navigator::new([Route::new(|_, _, _| home().into_any_element()).name("/")], cx));
//! // From a page:
//! let picked: Popped<Color> = navigator.update(cx, |nav, cx| nav.push(picker_route(), window, cx));
//! ```

mod back;
mod element;
mod focus;
pub(crate) mod history;
mod route;
#[cfg(test)]
mod tests;

use std::{
    any::{Any, TypeId},
    collections::HashMap,
    future::Future,
    marker::PhantomData,
    pin::Pin,
    task::{Context as TaskContext, Poll},
};

use futures_channel::oneshot;
use gpui::{
    App, BackGestureEvent, BackGesturePhase, BackGestureSource, Context, EventEmitter, FocusHandle,
    KeyBinding, SharedString, TouchId, VelocityTracker, VelocityTrackerKind, Window, actions,
};

pub use back::{BACK_GESTURE_WIDTH, DROPPED_SWIPE_PAGE_ANIMATION_DURATION, MIN_FLING_VELOCITY};
pub use focus::{FocusScope, may_move_focus};
pub use route::{
    BackGestureProgress, BackGestureStyle, PageBuilder, PopGesture, PopInvoked, PopInvokedCallback,
    Route, RouteAnimation, RouteContext, SwipeEdge, TransitionBuilder,
};

use crate::{
    Error,
    hero::{self, HeroController},
    transitions::{PageTransitions, TextDirection},
};
use back::BackInput;
use history::{Delivery, History, Payload};

actions!(
    navigator,
    [
        /// Go back one page: the navigator's `maybe_pop`.
        Back
    ]
);

/// The platform's back keys, as data: GPUI's `back` (a keyboard's Back key: X11's `XF86Back`, Windows'
/// `VK_BROWSER_BACK`). Android's back key and the browser's back button arrive as back gestures instead. Escape is not
/// one (Flutter binds it to `DismissIntent`, not to a pop); an app that wants it binds it to [`Back`] itself. To add
/// one: a row here. The facade binds them with [`bind_back_keys`].
pub const BACK_KEYS: &[&str] = &["back"];

/// Binds [`BACK_KEYS`] to [`Back`] for every navigator.
pub fn bind_back_keys(cx: &mut App) {
    cx.bind_keys(
        BACK_KEYS
            .iter()
            .map(|key| KeyBinding::new(key, Back, Some("Navigator"))),
    );
}

/// A route in one navigator; stays unique for the navigator's life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RouteId(pub(crate) u64);

/// A route as observers and predicates see it: its id and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteRef {
    /// The route's id in its navigator.
    pub id: RouteId,
    /// The route's name (Flutter's `RouteSettings.name`), if it has one.
    pub name: Option<SharedString>,
}

/// Flutter's `NavigatorObserver` calls, emitted by the [`Navigator`] entity (`cx.subscribe`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NavigatorEvent {
    /// `didPush`: `route` was pushed.
    DidPush {
        /// The pushed route.
        route: RouteRef,
        /// The route below it (`previousRoute`).
        previous: Option<RouteRef>,
    },
    /// `didPop`: `route` was popped.
    DidPop {
        /// The popped route.
        route: RouteRef,
        /// The route below it, now uncovered (`previousRoute`).
        previous: Option<RouteRef>,
    },
    /// `didRemove`: `route` was removed without a pop.
    DidRemove {
        /// The removed route.
        route: RouteRef,
        /// The route below it (`previousRoute`).
        previous: Option<RouteRef>,
    },
    /// `didReplace`: `old` was replaced by `new`.
    DidReplace {
        /// The route that took its place (`newRoute`).
        new: RouteRef,
        /// The replaced route (`oldRoute`).
        old: Option<RouteRef>,
    },
    /// `didChangeTop`: a different route is now on top.
    DidChangeTop {
        /// The new top route (`topRoute`).
        top: RouteRef,
        /// The route that was on top before (`previousTopRoute`).
        previous: Option<RouteRef>,
    },
    /// `didStartUserGesture`: a back gesture started moving `route`.
    DidStartUserGesture {
        /// The route the gesture moves.
        route: RouteRef,
        /// The route below it (`previousRoute`).
        previous: Option<RouteRef>,
    },
    /// `didStopUserGesture`: the last running back gesture ended.
    DidStopUserGesture,
}

/// Flutter's `RoutePopDisposition`: what a back press does to the top route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopDisposition {
    /// Pop the route.
    Pop,
    /// Do not pop: the route's `can_pop` is false.
    DoNotPop,
    /// Nothing here to pop (the first route): the platform handles it (Android finishes the Activity).
    Bubble,
}

/// A pushed route's result (Flutter's `Future<T?>` from `push`): `Some` when it popped with a result of type `T`,
/// `None` when it popped without one or left the navigator otherwise.
pub struct Popped<T> {
    receiver: oneshot::Receiver<Option<Payload>>,
    // `fn() -> T` keeps `Popped` `Unpin` whatever `T` is: it never holds a `T`.
    result: PhantomData<fn() -> T>,
}

impl<T: 'static> Future for Popped<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, task: &mut TaskContext<'_>) -> Poll<Option<T>> {
        Pin::new(&mut self.get_mut().receiver)
            .poll(task)
            .map(|received| {
                received
                    .ok()
                    .flatten()
                    .and_then(|result| result.downcast::<T>().ok())
                    .map(|result| *result)
            })
    }
}

/// A result channel for a route pushed with result type `T`.
fn completer<T: 'static>() -> (history::Completer, Popped<T>, TypeId) {
    let (sender, receiver) = oneshot::channel();
    let popped = Popped {
        receiver,
        result: PhantomData,
    };
    (sender, popped, TypeId::of::<T>())
}

fn payload<R: 'static>(result: R) -> Option<Payload> {
    Some(Box::new(result) as Box<dyn Any>)
}

/// Which edge drag starts Cupertino's swipe back inside the navigator. iOS's own edge swipe arrives as a system back
/// gesture and needs none; which targets turn it on is a row of the behaviour table (`PageTransitions::edge_swipe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeSwipe {
    /// No in-navigator edge swipe.
    Off,
    /// A touch drag from the start edge strip ([`BACK_GESTURE_WIDTH`]): the left one, the right one right to left.
    Cupertino,
}

/// The page stack: a GPUI entity that renders its visible routes stacked and answers back presses and gestures.
pub struct Navigator {
    history: History,
    focus: FocusHandle,
    edge_swipe: EdgeSwipe,
    text_direction: TextDirection,
    /// Whether `text_direction` is the navigator's own ([`Navigator::set_text_direction`]); else the app's, read at each draw.
    text_direction_own: bool,
    frames: element::Frames,
    drag: element::EdgeDrag,
    /// The finger `drag` is of (none for a test's).
    drag_touch: Option<TouchId>,
    /// The edge drag's velocity samples, fresh at each drag's start.
    drag_velocity: VelocityTracker,
    /// Hero flights between this navigator's routes (Flutter's `HeroController` observer).
    heroes: HeroController,
    /// The heroes and routes the last frame built.
    built: hero::Registry,
    /// Each route's focus scope (`_ModalScopeState.focusScopeNode`), kept in step with the history by
    /// `after_frame`.
    scopes: HashMap<RouteId, FocusScope>,
}

impl EventEmitter<NavigatorEvent> for Navigator {}

impl Navigator {
    /// A navigator showing `initial` (bottom first), added without a transition (Flutter's initial routes).
    pub fn new(initial: impl IntoIterator<Item = Route>, cx: &mut Context<Self>) -> Self {
        let defaults = PageTransitions::current(cx);
        let mut history = History::new(defaults);
        history.add_initial(initial);
        // The initial route's observer events have no listener yet; Flutter reports them to observers given up front.
        let _ = history.take_events();
        Self {
            history,
            focus: cx.focus_handle(),
            edge_swipe: defaults.edge_swipe,
            text_direction: TextDirection::global(cx),
            text_direction_own: false,
            frames: element::Frames::default(),
            drag: element::EdgeDrag::default(),
            drag_touch: None,
            drag_velocity: VelocityTracker::with_kind(VelocityTrackerKind::LeastSquares),
            heroes: HeroController::new(),
            built: hero::Registry::default(),
            scopes: HashMap::new(),
        }
    }

    /// Replaces the hero controller, for its flight path (`HeroController::create_rect_tween`). Flights in the air
    /// stop where they are and their heroes show again.
    pub fn set_hero_controller(&mut self, controller: HeroController, cx: &mut Context<Self>) {
        self.heroes = controller;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn heroes(&self) -> &HeroController {
        &self.heroes
    }

    #[cfg(test)]
    pub(crate) fn scope(&self, route: RouteId) -> Option<&FocusHandle> {
        self.scopes.get(&route).map(FocusScope::handle)
    }

    /// The last hero transition error since the previous call ([`Error::DuplicateHeroTag`]).
    pub fn take_hero_error(&mut self) -> Option<Error> {
        self.heroes.take_error()
    }

    /// Turns Cupertino's edge drag on or off.
    pub fn set_edge_swipe(&mut self, edge_swipe: EdgeSwipe, cx: &mut Context<Self>) {
        self.edge_swipe = edge_swipe;
        cx.notify();
    }

    /// Replaces the navigator's page transition defaults (the platform's row, from [`PageTransitions::current`]): routes
    /// pushed from now on without their own transition or back gesture style take these, and the edge drag follows.
    pub fn set_page_transitions(&mut self, transitions: PageTransitions, cx: &mut Context<Self>) {
        self.history.defaults = transitions;
        self.set_edge_swipe(transitions.edge_swipe, cx);
    }

    /// The layout direction: right to left mirrors Cupertino's slides and moves its edge drag to the right edge.
    /// Without this the navigator follows the app's ([`TextDirection::global`], Flutter's `Directionality`); this
    /// gives it its own.
    pub fn set_text_direction(&mut self, text_direction: TextDirection, cx: &mut Context<Self>) {
        self.text_direction_own = true;
        self.text_direction = text_direction;
        cx.notify();
    }

    /// Pushes `route`; the result arrives when it pops (`push`).
    pub fn push<T: 'static>(
        &mut self,
        route: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popped<T> {
        let (sender, popped, result_type) = completer::<T>();
        self.history.push(route, result_type, sender);
        self.after(window, cx);
        popped
    }

    /// Pushes `route` in place of the top route, which completes with `result` (`pushReplacement`).
    pub fn push_replacement<T: 'static, R: 'static>(
        &mut self,
        route: Route,
        result: Option<R>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Popped<T>, Error> {
        let (sender, popped, result_type) = completer::<T>();
        let pushed =
            self.history
                .push_replacement(route, result_type, sender, result.and_then(payload));
        self.after(window, cx);
        pushed.map(|_| popped)
    }

    /// Pushes `route` and removes the routes above the first one `keep` accepts (`pushAndRemoveUntil`).
    pub fn push_and_remove_until<T: 'static>(
        &mut self,
        route: Route,
        keep: impl Fn(&RouteRef) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popped<T> {
        let (sender, popped, result_type) = completer::<T>();
        self.history
            .push_and_remove_until(route, result_type, sender, keep);
        self.after(window, cx);
        popped
    }

    /// Puts `route` in `old`'s place without a transition (`replace`).
    pub fn replace<T: 'static>(
        &mut self,
        old: RouteId,
        route: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Popped<T>, Error> {
        let (sender, popped, result_type) = completer::<T>();
        let replaced = self.history.replace(old, route, result_type, sender);
        self.after(window, cx);
        replaced.map(|_| popped)
    }

    /// Pops the top route without a result, ignoring pop guards (`pop`).
    pub fn pop(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<(), Error> {
        let popped = self.history.pop(None);
        self.after(window, cx);
        popped
    }

    /// Pops the top route with `result`, which must be the type it was pushed with.
    pub fn pop_with<R: 'static>(
        &mut self,
        result: R,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Error> {
        let popped = self.history.pop(payload(result));
        self.after(window, cx);
        popped
    }

    /// Pops the top route unless its [`PopDisposition`] says otherwise (`maybePop`); `false` when nothing here
    /// handled it (the platform should).
    pub fn maybe_pop(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let handled = self.history.maybe_pop(None);
        self.after(window, cx);
        handled.unwrap_or(false)
    }

    /// [`Self::maybe_pop`] with a result.
    pub fn maybe_pop_with<R: 'static>(
        &mut self,
        result: R,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<bool, Error> {
        let handled = self.history.maybe_pop(payload(result));
        self.after(window, cx);
        handled
    }

    /// Pops until `keep` accepts the top route (`popUntil`).
    pub fn pop_until(
        &mut self,
        keep: impl Fn(&RouteRef) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.history.pop_until(keep);
        self.after(window, cx);
    }

    /// Removes `route` without a transition; it completes with no result (`removeRoute`).
    pub fn remove_route(
        &mut self,
        route: RouteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Error> {
        let removed = self.history.remove_route(route, None);
        self.after(window, cx);
        removed
    }

    /// Removes the route below `anchor` (`removeRouteBelow`).
    pub fn remove_route_below(
        &mut self,
        anchor: RouteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Error> {
        let removed = self.history.remove_route_below(anchor, None);
        self.after(window, cx);
        removed
    }

    /// Changes `route`'s pop guard (`PopScope.canPop`).
    pub fn set_can_pop(
        &mut self,
        route: RouteId,
        can_pop: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), Error> {
        let set = self.history.set_can_pop(route, can_pop);
        cx.notify();
        set
    }

    /// `canPop`: more than one route.
    pub fn can_pop(&self) -> bool {
        self.history.can_pop()
    }

    /// Whether the navigator takes back presses: it can pop, or the top route vetoes pops. When it does not, back goes
    /// to the platform (Android finishes the Activity).
    pub fn handles_back(&self) -> bool {
        self.history.handles_back()
    }

    /// The top route's [`PopDisposition`].
    pub fn pop_disposition(&self) -> Option<PopDisposition> {
        self.history
            .last_present()
            .map(|top| self.history.pop_disposition(top))
    }

    /// The routes on the stack, bottom first (Flutter's present routes).
    pub fn routes(&self) -> Vec<RouteRef> {
        self.history
            .entries
            .iter()
            .filter(|entry| entry.state.is_present())
            .map(|entry| RouteRef {
                id: entry.id,
                name: entry.route.name.clone(),
            })
            .collect()
    }

    /// `Navigator.userGestureInProgress`.
    pub fn user_gesture_in_progress(&self) -> bool {
        self.history.user_gesture_in_progress()
    }

    /// Follows a platform back gesture or back press: iOS's edge swipe and Android's back key (and predictive back)
    /// arrive as GPUI `BackGestureEvent`s. The navigator's element calls it; an app that takes back events itself can
    /// too.
    pub fn handle_back_gesture(
        &mut self,
        event: &BackGestureEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = match event.phase {
            BackGesturePhase::Started => BackInput::Start {
                progress: event.progress,
                // The start's side of the window, as Android's `BackEvent.getSwipeEdge` reports it (an iOS swipe
                // starts at the left edge).
                swipe_edge: match event.start_position.x < window.viewport_size().width / 2. {
                    true => SwipeEdge::Left,
                    false => SwipeEdge::Right,
                },
                button: event.source == BackGestureSource::Key,
            },
            BackGesturePhase::Progressed => BackInput::Update {
                progress: event.progress,
            },
            BackGesturePhase::Committed => BackInput::Commit,
            BackGesturePhase::Cancelled => BackInput::Cancel,
        };
        self.history.back(input);
        self.after(window, cx);
    }

    /// Runs an operation's results: observer events now, pop callbacks and results after the current update (so a
    /// callback may use the navigator).
    fn after(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.after_frame(window, cx);
    }
}

/// Delivers one pop callback or result.
fn deliver(delivery: Delivery, window: &mut Window, cx: &mut App) {
    let (callback, did_pop, result, completer) = match delivery {
        Delivery::Popped {
            callback,
            result,
            completer,
        } => (callback, true, result, completer),
        Delivery::PopVetoed { callback, result } => (callback, false, result, None),
        Delivery::Completed { result, completer } => (None, false, result, completer),
    };
    if let Some(callback) = callback {
        callback(
            &PopInvoked {
                did_pop,
                result: result.as_deref(),
            },
            window,
            cx,
        );
    }
    if let Some(completer) = completer {
        // The pusher may have dropped its `Popped`; then nobody waits for the result.
        let _ = completer.send(result);
    }
}
