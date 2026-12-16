// Ported from flutter/flutter packages/flutter/test/animation/curves_test.dart, tween_test.dart and
// animations_test.dart (its `TweenSequence` cases) @ 3.50.1 (ae9b586f34).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// One table row per Flutter expectation, named after its Flutter test. Not ported: `toString` / one-line
// description checks (Rust has `Debug`), the `throws flutter error when tweening types ...` cases (a type that
// cannot lerp does not compile), `Matrix4Tween`, `BorderTween`, `BorderRadiusTween` (no such GPUI types), and the
// `Can animate tweens` / `Can drive tweens` cases (they need an AnimationController: the motion lane's tables).

#![allow(clippy::type_complexity)] // Table rows are plain tuples.

use super::*;
use crate::Error;
use gpui::{
    Bounds, Corners, DefiniteLength, Edges, Hsla, Pixels, Rgba, Size, point as gpoint, px, rgba,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn pt(x: f64, y: f64) -> Point<f64> {
    Point { x, y }
}

fn close(actual: f64, expected: f64, epsilon: f64) -> bool {
    (actual - expected).abs() <= epsilon
}

// Every predefined curve, named, for the sanity tables.
fn all_curves() -> Vec<(&'static str, Box<dyn Curve>)> {
    vec![
        ("linear", Box::new(Curves::LINEAR)),
        ("decelerate", Box::new(Curves::DECELERATE)),
        (
            "fastLinearToSlowEaseIn",
            Box::new(Curves::FAST_LINEAR_TO_SLOW_EASE_IN),
        ),
        (
            "fastEaseInToSlowEaseOut",
            Box::new(Curves::FAST_EASE_IN_TO_SLOW_EASE_OUT),
        ),
        ("ease", Box::new(Curves::EASE)),
        ("easeIn", Box::new(Curves::EASE_IN)),
        ("easeInToLinear", Box::new(Curves::EASE_IN_TO_LINEAR)),
        ("easeInSine", Box::new(Curves::EASE_IN_SINE)),
        ("easeInQuad", Box::new(Curves::EASE_IN_QUAD)),
        ("easeInCubic", Box::new(Curves::EASE_IN_CUBIC)),
        ("easeInQuart", Box::new(Curves::EASE_IN_QUART)),
        ("easeInQuint", Box::new(Curves::EASE_IN_QUINT)),
        ("easeInExpo", Box::new(Curves::EASE_IN_EXPO)),
        ("easeInCirc", Box::new(Curves::EASE_IN_CIRC)),
        ("easeInBack", Box::new(Curves::EASE_IN_BACK)),
        ("easeOut", Box::new(Curves::EASE_OUT)),
        ("linearToEaseOut", Box::new(Curves::LINEAR_TO_EASE_OUT)),
        ("easeOutSine", Box::new(Curves::EASE_OUT_SINE)),
        ("easeOutQuad", Box::new(Curves::EASE_OUT_QUAD)),
        ("easeOutCubic", Box::new(Curves::EASE_OUT_CUBIC)),
        ("easeOutQuart", Box::new(Curves::EASE_OUT_QUART)),
        ("easeOutQuint", Box::new(Curves::EASE_OUT_QUINT)),
        ("easeOutExpo", Box::new(Curves::EASE_OUT_EXPO)),
        ("easeOutCirc", Box::new(Curves::EASE_OUT_CIRC)),
        ("easeOutBack", Box::new(Curves::EASE_OUT_BACK)),
        ("easeInOut", Box::new(Curves::EASE_IN_OUT)),
        ("easeInOutSine", Box::new(Curves::EASE_IN_OUT_SINE)),
        ("easeInOutQuad", Box::new(Curves::EASE_IN_OUT_QUAD)),
        ("easeInOutCubic", Box::new(Curves::EASE_IN_OUT_CUBIC)),
        (
            "easeInOutCubicEmphasized",
            Box::new(Curves::EASE_IN_OUT_CUBIC_EMPHASIZED),
        ),
        ("easeInOutQuart", Box::new(Curves::EASE_IN_OUT_QUART)),
        ("easeInOutQuint", Box::new(Curves::EASE_IN_OUT_QUINT)),
        ("easeInOutExpo", Box::new(Curves::EASE_IN_OUT_EXPO)),
        ("easeInOutCirc", Box::new(Curves::EASE_IN_OUT_CIRC)),
        ("easeInOutBack", Box::new(Curves::EASE_IN_OUT_BACK)),
        ("fastOutSlowIn", Box::new(Curves::FAST_OUT_SLOW_IN)),
        ("slowMiddle", Box::new(Curves::SLOW_MIDDLE)),
        ("bounceIn", Box::new(Curves::BOUNCE_IN)),
        ("bounceOut", Box::new(Curves::BOUNCE_OUT)),
        ("bounceInOut", Box::new(Curves::BOUNCE_IN_OUT)),
        ("elasticIn", Box::new(Curves::ELASTIC_IN)),
        ("elasticOut", Box::new(Curves::ELASTIC_OUT)),
        ("elasticInOut", Box::new(Curves::ELASTIC_IN_OUT)),
    ]
}

/// (Flutter test, curve, t, expected, epsilon): one row per `expect(curve.transform(t), ...)`.
#[test]
fn curve_values() {
    let ease = Curves::EASE;
    let rows: Vec<(&str, Box<dyn Curve>, f32, f32, f32)> = vec![
        (
            "Threshold has a threshold",
            Box::new(Threshold(0.25)),
            0.0,
            0.0,
            0.0,
        ),
        (
            "Threshold has a threshold",
            Box::new(Threshold(0.25)),
            0.24,
            0.0,
            0.0,
        ),
        (
            "Threshold has a threshold",
            Box::new(Threshold(0.25)),
            0.25,
            1.0,
            0.0,
        ),
        (
            "Threshold has a threshold",
            Box::new(Threshold(0.25)),
            0.26,
            1.0,
            0.0,
        ),
        (
            "Threshold has a threshold",
            Box::new(Threshold(0.25)),
            1.0,
            1.0,
            0.0,
        ),
        (
            "ThreePointCubic interpolates midpoint",
            Box::new(Curves::EASE_IN_OUT_CUBIC_EMPHASIZED),
            0.166666,
            0.4,
            0.0,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.0,
            0.0,
            0.0,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.1,
            0.1,
            0.0,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.25,
            0.25,
            0.0,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.3,
            0.3,
            0.0,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.5,
            0.760461,
            1e-6,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            0.75,
            0.962055,
            1e-6,
        ),
        (
            "Split interpolates values properly",
            Box::new(Split::new(0.3)),
            1.0,
            1.0,
            0.0,
        ),
        (
            "CurveTween",
            Box::new(Curves::EASE_IN),
            0.5,
            0.31640625,
            0.0,
        ),
        (
            "Curve flipped control test (0.0)",
            Box::new(ease.flipped()),
            0.0,
            0.0,
            0.001,
        ),
        (
            "Curve flipped control test (1.0)",
            Box::new(ease.flipped()),
            1.0,
            1.0,
            0.001,
        ),
    ];
    for (name, curve, t, expected, epsilon) in rows {
        let actual = curve.transform(t);
        assert!(
            (actual - expected).abs() <= epsilon,
            "{name}: transform({t}) = {actual}, want {expected}"
        );
    }
    assert!(
        ease.flipped().transform(0.5) < ease.transform(0.5),
        "Curve flipped control test"
    );
}

/// `Curve transform method should return 0.0 for t=0.0 and 1.0 for t=1.0`, extended to every predefined curve.
#[test]
fn curve_endpoints() {
    let mut rows: Vec<(&str, Box<dyn Curve>)> = vec![
        ("SawTooth(2)", Box::new(SawTooth(2))),
        ("Interval(0, 1)", Box::new(Interval::new(0.0, 1.0))),
        ("Split(0.5)", Box::new(Split::new(0.5))),
        ("Threshold(0.5)", Box::new(Threshold(0.5))),
        (
            "FlippedCurve(easeInOutExpo)",
            Box::new(FlippedCurve(Curves::EASE_IN_OUT_EXPO)),
        ),
    ];
    rows.extend(all_curves());
    for (name, curve) in rows {
        assert_eq!(curve.transform(0.0), 0.0, "{name} at 0");
        assert_eq!(curve.transform(1.0), 1.0, "{name} at 1");
    }
}

/// A zero-width interval is a step at its point, not a division by zero: at `t == begin` it used to become NaN and
/// panic the debug assertion in `Curve::transform`.
#[test]
fn a_zero_width_interval_is_a_step() {
    let interval = Interval::new(0.5, 0.5);
    let rows = [(0.0, 0.0), (0.4, 0.0), (0.5, 1.0), (0.6, 1.0), (1.0, 1.0)];
    for (t, expected) in rows {
        assert_eq!(interval.transform(t), expected, "Interval(0.5, 0.5) at {t}");
    }
}

/// `Curve is continuous`: no step between samples 0.005 apart is steeper than slope 20, for every predefined
/// curve but `easeInOutExpo`, which is discontinuous at its midpoint.
#[test]
fn curve_is_continuous() {
    const SKIP: [&str; 1] = ["easeInOutExpo"];
    const DELTA: f32 = 0.005;
    const MAXIMUM_SLOPE: f32 = 20.0;
    for (name, curve) in all_curves()
        .into_iter()
        .filter(|(name, _)| !SKIP.contains(name))
    {
        let mut x = 0.0f32;
        while x < 1.0 - DELTA {
            let delta_y = curve.transform(x) - curve.transform(x + DELTA);
            assert!(
                delta_y.abs() < DELTA * MAXIMUM_SLOPE,
                "Curve is continuous: {name} discontinuous at {x}"
            );
            x += DELTA;
        }
    }
}

fn estimate_bounds(curve: &dyn Curve) -> (f32, f32) {
    (0..=10)
        .map(|i| curve.transform(i as f32 / 10.0))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), v| {
            (min.min(v), max.max(v))
        })
}

