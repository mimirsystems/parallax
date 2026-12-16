// Input blocking ported from flutter/flutter packages/flutter/lib/src/widgets/routes.dart @ 3.50.1
// (ae9b586f34a8443573f82ef57c3bf914a908cbf7): `_ModalScopeState._shouldIgnoreFocusRequest` (a route ignores
// pointers while it pops or a user gesture runs) and `ModalRoute._buildModalBarrier` / `buildModalBarrier` (the
// barrier under a route blocks the routes below while it heads forward or rests on top, coloured by `barrierColor`
// through `barrierCurve`); `_ModalScope`'s `Offstage` and modal_barrier.dart's `BlockSemantics` (only the top route
// is in the semantics tree) and `_ModalScopeState`'s focus scope (`setFirstFocus` when a route becomes current).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The navigator's rendering and input glue: routes stacked as Flutter's `Overlay` paints them with their barriers,
//! the frame ticker for their controllers, and the listeners that turn back buttons, back gestures and Cupertino's
//! edge drag into navigator calls.

use std::{cell::RefCell, rc::Rc};

use crate::hero::{self, HeroScope};
use gpui::{
    AnyElement, BackGestureEvent, BackGesturePhase, BackGestureSource, Bounds, Context,
    DispatchPhase, ElementId, Hitbox, HitboxBehavior, Hsla, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, NavigationDirection, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase,
    VelocityTracker, VelocityTrackerKind, WeakEntity, Window, accesskit::Role, canvas, div,
    prelude::FluentBuilder, px,
};

use super::{
    Back, EdgeSwipe, FocusScope, Navigator, NavigatorEvent, RouteContext, RouteId,
    back::{BACK_GESTURE_WIDTH, BackInput},
    history::History,
    may_move_focus,
    route::RouteTransition,
};
use crate::{
    curves::{Curve, Curves},
    transitions::TextDirection,
};

/// Whether a route's page is painted or only kept (Flutter's `Overlay` onstage and offstage children).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Onstage,
    /// Laid out, not painted: a route built for one frame to measure its heroes (Flutter's `Offstage` around the
    /// route, `toRoute.offstage`).
    Measured,
    /// Below an opaque route but `maintain_state`: built, so its element state survives, but not laid out,
    /// prepainted or painted (`_Theatre` lays out and paints only its onstage children), so nothing on it believes
    /// it shows.
    Offstage,
}

/// The routes the overlay builds, bottom first: every installed route from the top down is onstage until an opaque
/// route that finished its push; below it, routes that maintain state are offstage and the rest are not built. A back
/// gesture on the top route shows the route below from its start, before the gesture moves the page.
pub(crate) fn visible_routes(history: &History) -> Vec<(usize, Stage)> {
    let mut onstage = true;
    let mut visible = Vec::new();
    for (index, entry) in history.entries.iter().enumerate().rev() {
        let Some(controller) = &entry.controller else {
            continue;
        };
        match onstage {
            true => {
                let gesture_on_it = visible.is_empty() && history.user_gesture_in_progress();
                visible.push((index, Stage::Onstage));
                // `TransitionRoute._handleStatusChanged`: the overlay entry is opaque only once the push completed.
                onstage =
                    !(entry.route.opaque && controller.status().is_completed() && !gesture_on_it);
            }
            false if entry.route.maintain_state => visible.push((index, Stage::Offstage)),
            false => {}
        }
    }
    visible.reverse();
    visible
}

/// How pointer input reaches one route's page, Flutter's rules as data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PageInput {
    /// The modal barrier under the page blocks the routes below it, painted in this colour.
    pub(crate) barrier: Option<Hsla>,
    /// The page takes no input (`IgnorePointer`): while it moves in either direction or a user gesture runs. GPUI
    /// cannot pass input through a subtree, so the routes below are blocked with it; they are under this page's
    /// barrier anyway, unless it pops.
    pub(crate) ignore: bool,
}

/// [`PageInput`] for a route with `context`, its transition's barrier colour, and whether an onstage route lies below
/// it.
pub(crate) fn page_input(
    context: &RouteContext,
    barrier_color: Option<Hsla>,
    covers_a_route: bool,
) -> PageInput {
    let animation = context.animation;
    PageInput {
        // `IgnorePointer(ignoring: !animation.isForwardOrCompleted)` around the barrier.
        barrier: (covers_a_route && animation.status.is_forward_or_completed()).then(|| {
            let color = barrier_color.unwrap_or_default();
            // `ColorTween(begin: barrierColor.withAlpha(0), end: barrierColor)` through `barrierCurve`.
            color.opacity(Curves::EASE.transform(animation.value))
        }),
        // `_shouldIgnoreFocusRequest`, and while the route pushes: its transition moves it by a paint transform, which
        // leaves its hitboxes at their final place (Flutter hit-tests the moving page; GPUI cannot).
        ignore: animation.status.is_animating() || context.user_gesture_in_progress,
    }
}

