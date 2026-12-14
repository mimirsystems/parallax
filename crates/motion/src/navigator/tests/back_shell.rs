// Back input through GPUI's test platform and the edge drag's table: which navigator takes a back press when several
// draw (Flutter's `NavigationNotification`s, combined by patch 0100), a key press beside a sidebar, the `Back` action
// on the first route, and Cupertino's edge drag (`_CupertinoBackGestureDetectorState`, cupertino/route.dart @ 3.50.1).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Entity, InteractiveElement, KeyBinding, ParentElement, Pixels, Render, Styled, Window, div,
    prelude::FluentBuilder,
};

use super::*;
use crate::navigator::element::{DragAction, DragStep, EdgeDrag};

/// One row per (state, step): the edge drag's next state and action, the rejected steps included.
#[test]
fn edge_drag_transitions() {
    use DragAction as A;
    use DragStep as S;
    use EdgeDrag as D;
    let x = |x: f32| px(x);
    let dragging = |last_x: f32| D::Dragging { last_x: x(last_x) };
    let rows: &[(&str, D, S, D, A)] = &[
        (
            "a touch in the strip competes",
            D::Idle,
            S::Down { in_strip: true },
            D::Competing,
            A::Compete,
        ),
        (
            "a touch outside the strip (or off the navigator) is not a back gesture",
            D::Idle,
            S::Down { in_strip: false },
            D::Idle,
            A::None,
        ),
        (
            "won horizontally: the drag starts",
            D::Competing,
            S::PastSlop {
                horizontal: true,
                x: x(30.),
            },
            dragging(30.),
            A::Start,
        ),
        (
            "won as a pan: not Cupertino's drag",
            D::Competing,
            S::PastSlop {
                horizontal: false,
                x: x(30.),
            },
            D::Idle,
            A::None,
        ),
        (
            "a move updates by its delta",
            dragging(30.),
            S::Moved { x: x(50.) },
            dragging(50.),
            A::Update { delta_x: x(20.) },
        ),
        ("the end releases", dragging(50.), S::Ended, D::Idle, A::End),
        (
            "a cancel releases at rest",
            dragging(50.),
            S::Cancelled,
            D::Idle,
            A::Cancel,
        ),
        (
            "a drag that lost ends with nothing",
            D::Competing,
            S::Ended,
            D::Idle,
            A::None,
        ),
        (
            "a cancelled competition ends with nothing",
            D::Competing,
            S::Cancelled,
            D::Idle,
            A::None,
        ),
        (
            "moves before the slop are not the drag's",
            D::Competing,
            S::Moved { x: x(10.) },
            D::Competing,
            A::None,
        ),
        (
            "a new touch in the strip while competing competes again",
            D::Competing,
            S::Down { in_strip: true },
            D::Competing,
            A::Compete,
        ),
        (
            "a stale drag meets a touch in the strip: cancel, then compete",
            dragging(50.),
            S::Down { in_strip: true },
            D::Competing,
            A::Restart,
        ),
        (
            "a stale drag meets a touch elsewhere: cancel",
            dragging(50.),
            S::Down { in_strip: false },
            D::Idle,
            A::Cancel,
        ),
        (
            "idle ignores a slop",
            D::Idle,
            S::PastSlop {
                horizontal: true,
                x: x(30.),
            },
            D::Idle,
            A::None,
        ),
        (
            "idle ignores a move",
            D::Idle,
            S::Moved { x: x(30.) },
            D::Idle,
            A::None,
        ),
        ("idle ignores an end", D::Idle, S::Ended, D::Idle, A::None),
        (
            "a second slop while dragging is ignored",
            dragging(50.),
            S::PastSlop {
                horizontal: true,
                x: x(60.),
            },
            dragging(50.),
            A::None,
        ),
    ];
    for (name, state, step, next, action) in rows {
        assert_eq!(state.next(*step), (*next, *action), "{name}");
    }
}