/// `Bounce stays in bounds`, `Elastic overshoots its bounds`, `Back overshoots its bounds`, `Decelerate does so`:
/// (test, curve, undershoots below 0, overshoots above 1) over t = 0.0, 0.1, …, 1.0.
#[test]
fn curve_bounds() {
    let rows: Vec<(&str, Box<dyn Curve>, bool, bool)> = vec![
        (
            "Bounce stays in bounds",
            Box::new(Curves::BOUNCE_IN),
            false,
            false,
        ),
        (
            "Bounce stays in bounds",
            Box::new(Curves::BOUNCE_OUT),
            false,
            false,
        ),
        (
            "Bounce stays in bounds",
            Box::new(Curves::BOUNCE_IN_OUT),
            false,
            false,
        ),
        (
            "Elastic overshoots its bounds",
            Box::new(Curves::ELASTIC_IN),
            true,
            false,
        ),
        (
            "Elastic overshoots its bounds",
            Box::new(Curves::ELASTIC_OUT),
            false,
            true,
        ),
        (
            "Elastic overshoots its bounds",
            Box::new(Curves::ELASTIC_IN_OUT),
            true,
            true,
        ),
        (
            "Back overshoots its bounds",
            Box::new(Curves::EASE_IN_BACK),
            true,
            false,
        ),
        (
            "Back overshoots its bounds",
            Box::new(Curves::EASE_OUT_BACK),
            false,
            true,
        ),
        (
            "Back overshoots its bounds",
            Box::new(Curves::EASE_IN_OUT_BACK),
            true,
            true,
        ),
        (
            "Decelerate does so",
            Box::new(Curves::DECELERATE),
            false,
            false,
        ),
    ];
    for (name, curve, under, over) in rows {
        let (min, max) = estimate_bounds(curve.as_ref());
        assert_eq!(min < 0.0, under, "{name}: min {min}");
        assert_eq!(max > 1.0, over, "{name}: max {max}");
    }
    let decelerate = Curves::DECELERATE;
    let d1 = decelerate.transform(0.2) - decelerate.transform(0.0);
    let d2 = decelerate.transform(1.0) - decelerate.transform(0.8);
    assert!(d2 < d1, "Decelerate does so");
}