/// The navigator's hitbox, inserted above the pages (and their barriers) so back input reaches the navigator whatever
/// blocks them; its bounds are where the navigator was laid out.
pub(crate) type Frames = Rc<RefCell<Option<Hitbox>>>;

/// Cupertino's edge drag (`_CupertinoBackGestureDetectorState`), fed by GPUI's touch drags through
/// [`EdgeDrag::next`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum EdgeDrag {
    #[default]
    Idle,
    /// A touch went down in the edge strip; the navigator competes for its horizontal drag.
    Competing,
    /// The drag won; the touch's last x.
    Dragging { last_x: Pixels },
}

/// One touch-drag step as the edge drag sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DragStep {
    /// A touch went down; `in_strip` when it is on the navigator (hit-tested) within [`BACK_GESTURE_WIDTH`] of its
    /// start edge.
    Down {
        in_strip: bool,
    },
    /// The touch passed its slop; `horizontal` when it did so as the horizontal drag the navigator competes for.
    PastSlop {
        horizontal: bool,
        x: Pixels,
    },
    Moved {
        x: Pixels,
    },
    Ended,
    Cancelled,
}

/// What an edge drag step does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DragAction {
    None,
    /// Compete for the touch's horizontal drag.
    Compete,
    /// The drag won: start following it (`BackInput::DragStart`).
    Start,
    /// It moved by `delta_x` (`BackInput::DragUpdate`).
    Update {
        delta_x: Pixels,
    },
    /// It ended: release at its velocity (`BackInput::DragEnd`).
    End,
    /// It was cancelled: release at rest.
    Cancel,
    /// A drag whose end never came (its listener stopped, say) meets a new touch in the strip: cancel it, then compete.
    Restart,
}

impl EdgeDrag {
    /// The only place the edge drag changes: state × step → next and its action. To add a step: its rows here and in
    /// `tests::edge_drag_transitions`.
    pub(crate) fn next(self, step: DragStep) -> (EdgeDrag, DragAction) {
        use DragAction as A;
        use DragStep as S;
        use EdgeDrag as D;
        match (self, step) {
            (D::Idle | D::Competing, S::Down { in_strip: true }) => (D::Competing, A::Compete),
            (D::Idle | D::Competing, S::Down { in_strip: false }) => (D::Idle, A::None),
            (D::Dragging { .. }, S::Down { in_strip: true }) => (D::Competing, A::Restart),
            (D::Dragging { .. }, S::Down { in_strip: false }) => (D::Idle, A::Cancel),
            (
                D::Competing,
                S::PastSlop {
                    horizontal: true,
                    x,
                },
            ) => (D::Dragging { last_x: x }, A::Start),
            // Won as a pan: not Cupertino's horizontal drag.
            (
                D::Competing,
                S::PastSlop {
                    horizontal: false, ..
                },
            ) => (D::Idle, A::None),
            (D::Dragging { last_x }, S::Moved { x }) => (
                D::Dragging { last_x: x },
                A::Update {
                    delta_x: x - last_x,
                },
            ),
            (D::Dragging { .. }, S::Ended) => (D::Idle, A::End),
            // This can be called even if start is not called, paired with the "down" event that we don't consider.
            (D::Dragging { .. }, S::Cancelled) => (D::Idle, A::Cancel),
            // A drag the navigator did not win, or one outside the strip.
            (D::Idle | D::Competing, S::Ended | S::Cancelled) => (D::Idle, A::None),
            // Steps of a drag that is not followed.
            (D::Idle, S::PastSlop { .. } | S::Moved { .. }) => (D::Idle, A::None),
            (D::Competing, S::Moved { .. }) => (D::Competing, A::None),
            (state @ D::Dragging { .. }, S::PastSlop { .. }) => (state, A::None),
        }
    }
}