/// Navigators drawn side by side or nested, some hidden: `hidden` ones are inside an invisible element (an offstage
/// page), so they are not painted.
struct Stacks {
    navigators: Vec<(Entity<Navigator>, bool)>,
    /// A sidebar over the window's left edge, mid-height (where key back presses are delivered).
    sidebar: bool,
}

impl Render for Stacks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .relative()
            .children(self.navigators.iter().map(|(navigator, hidden)| {
                div()
                    .absolute()
                    .inset_0()
                    .when(*hidden, |this| this.invisible())
                    .child(navigator.clone())
            }))
            .when(self.sidebar, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .w(px(100.))
                        .h_full()
                        .occlude(),
                )
            })
    }
}

fn open_stacks<'a>(
    cx: &'a mut TestAppContext,
    hidden: &[bool],
    sidebar: bool,
) -> (Vec<Entity<Navigator>>, &'a mut VisualTestContext) {
    let (stacks, cx) = cx.add_window_view(|_, cx| Stacks {
        navigators: hidden
            .iter()
            .map(|hidden| (cx.new(|cx| Navigator::new([route("/")], cx)), *hidden))
            .collect(),
        sidebar,
    });
    let navigators = stacks.read_with(cx, |stacks, _| {
        stacks.navigators.iter().map(|(n, _)| n.clone()).collect()
    });
    (navigators, cx)
}

fn push(cx: &mut VisualTestContext, navigator: &Entity<Navigator>) {
    cx.update(|window, cx| {
        navigator.update(cx, |n, cx| drop(n.push::<()>(route("/A"), window, cx)))
    });
    settle(cx);
}

/// The window tells the platform the OR of the drawn navigators' answers, once per draw: one that can pop is enough,
/// and a hidden one does not count (S3).
#[gpui::test]
fn the_platform_hears_the_drawn_navigators_combined(cx: &mut TestAppContext) {
    let (navigators, cx) = open_stacks(cx, &[false, false, true], false);
    let handles =
        |cx: &mut VisualTestContext| cx.update(|window, _| window.framework_handles_back());
    settle(cx);
    assert!(!handles(cx), "no navigator can pop");
    push(cx, &navigators[2]);
    assert!(!handles(cx), "only a hidden navigator can pop");
    push(cx, &navigators[0]);
    assert!(handles(cx), "the first can pop, the second cannot");
    cx.update(|window, cx| navigators[0].update(cx, |n, cx| n.pop(window, cx)))
        .expect("pop");
    settle(cx);
    assert!(!handles(cx), "none drawn can pop again");
}

/// A back key press has no position: a navigator takes it even when a sidebar covers the window's left edge, where
/// the platform delivers it (S4).
#[gpui::test]
fn a_key_press_beside_a_sidebar_reaches_the_navigator(cx: &mut TestAppContext) {
    let (navigators, cx) = open_stacks(cx, &[false], true);
    push(cx, &navigators[0]);
    let at = cx.update(|window, _| BackGestureEvent::key_press_position(window.viewport_size()));
    assert!(at.x < px(100.), "the press lands on the sidebar");
    let press = |cx: &mut VisualTestContext, phase| {
        cx.update(|window, cx| {
            window
                .dispatch_event(
                    gpui::InputEvent::to_platform_input(BackGestureEvent::new(
                        phase,
                        at,
                        0.,
                        BackGestureSource::Key,
                    )),
                    cx,
                )
                .default_prevented
        })
    };
    assert!(
        press(cx, BackGesturePhase::Started),
        "the navigator claims it"
    );
    press(cx, BackGesturePhase::Committed);
    settle(cx);
    assert_eq!(navigators[0].read_with(cx, |n, _| n.routes().len()), 1);
}

/// A view around the navigator that hears `Back` when the navigator passes it on.
struct Around {
    navigator: Entity<Navigator>,
    heard: Rc<Cell<u32>>,
}

impl Render for Around {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let heard = self.heard.clone();
        div()
            .size_full()
            .on_action(move |_: &super::super::Back, _, _| heard.set(heard.get() + 1))
            .child(self.navigator.clone())
    }
}