/// `Cubic transformInternal clamps values outside the unit interval` (flutter#171364) and `Cubic transformInternal
/// throws for NaN` (here NaN comes back: library code never panics).
#[test]
fn cubic_transform_internal() {
    assert_eq!(Curves::EASE_OUT.transform_internal(2.0), 1.0);
    assert_eq!(Curves::EASE_OUT.transform_internal(-1.0), 0.0);
    assert!(Curves::EASE_OUT.transform_internal(f32::NAN).is_nan());
}

/// `Invalid transform parameter should assert`: `t` just outside `[0, 1]` trips the debug assertion.
#[test]
#[cfg(debug_assertions)]
fn invalid_transform_parameter_should_assert() {
    let rows: Vec<(&str, Box<dyn Curve>)> = vec![
        ("SawTooth(2)", Box::new(SawTooth(2))),
        ("Interval(0, 1)", Box::new(Interval::new(0.0, 1.0))),
        ("Split(0)", Box::new(Split::new(0.0))),
        ("Threshold(0.5)", Box::new(Threshold(0.5))),
        ("ElasticInCurve", Box::new(Curves::ELASTIC_IN)),
        ("ElasticOutCurve", Box::new(Curves::ELASTIC_OUT)),
        (
            "Cubic(0.42, 0.0, 0.58, 1.0)",
            Box::new(Cubic::new(0.42, 0.0, 0.58, 1.0)),
        ),
        (
            "easeInOutCubicEmphasized",
            Box::new(Curves::EASE_IN_OUT_CUBIC_EMPHASIZED),
        ),
        ("decelerate", Box::new(Curves::DECELERATE)),
        ("bounceIn", Box::new(Curves::BOUNCE_IN)),
        ("bounceOut", Box::new(Curves::BOUNCE_OUT)),
        ("bounceInOut", Box::new(Curves::BOUNCE_IN_OUT)),
    ];
    for (name, curve) in rows {
        for t in [-0.0001, 1.0001] {
            let result = catch_unwind(AssertUnwindSafe(|| curve.transform(t)));
            assert!(result.is_err(), "{name}.transform({t}) should assert");
        }
    }
}