impl Navigator {
    /// Advances the route controllers to this frame and asks for the next frame while any runs.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history
            .set_reduce_motion(crate::AppReduceMotion::resolve(cx));
        if self.history.is_animating() {
            self.history.tick(cx.background_executor().now());
        }
        // A pending hero transition is resolved on the next frame, from what this one measures.
        if self.history.is_animating() || self.heroes.is_pending() {
            window.request_animation_frame();
        }
        self.history.observe_directions();
        self.after_frame(window, cx);
        self.fly_heroes(window, cx);
    }

    /// Starts, diverts and moves hero flights from what the last frame built and measured.
    fn fly_heroes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let navigator = cx.entity_id();
        let built = self.built.take();
        let locate = |route: RouteId, tag: &ElementId| {
            let hero = window.previous_bounds(&hero::hero_bounds_id(navigator, route, tag))?;
            let page = window.previous_bounds(&hero::page_bounds_id(navigator, route))?;
            Some(Bounds::new(hero.origin - page.origin, hero.size))
        };
        self.heroes.frame(&self.history, &built, &locate);
    }

    /// One touch-drag step for Cupertino's edge drag, from the start edge (the right one, right to left), through
    /// [`EdgeDrag::next`]. `true` when the step was this navigator's (so not a navigator's around it).
    fn edge_drag(
        &mut self,
        event: &TouchDragEvent,
        hitbox: &Hitbox,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // Every finger's drags are heard here. The swipe is the finger's that started it, until it lifts.
        let touch = window.current_touch_id();
        let starts = (event.phase, event.start) == (TouchPhase::Started, TouchDragStart::Down);
        let held = self.drag != EdgeDrag::Idle
            && self
                .drag_touch
                .is_some_and(|touch| window.is_touch_down(touch));
        if touch != self.drag_touch && (!starts || held) {
            return false;
        }
        self.drag_touch = touch;
        let bounds = hitbox.bounds;
        let direction = self.text_direction;
        let step = match (event.phase, event.start) {
            (TouchPhase::Started, TouchDragStart::Down) => {
                let from_start_edge = match direction {
                    TextDirection::Ltr => event.start_position.x - bounds.left(),
                    TextDirection::Rtl => bounds.right() - event.start_position.x,
                };
                DragStep::Down {
                    in_strip: (px(0.)..px(BACK_GESTURE_WIDTH)).contains(&from_start_edge)
                        && hitbox.is_hovered_at(event.start_position, window),
                }
            }
            (TouchPhase::Started, TouchDragStart::PastSlop(kind)) => DragStep::PastSlop {
                horizontal: kind == TouchDragKind::Horizontal,
                x: event.position.x,
            },
            (TouchPhase::Moved, _) => DragStep::Moved {
                x: event.position.x,
            },
            (TouchPhase::Ended, _) => DragStep::Ended,
            (TouchPhase::Cancelled, _) => DragStep::Cancelled,
        };
        let (drag, action) = self.drag.next(step);
        self.drag = drag;
        let width = f32::from(bounds.size.width).max(1.);
        let now = cx.background_executor().now();
        let input = match action {
            DragAction::None => return false,
            DragAction::Compete => {
                window.compete_for_touch_drag(TouchDragKind::Horizontal);
                return false;
            }
            DragAction::Start => {
                self.drag_velocity = VelocityTracker::with_kind(VelocityTrackerKind::LeastSquares);
                self.drag_velocity.add_position(now, event.position);
                BackInput::DragStart
            }
            DragAction::Update { delta_x } => {
                self.drag_velocity.add_position(now, event.position);
                BackInput::DragUpdate {
                    delta: direction.mirror(f32::from(delta_x)) / width,
                }
            }
            DragAction::End => BackInput::DragEnd {
                velocity: direction.mirror(self.drag_velocity.get_velocity(now).x) / width,
            },
            DragAction::Cancel => BackInput::DragEnd { velocity: 0. },
            DragAction::Restart => {
                window.compete_for_touch_drag(TouchDragKind::Horizontal);
                BackInput::DragEnd { velocity: 0. }
            }
        };
        self.history.back(input);
        self.after(window, cx);
        true
    }

    /// One step of a back gesture or back press under the navigator: taken when [`History::takes_back`] says so,
    /// then not offered to the elements around the navigator (nor, unclaimed at its start, to the platform).
    fn back_event(
        &mut self,
        event: &BackGestureEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let takes = self
            .history
            .takes_back(event.phase == BackGesturePhase::Started, event.source);
        if takes {
            self.handle_back_gesture(event, window, cx);
        }
        takes
    }

    /// Runs what a frame's tick produced, without asking for another render.
    pub(crate) fn after_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reduce_motion = crate::AppReduceMotion::resolve(cx);
        self.scopes
            .retain(|route, _| self.history.entries.iter().any(|entry| entry.id == *route));
        for entry in &self.history.entries {
            self.scopes
                .entry(entry.id)
                .or_insert_with(|| FocusScope::new(cx));
        }
        for event in self.history.take_events() {
            let built = &self.built;
            self.heroes
                .observe(&event, &self.history, reduce_motion, |route| {
                    built.has_heroes(route)
                });
            if let NavigatorEvent::DidChangeTop { top, previous } = &event {
                self.move_focus(top.id, previous.as_ref().map(|route| route.id), window, cx);
            }
            cx.emit(event);
        }
        let effects = self.history.take_effects();
        if !effects.is_empty() {
            window.defer(cx, move |window, cx| {
                for delivery in effects {
                    super::deliver(delivery, window, cx);
                }
            });
        }
    }

    /// A new top route takes focus (`ModalRoute.didPush` and `_routeSetState` → `setFirstFocus`): the old top's scope
    /// remembers its focused element, the new one focuses its own (restored on pop) or itself, when
    /// [`may_move_focus`] says so (a navigator in a hidden tab never takes focus from what shows).
    fn move_focus(
        &mut self,
        top: RouteId,
        previous: Option<RouteId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !may_move_focus(&self.focus, window, cx) {
            return;
        }
        if let Some(previous) = previous.and_then(|route| self.scopes.get_mut(&route)) {
            previous.leave(window, cx);
        }
        if let Some(top) = self.scopes.get(&top) {
            top.enter(window, cx);
        }
    }

    /// Builds the visible routes, each with its [`RouteContext`] and how input reaches it.
    fn build_pages(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(RouteId, AnyElement, Stage, PageInput)> {
        let navigator = cx.entity().downgrade();
        let navigator_id = cx.entity_id();
        let history = &self.history;
        let mut pages = Vec::new();
        let mut covers_a_route = false;
        for (index, stage) in visible_routes(history) {
            let entry = &history.entries[index];
            // A route whose heroes are measured for a flight is built offstage for that frame (`toRoute.offstage`).
            let stage = match self.heroes.is_measuring(entry.id) {
                true => Stage::Measured,
                false => stage,
            };
            // Heroes are located in routes that are laid out: a flight to an offstage route waits until it shows (Flutter
            // starts it after the next frame).
            match stage {
                Stage::Onstage | Stage::Measured => self.built.add_route(entry.id),
                Stage::Offstage => {}
            }
            let heroes = HeroScope {
                navigator: navigator_id,
                route: entry.id,
                registry: self.built.clone(),
                hidden: Rc::new(self.heroes.hidden_in(entry.id)),
            };
            let context =
                history.route_context(index, self.text_direction, navigator.clone(), heroes);
            // Heroes are located in their page, before its transition moves it.
            let page = div()
                .size_full()
                .relative()
                .child((entry.route.page)(&context, window, cx))
                .child(hero::bounds_recorder(hero::page_bounds_id(
                    navigator_id,
                    entry.id,
                )))
                .into_any_element();
            let (page, barrier_color) = match &entry.transition {
                RouteTransition::Builtin(transition) => {
                    (transition.build(&context, page), transition.barrier_color())
                }
                RouteTransition::Custom(transitions) => {
                    (transitions(&context, page, window, cx), None)
                }
            };
            let input = page_input(&context, barrier_color, covers_a_route);
            covers_a_route |= stage == Stage::Onstage;
            pages.push((entry.id, page, stage, input));
        }
        pages
    }
}