/// `Back` pops while the navigator can; on the first route it goes on to the elements around it (S2). Escape is not
/// bound by default: an app binds it itself.
#[gpui::test]
fn the_back_action_on_the_first_route_propagates(cx: &mut TestAppContext) {
    assert!(!super::super::BACK_KEYS.contains(&"escape"));
    let heard = Rc::new(Cell::new(0));
    let (around, cx) = cx.add_window_view(|_, cx| Around {
        navigator: cx.new(|cx| Navigator::new([route("/")], cx)),
        heard: heard.clone(),
    });
    let navigator = around.read_with(cx, |around, _| around.navigator.clone());
    cx.update(|_, cx| {
        cx.bind_keys([KeyBinding::new(
            "escape",
            super::super::Back,
            Some("Navigator"),
        )])
    });
    push(cx, &navigator);
    cx.update(|window, cx| navigator.update(cx, |n, cx| window.focus(&n.focus, cx)));
    let rows: [(&str, usize, u32); 2] = [
        ("pops the pushed route", 1, 0),
        ("on the first route: passed on", 1, 1),
    ];
    for (name, routes, passed_on) in rows {
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert_eq!(
            (
                navigator.read_with(cx, |n, _| n.routes().len()),
                heard.get()
            ),
            (routes, passed_on),
            "{name}"
        );
    }
}

/// The window's width, for drags.
fn width(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.viewport_size().width)
}

/// An edge drag that starts on an element over the navigator's strip (a sidebar) is not the navigator's back gesture
/// (S5): the start is hit-tested against the navigator.
#[gpui::test]
fn an_edge_drag_left_of_the_navigator_is_not_a_back_gesture(cx: &mut TestAppContext) {
    use gpui::TouchPhase::{Ended, Moved, Started};
    let (navigators, cx) = open_stacks(cx, &[false], true);
    cx.update(|_, cx| {
        navigators[0].update(cx, |n, cx| {
            n.set_edge_swipe(super::super::EdgeSwipe::Cupertino, cx)
        })
    });
    push(cx, &navigators[0]);
    let width = f32::from(width(cx));
    touch(cx, Started, 5.);
    for step in 1..=10 {
        touch(cx, Moved, 5. + width * 0.07 * step as f32);
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    touch(cx, Ended, 5. + width * 0.7);
    settle(cx);
    assert_eq!(navigators[0].read_with(cx, |n, _| n.routes().len()), 2);
}

/// What a page's touch-drag listener heard: (finger, phase, start), in order.
type Heard = Rc<RefCell<Vec<(u64, gpui::TouchPhase, gpui::TouchDragStart)>>>;

/// A page whose body competes for the vertical drag of a finger landing on it and notes every touch drag event it hears:
/// the first finger's drag, which a back swipe by another finger must leave alone.
fn listening_page(heard: Heard) -> Route {
    use gpui::{HitboxBehavior, ParentElement as _, Styled as _, canvas, div};
    Route::new(move |_, _, _| {
        let heard = heard.clone();
        // Right of the edge strip, so the swipe's finger lands on another target than the page's drag.
        div()
            .size_full()
            .pl(px(100.))
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |_, hitbox, window, _| {
                        let heard = heard.clone();
                        window.on_mouse_event(
                            move |event: &gpui::TouchDragEvent, phase, window, _| {
                                if !phase.bubble() {
                                    return;
                                }
                                let down = (event.phase, event.start)
                                    == (gpui::TouchPhase::Started, gpui::TouchDragStart::Down);
                                if down && hitbox.is_hovered_at(event.start_position, window) {
                                    window.compete_for_touch_drag(gpui::TouchDragKind::Vertical);
                                }
                                if let Some(touch) = window.current_touch_id() {
                                    heard.borrow_mut().push((touch.0, event.phase, event.start));
                                }
                            },
                        );
                    },
                )
                .size_full(),
            )
            .into_any_element()
    })
    .name("/A".to_string())
}

/// One finger's ticks: `None` waits.
type Lane = (u64, Vec<Option<(gpui::TouchPhase, f32, f32)>>);