/// Any function is a curve, called as given; a curve plugs into GPUI's `Animation::with_easing`.
#[test]
fn functions_are_curves() {
    let rows: Vec<(&str, Box<dyn Curve>, f32, f32)> = vec![
        ("closure", Box::new(|t: f32| t * t), 0.5, 0.25),
        ("gpui::quadratic", Box::new(gpui::quadratic), 0.5, 0.25),
        (
            "gpui::bounce keeps its own end",
            Box::new(gpui::bounce(gpui::linear)),
            1.0,
            0.0,
        ),
    ];
    for (name, curve, t, expected) in rows {
        assert_eq!(curve.transform(t), expected, "{name}");
    }
    let animation = gpui::Animation::new(std::time::Duration::from_millis(1))
        .with_easing(Curves::EASE_IN.easing());
    assert_eq!((animation.easing)(0.5), 0.31640625);
}

/// Curve2D's sampler draws from Dart's seeded `Random`; values printed by `Random(seed).nextDouble()` on the Dart VM
/// (Dart 3.13.7), so the spline samples are Flutter's own.
#[test]
fn dart_random_matches_the_dart_vm() {
    let rows: [(i64, [f64; 3]); 4] = [
        (
            0,
            [0.8255140718871702, 0.8863148172405516, 0.424722653321134],
        ),
        (
            2500,
            [0.3703164326317334, 0.8697266868597527, 0.9185558876351335],
        ),
        (
            -7,
            [0.8853012195312279, 0.5087889889948356, 0.02846563593889695],
        ),
        (
            123456789,
            [0.7288926127230122, 0.8238371317105556, 0.7724482611639335],
        ),
    ];
    for (seed, expected) in rows {
        let mut random = catmull_rom::DartRandom::new(seed);
        let actual = expected.map(|_| random.next_double());
        assert_eq!(actual, expected, "Random({seed})");
    }
}

const SPLINE_POINTS: [(f64, f64); 7] = [
    (0.0, 0.0),
    (0.01, 0.25),
    (0.2, 0.25),
    (0.33, 0.25),
    (0.5, 1.0),
    (0.66, 0.75),
    (1.0, 1.0),
];

/// `CatmullRomSpline interpolates values properly` (and `... when precomputed`: one constructor here).
#[test]
fn catmull_rom_spline_interpolates_values_properly() {
    let points: Vec<_> = SPLINE_POINTS.iter().map(|&(x, y)| pt(x, y)).collect();
    let curve = CatmullRomSpline::new(&points, 0.0, Some(pt(0.0, -0.3)), Some(pt(1.3, 1.3)))
        .expect("Flutter's test spline is valid");
    let rows = [
        (0.0, 0.0, 0.0),
        (0.25, 0.0966945, 0.2626806),
        (0.5, 0.33, 0.25),
        (0.75, 0.570260, 0.883085),
        (1.0, 1.0, 1.0),
    ];
    for (t, x, y) in rows {
        let value = curve.transform(t);
        assert!(
            close(value.x, x, 1e-6) && close(value.y, y, 1e-6),
            "transform({t}) = {value:?}"
        );
    }
}

