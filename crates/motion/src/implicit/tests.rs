// Ported from flutter/flutter packages/flutter/test/widgets/implicit_animations_test.dart and
// packages/flutter/test/widgets/animated_size_test.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// One row per Flutter test that applies to a value (the widget-specific tween and dispose tests do not). The layout
// transition rows are Parallax's own (Reanimated has no tests for its presets at 4.8.0): bounds in, painted rect
// out per frame, from each preset's `build()`.

use std::time::Duration;

use gpui::{
    Bounds, Context, Pixels, Point, Render, Size, TestAppContext, Window, WindowHandle, canvas,
    div, point, prelude::*, px, size,
};
use web_time::Instant;

use super::{
    CurvedTransition, EntryExitTransition, FadingTransition, ImplicitExt, JumpingTransition,
    LayoutExt, LayoutTransition, LinearTransition, Phase, SequencedTransition,
    layout::LayoutState,
    size::{SizeMotion, SizeState},
    steps::Step,
};
use crate::{
    chain::BaseAnimationBuilder,
    curves::{Curve, Curves},
    motion::{MotionValue, ReduceMotion, Spring, SpringForm, Timing, Transition},
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// `animationDuration` of implicit_animations_test.dart, linear (the widgets' default curve).
fn flutter_timing() -> Transition {
    Timing::new(ms(1000), Curves::LINEAR).into()
}

fn close<T: MotionValue + std::fmt::Debug>(a: &T, b: &T) -> bool {
    let (a, b) = (a.to_components(), b.to_components());
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
}

/// The "… transition test"s: toggle, then sample at 0, 500, 750 and 1000 ms of a 1000 ms linear animation.
fn transition_row<T: MotionValue + std::fmt::Debug>(name: &str, from: T, to: T, expected: [T; 4]) {
    let start = Instant::now();
    let mut implicit = super::Implicit::new(from.clone());
    implicit.update(from, flutter_timing(), start, false);
    for (time, expected) in [0, 500, 750, 1000].into_iter().zip(expected) {
        let value = implicit.update(to.clone(), flutter_timing(), start + ms(time), false);
        assert!(close(&value, &expected), "{name} at {time} ms: {value:?}");
    }
}

#[test]
fn transition_tests() {
    transition_row(
        "AnimatedOpacity transition test",
        0.0_f32,
        1.0,
        [0.0, 0.5, 0.75, 1.0],
    );
    transition_row(
        "SliverAnimatedOpacity transition test",
        0.0_f32,
        1.0,
        [0.0, 0.5, 0.75, 1.0],
    );
    transition_row(
        "AnimatedScale transition test",
        1.0_f32,
        2.0,
        [1.0, 1.5, 1.75, 2.0],
    );
    transition_row(
        "AnimatedRotation transition test",
        0.0_f32,
        1.5,
        [0.0, 0.75, 1.125, 1.5],
    );
    let slide = |v: f32| point(px(v), px(v));
    transition_row(
        "AnimatedSlide transition test",
        slide(0.),
        slide(1.),
        [slide(0.), slide(0.5), slide(0.75), slide(1.)],
    );
}

/// The "… onEnd callback test"s: `onEnd` fires once per completed animation, never before the duration has passed
/// (`tapTest2and3` included).
fn on_end_row<T: MotionValue + std::fmt::Debug>(name: &str, a: T, b: T) {
    let mut now = Instant::now();
    let mut implicit = super::Implicit::new(a.clone());
    let mut ended = 0;
    let mut pump = |implicit: &mut super::Implicit<T>, target: &T, now: Instant| {
        implicit.update(target.clone(), flutter_timing(), now, false);
        ended += usize::from(implicit.phase() == Phase::Ended);
        ended
    };
    pump(&mut implicit, &a, now);
    // tap, pump, pump(animationDuration), pump(additionalDelay)
    assert_eq!(pump(&mut implicit, &b, now), 0, "{name}");
    now += ms(1000);
    assert_eq!(
        pump(&mut implicit, &b, now),
        0,
        "{name}: not before the end"
    );
    now += ms(1);
    assert_eq!(pump(&mut implicit, &b, now), 1, "{name}");
    // tapTest2and3: tap back, pump, pump(animationDuration + additionalDelay), twice.
    for (expected, target) in [(2, &a), (3, &b)] {
        pump(&mut implicit, target, now);
        now += ms(1001);
        assert_eq!(pump(&mut implicit, target, now), expected, "{name}");
    }
}

#[test]
fn on_end_callback_tests() {
    // (Flutter test, from, to): each widget's toggled field.
    let scalars = [
        ("AnimatedContainer onEnd callback test", 20.0_f32, 10.0),
        ("AnimatedPadding onEnd callback test", 16.0, 8.0),
        ("AnimatedPositioned onEnd callback test", 20.0, 10.0),
        (
            "AnimatedPositionedDirectional onEnd callback test",
            20.0,
            10.0,
        ),
        ("AnimatedScale onEnd callback test", 1.0, 2.0),
        ("AnimatedRotation onEnd callback test", 0.0, 1.5),
        ("AnimatedOpacity onEnd callback test", 0.0, 1.0),
        (
            "AnimatedFractionallySizedBox onEnd callback test",
            0.5,
            0.75,
        ),
        ("SliverAnimatedOpacity onEnd callback test", 0.0, 1.0),
        ("TweenAnimationBuilder onEnd callback test", 1.0, 2.0),
    ];
    for (name, a, b) in scalars {
        on_end_row(name, a, b);
    }
    let points = [
        (
            "AnimatedAlign onEnd callback test",
            point(px(-1.), px(-1.)),
            point(px(1.), px(1.)),
        ),
        (
            "AnimatedSlide onEnd callback test",
            point(px(0.), px(0.)),
            point(px(1.), px(1.)),
        ),
    ];
    for (name, a, b) in points {
        on_end_row(name, a, b);
    }
}

#[test]
fn a_retargeted_spring_keeps_its_velocity_and_ends_once() {
    let start = Instant::now();
    let mut implicit = super::Implicit::new(px(0.));
    implicit.update(px(100.), Spring::default(), start, false);
    let midway = implicit.update(px(100.), Spring::default(), start + ms(50), false);
    // Retargeted mid-flight: a frame later it is further on than a spring starting there from rest.
    implicit.update(px(300.), Spring::default(), start + ms(50), false);
    let next = implicit.update(px(300.), Spring::default(), start + ms(66), false);
    let mut rest = super::Implicit::new(midway);
    rest.update(px(300.), Spring::default(), start, false);
    let from_rest = rest.update(px(300.), Spring::default(), start + ms(16), false);
    assert!(
        next > from_rest && implicit.phase() == Phase::Animating,
        "{next:?} <= {from_rest:?}"
    );
    let ends = (1..200)
        .filter(|frame| {
            implicit.update(
                px(300.),
                Spring::default(),
                start + ms(66 + frame * 16),
                false,
            );
            implicit.phase() == Phase::Ended
        })
        .count();
    assert_eq!((ends, implicit.value()), (1, px(300.)));
}

#[test]
fn a_target_that_is_not_finite_is_ignored() {
    // (name, target): each frame keeps the running animation to 1.0 and its phase.
    let rows = [
        ("NaN", f32::NAN),
        ("infinity", f32::INFINITY),
        ("minus infinity", f32::NEG_INFINITY),
    ];
    for (name, bad) in rows {
        let start = Instant::now();
        let mut implicit = super::Implicit::new(0.0_f32);
        implicit.update(1.0, flutter_timing(), start, false);
        let before = implicit.update(1.0, flutter_timing(), start + ms(50), false);
        let value = implicit.update(bad, flutter_timing(), start + ms(100), false);
        assert!(value.is_finite() && value > before, "{name}: {value}");
        assert_eq!(implicit.phase(), Phase::Animating, "{name}");
        let end = implicit.update(bad, flutter_timing(), start + ms(1100), false);
        assert_eq!((end, implicit.phase()), (1.0, Phase::Ended), "{name}");
    }
}

#[test]
fn reduced_motion_jumps_and_ends() {
    let mut implicit = super::Implicit::new(0.0_f32);
    assert_eq!(
        implicit.update(1.0, flutter_timing(), Instant::now(), true),
        1.0
    );
    assert_eq!(implicit.phase(), Phase::Ended);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

/// Moves a rect from `FROM` to `TO` by `transition` and samples it: (ms, painted rect, opacity) rows.
fn layout_rows(
    name: &str,
    transition: impl Into<LayoutTransition>,
    rows: &[(u64, Bounds<Pixels>, f32)],
) {
    let transition = transition.into();
    let start = Instant::now();
    let mut state = LayoutState::new(FROM, ReduceMotion::System);
    // Laid out at FROM, then at TO from `start` on.
    state.frame(FROM, &transition, start, false);
    state.frame(TO, &transition, start, false);
    for &(time, expected, opacity) in rows {
        let (painted, alpha, _) = state.frame(TO, &transition, start + ms(time), false);
        assert!(
            close(&painted, &expected) && (alpha - opacity).abs() < 1e-3,
            "{name} at {time} ms: {painted:?} at {alpha}"
        );
    }
    let (painted, alpha, moving) = state.frame(TO, &transition, start + ms(5000), false);
    assert!(
        !moving && close(&painted, &TO) && alpha == 1.,
        "{name} settles at the target"
    );
}

const FROM: Bounds<Pixels> = Bounds {
    origin: Point {
        x: Pixels::ZERO,
        y: Pixels::ZERO,
    },
    size: Size {
        width: px(100.),
        height: px(50.),
    },
};
const TO: Bounds<Pixels> = Bounds {
    origin: Point {
        x: px(100.),
        y: px(200.),
    },
    size: Size {
        width: px(200.),
        height: px(100.),
    },
};

#[test]
fn layout_transition_presets() {
    // `Easing.inOut(Easing.quad)` at 1/4 and 1/2.
    let (quarter, half) = (0.125, 0.5);
    let lerp = |t: f32| rect(100. * t, 200. * t, 100. + 100. * t, 50. + 50. * t);
    layout_rows(
        "LinearTransition",
        LinearTransition::default(),
        &[
            (0, FROM, 1.),
            (75, lerp(quarter), 1.),
            (150, lerp(half), 1.),
            (300, TO, 1.),
        ],
    );
    layout_rows(
        "LinearTransition.delay(100)",
        LinearTransition::default().delay(ms(100)),
        &[(100, FROM, 1.), (250, lerp(half), 1.)],
    );
    layout_rows(
        "LinearTransition.duration(1000).easing(linear)",
        LinearTransition::default()
            .duration(ms(1000))
            .easing(Curves::LINEAR),
        &[(500, lerp(0.5), 1.)],
    );
    // x and width in the first 250 ms, then y and height.
    layout_rows(
        "SequencedTransition",
        SequencedTransition::default(),
        &[
            (125, rect(50., 0., 150., 50.), 1.),
            (250, rect(100., 0., 200., 50.), 1.),
            (375, rect(100., 100., 200., 75.), 1.),
        ],
    );
    layout_rows(
        "SequencedTransition.reverse()",
        SequencedTransition::default().reverse(),
        &[(250, rect(0., 200., 100., 100.), 1.)],
    );
    // Fades out at the old rect for 250 ms, jumps, fades in.
    layout_rows(
        "FadingTransition",
        FadingTransition::default(),
        &[
            (125, FROM, 0.5),
            (249, FROM, 0.0),
            (250, TO, 0.0),
            (375, TO, 0.5),
        ],
    );
    // Up by the larger distance (200) above the higher end (0) in 150 ms, then a bounce down.
    let out_exp = |t: f32| 1. - 2_f32.powf(-10. * t);
    let up = -200. * out_exp(0.5);
    layout_rows(
        "JumpingTransition",
        JumpingTransition::default(),
        &[
            (
                75,
                rect(
                    100. * quarter,
                    up,
                    100. + 100. * quarter,
                    50. + 50. * quarter,
                ),
                1.,
            ),
            (150, rect(50., -200., 150., 75.), 1.),
            (
                225,
                rect(
                    87.5,
                    -200. + 400. * Curves::BOUNCE_OUT.transform(0.5),
                    187.5,
                    93.75,
                ),
                1.,
            ),
        ],
    );
    let in_exp = |t: f32| 2_f32.powf(10. * (t - 1.));
    layout_rows(
        "CurvedTransition",
        CurvedTransition::default(),
        &[(
            150,
            rect(
                100. * Curves::EASE_IN.transform(0.5),
                200. * Curves::EASE_OUT.transform(0.5),
                100. + 100. * in_exp(0.5),
                50. + 50. * out_exp(0.5),
            ),
            1.,
        )],
    );
    // `FadeOut` while moving (no delay set, so the rect does not wait), then `FadeIn`.
    layout_rows(
        "EntryExitTransition",
        EntryExitTransition::default(),
        &[(150, lerp(half), 0.5), (300, TO, 0.0), (450, TO, 0.5)],
    );
    layout_rows(
        "EntryExitTransition.delay(10)",
        EntryExitTransition::default().delay(ms(10)),
        &[(305, FROM, 0.0)],
    );
}

#[test]
fn a_springified_layout_move_takes_a_later_duration() {
    let plan = LinearTransition::default()
        .springify()
        .duration(ms(500))
        .plan([10., 20., 100., 50.]);
    let mut form = None;
    if let Step::To(_, Transition::Spring(spring)) = &plan.rect[0][0] {
        form = Some(spring.form);
    }
    assert_eq!(
        form,
        Some(SpringForm::Duration {
            duration: ms(500),
            damping_ratio: 1.0
        })
    );
}

#[test]
fn a_springified_layout_move_keeps_its_velocity_when_retargeted() {
    let transition: LayoutTransition = LinearTransition::default().springify().into();
    let start = Instant::now();
    let further = rect(400., 400., 200., 100.);
    let mut state = LayoutState::new(FROM, ReduceMotion::System);
    state.frame(TO, &transition, start, false);
    let (midway, _, _) = state.frame(TO, &transition, start + ms(50), false);
    state.frame(further, &transition, start + ms(50), false);
    let (next, _, moving) = state.frame(further, &transition, start + ms(66), false);
    let mut rest = LayoutState::new(midway, ReduceMotion::System);
    rest.frame(further, &transition, start, false);
    let (from_rest, _, _) = rest.frame(further, &transition, start + ms(16), false);
    assert!(
        moving && next.origin.x > from_rest.origin.x,
        "{next:?} vs {from_rest:?}"
    );
}

#[test]
fn layout_rests_without_a_move_and_jumps_when_reduced() {
    let transition = LayoutTransition::default();
    let mut state = LayoutState::new(FROM, ReduceMotion::System);
    // (case, target, OS reduces, painted, still moving)
    let rows = [
        ("no move", FROM, false, FROM, false),
        ("reduced", TO, true, TO, false),
    ];
    for (name, target, reduce, painted, moving) in rows {
        let frame = state.frame(target, &transition, Instant::now(), reduce);
        assert_eq!((frame.0, frame.2), (painted, moving), "{name}");
    }
}

/// AnimatedSize, 200 ms linear (animated_size_test.dart's setup), driven by its child's size per frame:
/// (ms, child size, box size, state).
fn size_rows(name: &str, rows: &[(u64, f32, Option<f32>, Option<SizeState>)]) {
    let transition: Transition = Timing::new(ms(200), Curves::LINEAR).into();
    let start = Instant::now();
    let square = |v: f32| size(px(v), px(v));
    let mut motion = SizeMotion::new(square(rows[0].1));
    for &(time, child, boxed, state) in rows {
        let (size, _) = motion.frame(square(child), &transition, start + ms(time), false);
        if let Some(boxed) = boxed {
            assert!(
                close(&size, &square(boxed)),
                "{name} at {time} ms: {size:?}"
            );
        }
        if let Some(state) = state {
            assert_eq!(motion.state(), state, "{name} at {time} ms");
        }
    }
}

#[test]
fn animated_size_tests() {
    use SizeState::*;
    size_rows(
        "animates forwards then backwards with stable-sized children",
        &[
            (0, 100., Some(100.), Some(Stable)),
            (0, 200., Some(100.), None),
            (100, 200., Some(150.), None),
            (200, 200., Some(200.), None),
            (200, 100., Some(200.), None),
            (300, 100., Some(150.), None),
            (400, 100., Some(100.), Some(Stable)),
        ],
    );
    let still: Vec<_> = (0..20)
        .map(|i| (i * 10, 100., Some(100.), Some(Stable)))
        .collect();
    size_rows("does not run animation unnecessarily", &still);
    // The child is an AnimatedContainer going 100 → 200 in 100 ms, then 200 → 100 in 1 ms.
    size_rows(
        "tracks unstable child, then resumes animation when child stabilizes",
        &[
            (0, 100., Some(100.), Some(Stable)),
            (1, 101., None, Some(Changed)),
            (50, 150., Some(150.), Some(Unstable)),
            (100, 200., Some(200.), Some(Unstable)),
            (150, 200., Some(200.), Some(Stable)),
            (151, 100., Some(200.), Some(Changed)),
            (251, 100., Some(150.), Some(Stable)),
            (351, 100., Some(100.), Some(Stable)),
        ],
    );
}

#[test]
fn animated_size_state_table() {
    use SizeState::*;
    // (state, child changed, next): RenderAnimatedSize's performLayout switch.
    let rows = [
        (Stable, true, Changed),
        (Stable, false, Stable),
        (Changed, true, Unstable),
        (Changed, false, Stable),
        (Unstable, true, Unstable),
        (Unstable, false, Stable),
    ];
    let square = |v: f32| size(px(v), px(v));
    for (state, changed, next) in rows {
        let mut motion = SizeMotion::new(square(100.));
        // Walk to `state` first: Changed needs one change, Unstable two.
        let walk: &[f32] = match state {
            Stable => &[],
            Changed => &[200.],
            Unstable => &[200., 300.],
        };
        let transition: Transition = Timing::new(ms(200), Curves::LINEAR).into();
        let mut child = 100.;
        for &size in walk {
            child = size;
            motion.frame(square(child), &transition, Instant::now(), false);
        }
        assert_eq!(motion.state(), state);
        let child = if changed { child + 50. } else { child };
        motion.frame(square(child), &transition, Instant::now(), false);
        assert_eq!(
            motion.state(),
            next,
            "{state:?} with the child changed: {changed}"
        );
    }
}

/// Where the first row painted, per frame (its canvas's prepaint bounds).
type Painted = std::rc::Rc<std::cell::RefCell<Vec<Bounds<Pixels>>>>;

/// A window with an implicit width, two rows that swap places with a layout transition, and an animated size.
struct Shown {
    wide: bool,
    swapped: bool,
    grown: bool,
    painted: Painted,
}

impl Render for Shown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.animated(
            "width",
            px(if self.wide { 300. } else { 80. }),
            flutter_timing(),
            cx,
        );
        let painted = self.painted.clone();
        let first = canvas(
            move |bounds, _, _| painted.borrow_mut().push(bounds),
            |_, _, _, _| {},
        )
        .h(px(20.))
        .w_full()
        .layout("first", LinearTransition::default());
        let second = div()
            .h(px(20.))
            .layout("second", LinearTransition::default());
        let rows = match self.swapped {
            false => [first.into_any_element(), second.into_any_element()],
            true => [second.into_any_element(), first.into_any_element()],
        };
        let grown = px(if self.grown { 60. } else { 20. });
        div()
            .flex()
            .flex_col()
            .child(div().h(px(10.)).w(width))
            .children(rows)
            .child(div().size(grown).animate_size("size", flutter_timing()))
    }
}