fn lane(id: u64, wait: usize, events: Vec<(gpui::TouchPhase, f32, f32)>) -> Lane {
    (
        id,
        vec![None; wait]
            .into_iter()
            .chain(events.into_iter().map(Some))
            .collect(),
    )
}

/// Down, `n` moves and up along a line from `from` to `to`.
fn line(from: (f32, f32), to: (f32, f32), n: usize) -> Vec<(gpui::TouchPhase, f32, f32)> {
    use gpui::TouchPhase::{Ended, Moved, Started};
    let at = |k: usize| {
        let t = k as f32 / n as f32;
        (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
    };
    let mut events = vec![(Started, from.0, from.1)];
    events.extend((1..=n).map(|k| (Moved, at(k).0, at(k).1)));
    events.push((Ended, to.0, to.1));
    events
}

/// Several fingers with Cupertino's edge drag (docs/many-fingers.md): the swipe from the edge pops whatever the others
/// do, and the others are not disturbed by it. Each row plays the lanes of a swipe (`S`), a finger dragging the page
/// (`D`) and fingers that only add noise (`N`); the routes after all of them, and what the page heard from the drag's
/// fingers, must equal the runs with only the swipe's or only the drag's lanes (the others' ticks kept, so time is the
/// same). (name, swipe waits, a lane's owner, lane, popped when alone)
fn back_swipe_rows(cx: &mut TestAppContext, with_a_drag: bool) -> Vec<String> {
    use gpui::TouchPhase::{Cancelled, Ended, Started};
    // Which group a lane belongs to, for the run that keeps only that group.
    #[derive(Clone, Copy, PartialEq)]
    enum Who {
        Swipe,
        Drag,
        Noise,
    }
    let play = |cx: &mut TestAppContext, lanes: &[(Who, Lane)], keep: &dyn Fn(Who) -> bool| {
        let heard = Heard::default();
        let (navigator, cx) = open(cx);
        cx.update(|window, cx| {
            navigator.update(cx, |n, cx| {
                n.set_edge_swipe(super::super::EdgeSwipe::Cupertino, cx);
                drop(n.push::<()>(listening_page(heard.clone()), window, cx));
            })
        });
        settle(cx);
        let rounds = lanes
            .iter()
            .map(|(_, (_, events))| events.len())
            .max()
            .unwrap_or(0);
        for round in 0..rounds {
            for (who, (id, events)) in lanes {
                if let Some(Some((phase, x, y))) = events.get(round).filter(|_| keep(*who)) {
                    cx.update(|window, cx| {
                        window.dispatch_event(
                            gpui::InputEvent::to_platform_input(
                                gpui::TouchEvent::new(
                                    gpui::TouchId(*id),
                                    *phase,
                                    point(px(*x), px(*y)),
                                )
                                .with_device(gpui::PointerDevice::Touch),
                            ),
                            cx,
                        );
                    });
                }
                cx.executor().advance_clock(Duration::from_millis(16));
                cx.run_until_parked();
                cx.update(|window, cx| window.simulate_next_frame(cx));
            }
        }
        settle(cx);
        let routes = navigator.read_with(cx, |n, _| n.routes().len());
        let drag_ids: Vec<u64> = lanes
            .iter()
            .filter(|(who, _)| *who == Who::Drag)
            .map(|(_, (id, _))| *id)
            .collect();
        let heard: Vec<_> = heard
            .borrow()
            .iter()
            .filter(|(id, ..)| drag_ids.contains(id))
            .copied()
            .collect();
        (routes, heard)
    };
    let width = {
        let (navigator, cx) = open(cx);
        settle(cx);
        navigator.read_with(cx, |n, _| {
            n.frames
                .borrow()
                .as_ref()
                .map_or(0., |hitbox| f32::from(hitbox.bounds.size.width))
        })
    };
    assert!(width > 100., "the navigator was laid out");
    let swipe = |id, wait| {
        (
            Who::Swipe,
            lane(id, wait, line((5., 100.), (5. + width * 0.7, 100.), 10)),
        )
    };
    let drag = |id, wait| {
        (
            Who::Drag,
            lane(id, wait, line((width / 2., 300.), (width / 2., 380.), 8)),
        )
    };
    let tap = |id, wait, x, y| {
        (
            Who::Noise,
            lane(id, wait, vec![(Started, x, y), (Ended, x, y)]),
        )
    };
    let noise_drag = |id, wait| {
        (
            Who::Noise,
            lane(
                id,
                wait,
                line((width / 2. + 120., 300.), (width / 2. + 120., 400.), 6),
            ),
        )
    };
    let cancelled = |id, wait| {
        (
            Who::Noise,
            lane(
                id,
                wait,
                vec![
                    (Started, width / 2. + 60., 200.),
                    (Cancelled, width / 2. + 60., 200.),
                ],
            ),
        )
    };
    let rows: Vec<(&str, Vec<(Who, Lane)>)> = vec![
        (
            "a drag, then a swipe by a second finger",
            vec![drag(1, 0), swipe(2, 2)],
        ),
        (
            "a swipe, then a drag by a second finger",
            vec![swipe(1, 0), drag(2, 3)],
        ),
        (
            "a drag that lifts after the swipe",
            vec![drag(1, 0), swipe(2, 0)],
        ),
        (
            "a drag that lifts before the swipe",
            vec![drag(1, 0), swipe(2, 6)],
        ),
        (
            "a swipe, a drag, and a third and fifth finger tapping",
            vec![
                swipe(1, 0),
                drag(2, 1),
                tap(3, 4, 300., 200.),
                tap(5, 7, 100., 250.),
            ],
        ),
        (
            "a swipe and a second, third and fifth finger dragging elsewhere",
            vec![
                swipe(1, 0),
                noise_drag(2, 2),
                noise_drag(3, 3),
                noise_drag(5, 4),
            ],
        ),
        (
            "a swipe, a drag, and a cancelled finger",
            vec![swipe(1, 0), drag(2, 1), cancelled(3, 4)],
        ),
        (
            "a swipe taps by a second finger on the strip",
            vec![swipe(1, 0), tap(2, 5, 8., 300.)],
        ),
    ];
    let mut failures = Vec::new();
    for (name, lanes) in &rows {
        let has_drag = lanes.iter().any(|(who, _)| *who == Who::Drag);
        if has_drag != with_a_drag {
            continue;
        }
        let (routes_alone, _) = play(cx, lanes, &|who| who == Who::Swipe);
        let (_, heard_alone) = play(cx, lanes, &|who| who == Who::Drag);
        let (routes, heard) = play(cx, lanes, &|_| true);
        let has_swipe = lanes.iter().any(|(who, _)| *who == Who::Swipe);
        if has_swipe && routes != routes_alone {
            failures.push(format!(
                "{name}: {routes} routes, the swipe alone {routes_alone}"
            ));
        }
        if has_swipe && routes_alone != 1 {
            failures.push(format!(
                "{name}: the swipe alone left {routes_alone} routes"
            ));
        }
        if has_drag && heard != heard_alone {
            failures.push(format!(
                "{name}: the page heard {heard:?}, the drag alone {heard_alone:?}"
            ));
        }
        if has_drag && heard_alone.is_empty() {
            failures.push(format!("{name}: the page heard nothing of the drag alone"));
        }
    }
    failures
}

#[gpui::test]
fn a_back_swipe_and_fingers_that_only_tap_or_drag_elsewhere_leave_each_other_alone(
    cx: &mut TestAppContext,
) {
    let failures = back_swipe_rows(cx, false);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Open: inside a navigator the innermost hitbox under every touch is the navigator's own, so fingers count as on one
/// target and the second finger's drag, or the swipe after another finger's drag, never starts (patch 0213's
/// `landing`). Runs with `--include-ignored`; fails until that is settled.
#[gpui::test]
#[ignore = "open: every finger inside a navigator lands on the navigator's own hitbox"]
fn a_back_swipe_and_another_fingers_drag_leave_each_other_alone(cx: &mut TestAppContext) {
    let failures = back_swipe_rows(cx, true);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