/// `CatmullRomSpline enforces contract` (and `... when precomputed`).
#[test]
fn catmull_rom_spline_enforces_contract() {
    let zero = pt(0.0, 0.0);
    let four = vec![zero; 4];
    let inf = f64::INFINITY;
    let rows: Vec<(
        &str,
        Vec<Point<f64>>,
        f64,
        Option<Point<f64>>,
        Option<Point<f64>>,
        Error,
    )> = vec![
        (
            "no points",
            vec![],
            0.0,
            None,
            None,
            Error::TooFewSplinePoints(0),
        ),
        (
            "one point",
            vec![zero],
            0.0,
            None,
            None,
            Error::TooFewSplinePoints(1),
        ),
        (
            "two points",
            vec![zero; 2],
            0.0,
            None,
            None,
            Error::TooFewSplinePoints(2),
        ),
        (
            "three points",
            vec![zero; 3],
            0.0,
            None,
            None,
            Error::TooFewSplinePoints(3),
        ),
        (
            "tension -1.0",
            four.clone(),
            -1.0,
            None,
            None,
            Error::TensionOutOfRange(-1.0),
        ),
        (
            "tension 2.0",
            four.clone(),
            2.0,
            None,
            None,
            Error::TensionOutOfRange(2.0),
        ),
        (
            "infinite x",
            vec![pt(inf, 0.0), zero, zero, zero],
            0.0,
            None,
            None,
            Error::NotFinite("control point"),
        ),
        (
            "infinite y",
            vec![pt(0.0, inf), zero, zero, zero],
            0.0,
            None,
            None,
            Error::NotFinite("control point"),
        ),
        (
            "infinite startHandle",
            four.clone(),
            0.0,
            Some(pt(0.0, inf)),
            None,
            Error::NotFinite("startHandle"),
        ),
        (
            "infinite endHandle",
            four.clone(),
            0.0,
            None,
            Some(pt(0.0, inf)),
            Error::NotFinite("endHandle"),
        ),
    ];
    for (name, points, tension, start, end, error) in rows {
        assert_eq!(
            CatmullRomSpline::new(&points, tension, start, end),
            Err(error),
            "{name}"
        );
    }
}

/// `CatmullRomCurve interpolates given points correctly` (and `... when precomputed`).
#[test]
fn catmull_rom_curve_interpolates_given_points_correctly() {
    let points = vec![pt(0.2, 0.25), pt(0.33, 0.25), pt(0.5, 1.0), pt(0.8, 0.75)];
    let curve = CatmullRomCurve::new(points, 0.0).expect("Flutter's test points are valid");
    // These values are approximations.
    let rows: [(f32, f64); 8] = [
        (0.0, 0.0),
        (0.01, 0.012874734350170863),
        (0.2, 0.24989646045277542),
        (0.33, 0.250037698527661),
        (0.5, 0.9999057323235939),
        (0.6, 0.9357294964536621),
        (0.8, 0.7500423402378034),
        (1.0, 1.0),
    ];
    for (t, expected) in rows {
        let actual = f64::from(curve.transform(t));
        assert!(
            close(actual, expected, 1e-6),
            "transform({t}) = {actual}, want {expected}"
        );
    }
}

/// `CatmullRomCurve enforces contract` (and `... when precomputed`): `validate_control_points` and `new` agree.
#[test]
fn catmull_rom_curve_enforces_contract() {
    let zero = pt(0.0, 0.0);
    let rows: Vec<(&str, Vec<Point<f64>>)> = vec![
        ("no points", vec![]),
        ("one point", vec![zero]),
        ("two zero points", vec![zero, zero]),
        (
            "Monotonically increasing in X.",
            vec![pt(0.2, 0.25), pt(0.01, 0.25)],
        ),
        (
            "X within range (0.0, 1.0).",
            vec![pt(0.2, 0.25), pt(1.01, 0.25)],
        ),
        (
            "Not multi-valued in Y at x=0.0.",
            vec![pt(0.05, 0.50), pt(0.50, 0.50), pt(0.75, 0.75)],
        ),
        (
            "Not multi-valued in Y at x=1.0.",
            vec![pt(0.25, 0.25), pt(0.50, 0.50), pt(0.95, 0.51)],
        ),
        (
            "Not multi-valued in Y in between x = 0.0 and x = 1.0.",
            vec![pt(0.5, 0.05), pt(0.5, 0.95)],
        ),
    ];
    for (name, points) in rows {
        assert!(
            CatmullRomCurve::validate_control_points(&points, 0.0).is_err(),
            "{name}: validate"
        );
        assert!(
            matches!(
                CatmullRomCurve::new(points, 0.0),
                Err(Error::InvalidControlPoints(_))
            ),
            "{name}: new"
        );
    }
}