fn open(cx: &mut TestAppContext) -> (WindowHandle<Shown>, Painted) {
    let painted = Painted::default();
    let shown = painted.clone();
    let window = cx.open_window(size(px(400.), px(400.)), move |_, _| Shown {
        wide: false,
        swapped: false,
        grown: false,
        painted: shown,
    });
    cx.run_until_parked();
    (window, painted)
}

/// Delivers the next frame after `step`, returning how many frame callbacks were waiting.
fn frame(window: &WindowHandle<Shown>, cx: &mut TestAppContext, step: Duration) -> usize {
    cx.executor().advance_clock(step);
    let callbacks = window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap_or(0);
    cx.run_until_parked();
    callbacks
}

/// A change to the shown state.
type Toggle = fn(&mut Shown);

/// Gate 7's no-idle-frames rule for implicit values, layout transitions and animated sizes: each change animates
/// over frames, and none are asked for once everything rests.
#[gpui::test]
fn every_change_animates_then_the_window_idles(cx: &mut TestAppContext) {
    let (window, painted) = open(cx);
    assert_eq!(frame(&window, cx, ms(16)), 0, "nothing moves yet");
    let rested = *painted.borrow().last().expect("the first row painted");
    let toggles: [(&str, Toggle); 3] = [
        ("implicit width", |shown| shown.wide = true),
        ("swapped rows", |shown| shown.swapped = true),
        ("animated size", |shown| shown.grown = true),
    ];
    for (name, toggle) in toggles {
        window
            .update(cx, |shown, _, cx| {
                toggle(shown);
                cx.notify();
            })
            .ok();
        cx.run_until_parked();
        let mut moving = 0;
        while frame(&window, cx, ms(16)) > 0 {
            moving += 1;
            assert!(moving < 500, "{name}: never settled");
        }
        assert!(moving > 10, "{name}: animated over {moving} frames");
        for _ in 0..3 {
            assert_eq!(
                frame(&window, cx, Duration::from_secs(1)),
                0,
                "{name}: idle frame requested"
            );
        }
    }
    // The first row moved down by one row, through the rows between.
    let painted = painted.borrow();
    let end = *painted.last().expect("painted");
    assert_eq!(end.origin.y, rested.origin.y + px(20.));
    assert!(
        painted
            .iter()
            .any(|b| b.origin.y > rested.origin.y && b.origin.y < end.origin.y)
    );
}

#[gpui::test]
fn reduced_motion_requests_no_frames(cx: &mut TestAppContext) {
    let (window, _) = open(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    window
        .update(cx, |shown, _, cx| {
            (shown.wide, shown.swapped, shown.grown) = (true, true, true);
            cx.notify();
        })
        .ok();
    cx.run_until_parked();
    assert_eq!(frame(&window, cx, ms(16)), 0);
}

#[gpui::test]
fn animated_size_does_not_crash_at_zero_size(cx: &mut TestAppContext) {
    struct Zero;
    impl Render for Zero {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_0()
                .child(div().size_0().animate_size("zero", flutter_timing()))
        }
    }
    cx.open_window(size(px(100.), px(100.)), |_, _| Zero);
    cx.run_until_parked();
}