impl Render for Navigator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.text_direction_own {
            self.text_direction = TextDirection::global(cx);
        }
        self.tick(window, cx);
        let pages = self.build_pages(window, cx);
        let built = pages.len();
        let handles_back = self.history.handles_back();
        // Listen while a swipe could start, and through a drag in progress (its route is no longer at rest).
        let edge_drag = self.edge_swipe == EdgeSwipe::Cupertino
            && (self.history.gesture_target().is_some() || self.drag != EdgeDrag::Idle);
        let hitbox = self.frames.clone();
        let listened = self.frames.clone();
        let navigator_id = cx.entity_id();
        let navigator = cx.entity().downgrade();
        div()
            .key_context("Navigator")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .on_action(cx.listener(|this, _: &Back, window, cx| {
                // Unhandled (the first route), the action goes on to the elements around the navigator.
                if !this.maybe_pop(window, cx) {
                    cx.propagate();
                }
            }))
            // Back buttons and gestures, registered before the pages so a navigator inside a page hears them first,
            // and hit-tested against the navigator's own hitbox, which the pages' barriers don't cover. Painted only
            // while the navigator shows (an offstage page's navigator is not painted).
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        // Flutter's `Navigator._handleHistoryChanged` → `SystemNavigator.setFrameworkHandlesBack`,
                        // ORed over the frame's navigators (patch 0100): Android routes back to the app only while
                        // it handles back, the web traps the browser's back button (docs/android-predictive-back.md,
                        // docs/web-history.md).
                        window.set_framework_handles_back(handles_back);
                        let Some(hitbox) = listened.borrow().clone() else {
                            return;
                        };
                        register_back_listeners(hitbox, navigator.clone(), edge_drag, window);
                    },
                )
                .absolute()
                .size_0(),
            )
            .children(
                pages
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (route, page, stage, input))| {
                        // `ModalBarrier`'s `BlockSemantics`: a route's barrier drops the semantics of every
                        // route below it while the route is in the overlay, popping included; `Offstage` drops
                        // its own.
                        let accessible = ix + 1 == built && stage == Stage::Onstage;
                        div()
                            .id(("navigator-route", route.0))
                            .absolute()
                            .inset_0()
                            .size_full()
                            .when_some(self.scopes.get(&route), |this, scope| {
                                this.track_focus(scope.handle())
                            })
                            .map(|this| match stage {
                                Stage::Onstage => this,
                                Stage::Measured => this.invisible(),
                                // `display: none`: its children are built (their element state kept) but GPUI
                                // neither lays them out nor prepaints nor paints them.
                                Stage::Offstage => this.hidden(),
                            })
                            // AccessKit's `hidden` drops the subtree in every adapter (`accesskit_consumer`'s
                            // filter, the web's semantics DOM); a node needs a role to be written.
                            .when(!accessible, |this| this.role(Role::Group).aria_hidden(true))
                            .when_some(input.barrier, |this, color| {
                                this.child(div().absolute().inset_0().bg(color).occlude())
                            })
                            .child(page)
                            .when(input.ignore, |this| {
                                this.child(div().absolute().inset_0().occlude())
                            })
                            .children(
                                self.scopes
                                    .get(&route)
                                    .and_then(FocusScope::first_focusable),
                            )
                    }),
            )
            .children(hero::flight_layer(
                self.heroes.flights(),
                navigator_id,
                window,
                cx,
            ))
            .child(
                canvas(
                    move |navigator_bounds, window, _| {
                        window.record_bounds(
                            hero::navigator_bounds_id(navigator_id),
                            navigator_bounds,
                        );
                        *hitbox.borrow_mut() =
                            Some(window.insert_hitbox(navigator_bounds, HitboxBehavior::Normal));
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
    }
}

/// The navigator's input listeners on its last frame's `hitbox`: the mouse's back button, back gestures and presses,
/// and (when `edge_drag`) Cupertino's edge drag. Each stops propagation when the navigator took the input, so a
/// navigator around this one never sees it.
fn register_back_listeners(
    hitbox: Hitbox,
    navigator: WeakEntity<Navigator>,
    edge_drag: bool,
    window: &mut Window,
) {
    let (mouse_hitbox, mouse_navigator) = (hitbox.clone(), navigator.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let back = MouseButton::Navigate(NavigationDirection::Back);
        if phase != DispatchPhase::Bubble
            || event.button != back
            || !mouse_hitbox.is_hovered(window)
        {
            return;
        }
        let popped = mouse_navigator.update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
        if popped.unwrap_or(false) {
            cx.stop_propagation();
        }
    });
    let (back_hitbox, back_navigator) = (hitbox.clone(), navigator.clone());
    window.on_mouse_event(move |event: &BackGestureEvent, phase, window, cx| {
        // Only a start is hit-tested: later steps go to the navigator that took the start (`takes_back`), even when a
        // hero shuttle now covers where the gesture began. A key press has no position: it is tested at the
        // navigator's centre, so a navigator under another's barrier (in a covered page) lets it pass, and one beside
        // a sidebar still takes it.
        let at = match event.source {
            BackGestureSource::EdgeSwipe => event.start_position,
            BackGestureSource::Key => back_hitbox.bounds.center(),
        };
        if phase != DispatchPhase::Bubble
            || (event.phase == BackGesturePhase::Started && !back_hitbox.is_hovered_at(at, window))
        {
            return;
        }
        let taken =
            back_navigator.update(cx, |navigator, cx| navigator.back_event(event, window, cx));
        // Taken, the gesture is the navigator's; at its start, that tells the platform so.
        if taken.unwrap_or(false) {
            window.prevent_default();
            cx.stop_propagation();
        }
    });
    if edge_drag {
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            // The navigator is gone once its window closes; nothing to drag then.
            let taken = navigator.update(cx, |navigator, cx| {
                navigator.edge_drag(event, &hitbox, window, cx)
            });
            if taken.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
    }
}