/// tween_test.dart: (test, animatable, t, expected).
#[test]
fn tween_values() {
    let rows: Vec<(&str, Box<dyn Animatable<f32>>, f32, f32)> = vec![
        (
            "Can chain tweens",
            Box::new(Tween::new(0.30, 0.50).chain(Tween::new(0.50, 1.0))),
            0.0,
            0.40,
        ),
        ("ConstantTween", Box::new(ConstantTween(100.0)), 0.0, 100.0),
        ("ConstantTween", Box::new(ConstantTween(100.0)), 0.5, 100.0),
        ("ConstantTween", Box::new(ConstantTween(100.0)), 1.0, 100.0),
        ("CurveTween", Box::new(Curves::EASE_IN), 0.0, 0.0),
        ("CurveTween", Box::new(Curves::EASE_IN), 0.5, 0.31640625),
        ("CurveTween", Box::new(Curves::EASE_IN), 1.0, 1.0),
        (
            "tween.chain(curve)",
            Box::new(Tween::new(10.0, 20.0).chain(Curves::EASE_IN)),
            0.5,
            13.1640625,
        ),
    ];
    for (name, animatable, t, expected) in rows {
        let actual = animatable.evaluate(t);
        assert!(
            (actual - expected).abs() < 1e-6,
            "{name}: transform({t}) = {actual}, want {expected}"
        );
    }
}

/// `IntTween`, `StepTween`, `ReverseTween`: (test, lerp, t, expected).
#[test]
fn int_tween_lerp() {
    let int_tween = Tween::new(5, 9);
    let step_tween = StepTween { begin: 5, end: 9 };
    let reverse_tween = ReverseTween(Tween::new(5, 9));
    let rows: Vec<(&str, Box<dyn Fn(f32) -> i32 + '_>, f32, i32)> = vec![
        ("IntTween", Box::new(|t| int_tween.lerp(t)), 0.5, 7),
        ("IntTween", Box::new(|t| int_tween.lerp(t)), 0.7, 8),
        ("StepTween", Box::new(|t| step_tween.lerp(t)), 0.5, 7),
        ("StepTween", Box::new(|t| step_tween.lerp(t)), 0.7, 7),
        ("ReverseTween", Box::new(|t| reverse_tween.lerp(t)), 0.5, 7),
        ("ReverseTween", Box::new(|t| reverse_tween.lerp(t)), 0.7, 6),
        (
            "ReverseTween begins at the parent's end",
            Box::new(|t| reverse_tween.evaluate(t)),
            0.0,
            9,
        ),
        (
            "ReverseTween ends at the parent's begin",
            Box::new(|t| reverse_tween.evaluate(t)),
            1.0,
            5,
        ),
    ];
    for (name, lerp, t, expected) in rows {
        assert_eq!(lerp(t), expected, "{name} at {t}");
    }
}

/// `ColorTween`: Flutter's `isSameColorAs` compares channels within 0.004 (one 8-bit step).
#[test]
fn color_tween() {
    let black = rgba(0x000000ff);
    let white = rgba(0xffffffff);
    let rows = [
        (0.0, rgba(0x000000ff)),
        (0.5, rgba(0x7f7f7fff)),
        (0.7, rgba(0xb2b2b2ff)),
        (1.0, rgba(0xffffffff)),
    ];
    let same = |a: Rgba, b: Rgba| {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|d| d.abs() <= 0.004)
    };
    for (t, expected) in rows {
        let from_rgba = Tween::new(black, white).evaluate(t);
        let from_hsla = Rgba::from(ColorTween::new(black.into(), white.into()).evaluate(t));
        assert!(
            same(from_rgba, expected),
            "ColorTween (Rgba) at {t}: {from_rgba:?}"
        );
        assert!(
            same(from_hsla, expected),
            "ColorTween (Hsla) at {t}: {from_hsla:?}"
        );
    }
    // Flutter's Color.lerp clamps each channel, so an overshooting curve stays a colour.
    let over = Rgba::lerp(black, white, 1.5);
    assert!(same(over, white), "Color.lerp clamps: {over:?}");
    // Through RGB, not the hue circle: red to blue passes purple, not green.
    let mid: Rgba = Hsla::lerp(
        Hsla::from(rgba(0xff0000ff)),
        Hsla::from(rgba(0x0000ffff)),
        0.5,
    )
    .into();
    assert!(
        same(
            mid,
            Rgba {
                r: 0.5,
                g: 0.0,
                b: 0.5,
                a: 1.0
            }
        ),
        "Color.lerp in RGB: {mid:?}"
    );
}

/// `SizeTween`, `RectTween` and their GPUI siblings (Point, Edges, Corners, lengths).
#[test]
fn gpui_type_lerp() {
    assert_eq!(
        Tween::new(
            Size::<Pixels>::default(),
            Size {
                width: px(20.0),
                height: px(30.0)
            }
        )
        .lerp(0.5),
        Size {
            width: px(10.0),
            height: px(15.0)
        },
        "SizeTween"
    );
    let a = Bounds::new(
        gpoint(px(5.0), px(3.0)),
        Size {
            width: px(7.0),
            height: px(11.0),
        },
    );
    let b = Bounds::new(
        gpoint(px(8.0), px(12.0)),
        Size {
            width: px(14.0),
            height: px(18.0),
        },
    );
    assert_eq!(
        Tween::new(a, b).lerp(0.5),
        Bounds::new(
            gpoint(px(6.5), px(7.5)),
            Size {
                width: px(10.5),
                height: px(14.5)
            }
        ),
        "RectTween"
    );
    assert_eq!(
        Point::lerp(gpoint(px(0.0), px(10.0)), gpoint(px(10.0), px(10.0)), 0.25),
        gpoint(px(2.5), px(10.0))
    );
    let edges = |v: f32| Edges {
        top: px(v),
        right: px(v * 2.0),
        bottom: px(v),
        left: px(0.0),
    };
    assert_eq!(
        Edges::lerp(edges(0.0), edges(4.0), 0.5),
        edges(2.0),
        "EdgeInsets.lerp"
    );
    let corners = |v: f32| Corners {
        top_left: px(v),
        top_right: px(v),
        bottom_right: px(0.0),
        bottom_left: px(v),
    };
    assert_eq!(
        Corners::lerp(corners(0.0), corners(8.0), 0.25),
        corners(2.0),
        "BorderRadius.lerp"
    );
    let rows = [
        (
            DefiniteLength::Fraction(0.0),
            DefiniteLength::Fraction(1.0),
            0.25,
            DefiniteLength::Fraction(0.25),
        ),
        (px(0.0).into(), px(8.0).into(), 0.5, px(4.0).into()),
        (
            DefiniteLength::Fraction(0.5),
            px(8.0).into(),
            0.4,
            DefiniteLength::Fraction(0.5),
        ),
        (
            DefiniteLength::Fraction(0.5),
            px(8.0).into(),
            0.5,
            px(8.0).into(),
        ),
    ];
    for (a, b, t, expected) in rows {
        assert!(
            DefiniteLength::lerp(a, b, t) == expected,
            "DefiniteLength {a:?} → {b:?} at {t}"
        );
    }
    // lerpDouble: equal ends stay put, t = 1 lands exactly on b.
    assert_eq!(f32::lerp(0.1, 0.1, 0.3), 0.1);
    assert_eq!(f32::lerp(0.1, 0.7, 1.0), 0.7);
}

fn sequence(items: Vec<TweenSequenceItem<f32>>) -> TweenSequence<f32> {
    TweenSequence::new(items).expect("test sequences have items with positive weights")
}

/// animations_test.dart's `TweenSequence` cases: (test, sequence, [(t, expected)]).
#[test]
fn tween_sequence() {
    let rows: Vec<(&str, TweenSequence<f32>, Vec<(f32, f32)>)> = vec![
        (
            "TweenSequence",
            sequence(vec![
                TweenSequenceItem::new(Tween::new(5.0, 10.0), 4.0),
                TweenSequenceItem::new(ConstantTween(10.0), 2.0),
                TweenSequenceItem::new(Tween::new(10.0, 5.0), 4.0),
            ]),
            vec![
                (0.0, 5.0),
                (0.2, 7.5),
                (0.4, 10.0),
                (0.6, 10.0),
                (0.8, 7.5),
                (1.0, 5.0),
            ],
        ),
        (
            "TweenSequence with curves",
            sequence(vec![
                TweenSequenceItem::new(
                    Tween::new(5.0, 10.0).chain(Interval {
                        begin: 0.5,
                        end: 1.0,
                        curve: Curves::LINEAR,
                    }),
                    4.0,
                ),
                // linear is a no-op
                TweenSequenceItem::new(ConstantTween(10.0).chain(Curves::LINEAR), 2.0),
                TweenSequenceItem::new(Tween::new(10.0, 5.0).chain(Interval::new(0.0, 0.5)), 4.0),
            ]),
            vec![
                (0.0, 5.0),
                (0.2, 5.0),
                (0.4, 10.0),
                (0.6, 10.0),
                (0.8, 5.0),
                (1.0, 5.0),
            ],
        ),
        (
            "TweenSequence, one tween",
            sequence(vec![TweenSequenceItem::new(Tween::new(5.0, 10.0), 1.0)]),
            vec![(0.0, 5.0), (0.5, 7.5), (1.0, 10.0)],
        ),
    ];
    for (name, sequence, values) in rows {
        for (t, expected) in values {
            let actual = sequence.evaluate(t);
            assert!(
                (actual - expected).abs() < 1e-5,
                "{name}: transform({t}) = {actual}, want {expected}"
            );
        }
    }
    // FlippedTweenSequence (no Flutter test): 1 - sequence(1 - t).
    let flipped = FlippedTweenSequence(sequence(vec![
        TweenSequenceItem::new(Tween::new(0.0, 0.5), 1.0),
        TweenSequenceItem::new(Tween::new(0.5, 1.0), 3.0),
    ]));
    for (t, expected) in [(0.0, 0.0), (0.5, 1.0 / 3.0), (0.9, 0.8), (1.0, 1.0)] {
        let actual = flipped.evaluate(t);
        assert!(
            (actual - expected).abs() < 1e-5,
            "FlippedTweenSequence: transform({t}) = {actual}"
        );
    }
}

/// TweenSequence's asserts become errors: (case, items, error).
#[test]
fn tween_sequence_contract() {
    let rows: Vec<(&str, Vec<TweenSequenceItem<f32>>, Error)> = vec![
        ("no items", vec![], Error::EmptyTweenSequence),
        (
            "zero weight",
            vec![TweenSequenceItem::new(Tween::new(0.0, 1.0), 0.0)],
            Error::NonPositiveWeight(0.0),
        ),
        (
            "negative weight",
            vec![
                TweenSequenceItem::new(Tween::new(0.0, 1.0), 1.0),
                TweenSequenceItem::new(ConstantTween(1.0), -1.0),
            ],
            Error::NonPositiveWeight(-1.0),
        ),
    ];
    for (name, items, error) in rows {
        assert_eq!(TweenSequence::new(items).err(), Some(error), "{name}");
    }
}

/// `Tween<BackdropMaterial>` (the owner's glass shader's `arrive`, as a tween): every field moves with `t`, the ends
/// are exact, a field equal at both ends stays put, the tint lerps as a colour. (name, from, t, the material expected)
#[test]
fn backdrop_material_tween() {
    use gpui::{BackdropMaterial, hsla};
    let from = BackdropMaterial::glass()
        .bezel(22.)
        .depth(36.)
        .frost(0.)
        .shine(0.3);
    let to = BackdropMaterial::glass();
    let dark = BackdropMaterial::glass().tint(hsla(0., 0., 0., 1.));
    let rows = [
        ("begin", from, 0.0, from),
        ("end", from, 1.0, to),
        (
            "half way",
            from,
            0.5,
            BackdropMaterial::glass()
                .bezel(11.)
                .depth(23.)
                .frost(9.)
                .shine(0.6),
        ),
        (
            "the tint half way from black to white",
            dark,
            0.5,
            BackdropMaterial::glass().tint(hsla(0., 0., 0.5, 1.)),
        ),
        (
            "a press glow half faded (patch 0158's fields lerp too)",
            BackdropMaterial::glass().glow(1.).morph(0.),
            0.5,
            BackdropMaterial::glass().glow(0.5).morph(0.5),
        ),
    ];
    for (name, from, t, expected) in rows {
        let got = Tween::new(from, to).evaluate(t);
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(
            close(got.bezel, expected.bezel)
                && close(got.depth, expected.depth)
                && close(got.frost, expected.frost)
                && close(got.shine, expected.shine)
                && got.milk == expected.milk
                && close(got.glow, expected.glow)
                && close(got.morph, expected.morph)
                && close(got.tint.l, expected.tint.l),
            "{name}: {got:?}"
        );
    }
}

#[test]
fn cubic_non_finite_control_points_do_not_hang() {
    for curve in [
        Cubic::new(f32::NAN, 0., 0., 1.),
        Cubic::new(0., f32::INFINITY, 0., 1.),
        Cubic::new(0., 0., f32::NEG_INFINITY, 1.),
    ] {
        assert!(curve.transform(0.5).is_nan(), "{curve:?}");
    }
}
