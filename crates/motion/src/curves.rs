// Ported from flutter/flutter packages/flutter/lib/src/animation/curves.dart @ 3.50.1 (ae9b586f34).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Flutter's curve classes become small structs and enums implementing one `Curve` trait; its private singletons
// (`_Linear`, `_DecelerateCurve`, `_Bounce*Curve`) become unit structs and the `Bounce` enum, the three elastic
// classes one `Elastic` struct with a `Direction`. Math, constants and endpoint rules are Flutter's. Parametric
// values are `f32`, as GPUI's easing functions take, except `Curve2D` (Catmull-Rom), which keeps Flutter's `f64`.
// See docs/motion-curves.md.

mod catmull_rom;
mod lerp;
mod tween;

pub use catmull_rom::{CatmullRomCurve, CatmullRomSpline, Curve2D, Curve2DSample};
pub use lerp::Lerp;
pub use tween::{
    Animatable, Chained, ColorTween, ConstantTween, FlippedTweenSequence, FromCallback,
    ReverseTween, StepTween, Tween, TweenSequence, TweenSequenceItem,
};

use gpui::Point;
use std::{f32::consts::PI, rc::Rc};

/// An easing curve: maps a unit interval to a unit interval (Flutter's `Curve`).
///
/// Implement `transform_internal`; `transform` adds Flutter's rules: `t == 0.0` and `t == 1.0` come back exactly,
/// and `t` outside `[0, 1]` is a bug (debug assertion). Any `Fn(f32) -> f32` is a curve too, called as given
/// (no endpoint rule), so GPUI's easing functions (`gpui::ease_in_out`, …) are curves already.
pub trait Curve {
    /// The curve's value at `t`, for `0 < t < 1` (Flutter's `transformInternal`).
    fn transform_internal(&self, t: f32) -> f32;

    /// The curve's value at `t` in `[0, 1]`; exact at both ends.
    fn transform(&self, t: f32) -> f32 {
        if t == 0.0 || t == 1.0 {
            return t;
        }
        debug_assert!(
            (0.0..=1.0).contains(&t),
            "parametric value {t} is outside of [0, 1] range."
        );
        self.transform_internal(t)
    }

    /// This curve run backwards and upside down (Flutter's `Curve.flipped`).
    fn flipped(self) -> FlippedCurve<Self>
    where
        Self: Sized,
    {
        FlippedCurve(self)
    }

    /// This curve as a GPUI easing function: `Animation::new(d).with_easing(Curves::EASE.easing())`.
    fn easing(self) -> impl Fn(f32) -> f32 + 'static
    where
        Self: Sized + 'static,
    {
        move |t| self.transform(t)
    }
}

/// Any function is a curve, used as it is: GPUI's easing functions, closures, `fn` items.
impl<F: Fn(f32) -> f32> Curve for F {
    fn transform_internal(&self, t: f32) -> f32 {
        self(t)
    }

    fn transform(&self, t: f32) -> f32 {
        self(t)
    }
}

/// A shared curve is the curve it shares (`Rc<dyn Curve>` in a chain row or a `Timing`), with its own endpoint rule.
impl<C: Curve + ?Sized> Curve for Rc<C> {
    fn transform_internal(&self, t: f32) -> f32 {
        (**self).transform_internal(t)
    }

    fn transform(&self, t: f32) -> f32 {
        (**self).transform(t)
    }
}

/// Which end of the unit interval a bounce or elastic curve moves at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Starts with the effect and ends calm.
    In,
    /// Starts calm and ends with the effect.
    Out,
    /// The effect at both ends.
    InOut,
}

/// The identity curve (Flutter's `Curves.linear`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linear;

impl Curve for Linear {
    fn transform_internal(&self, t: f32) -> f32 {
        t
    }
}

/// A sawtooth curve that repeats `count` times over the unit interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SawTooth(pub u32);

impl Curve for SawTooth {
    fn transform_internal(&self, t: f32) -> f32 {
        let t = t * self.0 as f32;
        t - t.trunc()
    }
}

/// A curve that is 0.0 until `begin`, then `curve` from 0.0 at `begin` to 1.0 at `end`, then 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval<C = Linear> {
    /// Where the curve starts, in `[0, 1]`.
    pub begin: f32,
    /// Where the curve ends, in `[begin, 1]`.
    pub end: f32,
    /// The curve run between `begin` and `end`.
    pub curve: C,
}

impl Interval {
    /// A linear interval (Flutter's default curve).
    pub const fn new(begin: f32, end: f32) -> Self {
        Self {
            begin,
            end,
            curve: Linear,
        }
    }
}

impl<C: Curve> Curve for Interval<C> {
    fn transform_internal(&self, t: f32) -> f32 {
        debug_assert!(self.begin >= 0.0);
        debug_assert!(self.begin <= 1.0);
        debug_assert!(self.end >= 0.0);
        debug_assert!(self.end <= 1.0);
        debug_assert!(self.end >= self.begin);
        if self.end <= self.begin {
            // A zero-width interval is a step at its point; dividing by zero would make it NaN (or panic at t == begin).
            return if t < self.begin { 0.0 } else { 1.0 };
        }
        let t = ((t - self.begin) / (self.end - self.begin)).clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        self.curve.transform(t)
    }
}

/// A curve that runs `begin_curve` up to `split` and `end_curve` after it, continuous at `split`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split<B = Linear, E = Cubic> {
    /// Where the curves meet, in `[0, 1]`.
    pub split: f32,
    /// The curve before `split`.
    pub begin_curve: B,
    /// The curve after `split`.
    pub end_curve: E,
}

impl Split {
    /// Flutter's defaults: linear, then `Curves::EASE_OUT_CUBIC`.
    pub const fn new(split: f32) -> Self {
        Self {
            split,
            begin_curve: Linear,
            end_curve: Curves::EASE_OUT_CUBIC,
        }
    }
}

impl<B: Curve, E: Curve> Curve for Split<B, E> {
    fn transform_internal(&self, t: f32) -> f32 {
        debug_assert!(self.split >= 0.0 && self.split <= 1.0);
        let split = self.split;
        if t == split {
            return split;
        }
        if t < split {
            let curve_progress = t / split;
            let transformed = self.begin_curve.transform(curve_progress);
            f32::lerp(0.0, split, transformed)
        } else {
            let curve_progress = (t - split) / (1.0 - split);
            let transformed = self.end_curve.transform(curve_progress);
            f32::lerp(split, 1.0, transformed)
        }
    }
}

/// A step: 0.0 before `threshold`, 1.0 from it on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threshold(pub f32);

impl Curve for Threshold {
    fn transform_internal(&self, t: f32) -> f32 {
        debug_assert!(self.0 >= 0.0);
        debug_assert!(self.0 <= 1.0);
        if t < self.0 { 0.0 } else { 1.0 }
    }
}

/// A cubic Bézier through (0, 0), (a, b), (c, d) and (1, 1), as CSS `cubic-bezier(a, b, c, d)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cubic {
    /// The x of the first control point.
    pub a: f32,
    /// The y of the first control point.
    pub b: f32,
    /// The x of the second control point.
    pub c: f32,
    /// The y of the second control point.
    pub d: f32,
}

impl Cubic {
    const CUBIC_ERROR_BOUND: f32 = 0.001;

    /// A cubic with control points (a, b) and (c, d).
    pub const fn new(a: f32, b: f32, c: f32, d: f32) -> Self {
        Self { a, b, c, d }
    }

    fn evaluate_cubic(a: f32, b: f32, m: f32) -> f32 {
        3.0 * a * (1.0 - m) * (1.0 - m) * m + 3.0 * b * (1.0 - m) * m * m + m * m * m
    }
}

impl Curve for Cubic {
    fn transform_internal(&self, t: f32) -> f32 {
        // Flutter throws ArgumentError for NaN; library code here never panics, so NaN comes back as NaN
        // (the bisection below would never end on it).
        if t.is_nan() {
            return t;
        }
        // A non-finite control point makes every estimate non-finite, so no bisection
        // step ever narrows toward `t`: the loop below would never end.
        if !(self.a.is_finite() && self.b.is_finite() && self.c.is_finite() && self.d.is_finite()) {
            return f32::NAN;
        }
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let mut start = 0.0;
        let mut end = 1.0;
        // Bounded: 64 halvings of [0, 1] is far past f32 resolution at the error bound.
        for _ in 0..64 {
            let midpoint = (start + end) / 2.0;
            let estimate = Self::evaluate_cubic(self.a, self.c, midpoint);
            if (t - estimate).abs() < Self::CUBIC_ERROR_BOUND {
                return Self::evaluate_cubic(self.b, self.d, midpoint);
            }
            if estimate < t {
                start = midpoint;
            } else {
                end = midpoint;
            }
        }
        Self::evaluate_cubic(self.b, self.d, (start + end) / 2.0)
    }
}

/// Two cubic Béziers joined at `midpoint`: (0, 0), a1, b1, midpoint, then midpoint, a2, b2, (1, 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreePointCubic {
    /// The first curve's first control point.
    pub a1: Point<f32>,
    /// The first curve's second control point.
    pub b1: Point<f32>,
    /// Where the two curves meet.
    pub midpoint: Point<f32>,
    /// The second curve's first control point.
    pub a2: Point<f32>,
    /// The second curve's second control point.
    pub b2: Point<f32>,
}

impl Curve for ThreePointCubic {
    fn transform_internal(&self, t: f32) -> f32 {
        let (a1, b1, midpoint, a2, b2) = (self.a1, self.b1, self.midpoint, self.a2, self.b2);
        let first_curve = t < midpoint.x;
        let scale_x = if first_curve {
            midpoint.x
        } else {
            1.0 - midpoint.x
        };
        let scale_y = if first_curve {
            midpoint.y
        } else {
            1.0 - midpoint.y
        };
        let scaled_t = (t - if first_curve { 0.0 } else { midpoint.x }) / scale_x;
        if first_curve {
            Cubic::new(
                a1.x / scale_x,
                a1.y / scale_y,
                b1.x / scale_x,
                b1.y / scale_y,
            )
            .transform(scaled_t)
                * scale_y
        } else {
            Cubic::new(
                (a2.x - midpoint.x) / scale_x,
                (a2.y - midpoint.y) / scale_y,
                (b2.x - midpoint.x) / scale_x,
                (b2.y - midpoint.y) / scale_y,
            )
            .transform(scaled_t)
                * scale_y
                + midpoint.y
        }
    }
}

/// A curve run backwards and upside down: `1 - curve(1 - t)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlippedCurve<C>(pub C);

impl<C: Curve> Curve for FlippedCurve<C> {
    fn transform_internal(&self, t: f32) -> f32 {
        1.0 - self.0.transform(1.0 - t)
    }
}

/// A curve that starts fast and slows to the end (Flutter's `Curves.decelerate`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decelerate;

impl Curve for Decelerate {
    fn transform_internal(&self, t: f32) -> f32 {
        // Intended to match the behavior of:
        // https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/view/animation/DecelerateInterpolator.java
        // ...as of December 2016.
        let t = 1.0 - t;
        1.0 - t * t
    }
}

// BOUNCE CURVES

fn bounce(t: f32) -> f32 {
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        let t = t - 1.5 / 2.75;
        7.5625 * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        let t = t - 2.25 / 2.75;
        7.5625 * t * t + 0.9375
    } else {
        let t = t - 2.625 / 2.75;
        7.5625 * t * t + 0.984375
    }
}

/// A bouncing curve (Flutter's `Curves.bounceIn`, `bounceOut`, `bounceInOut`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounce(pub Direction);

impl Curve for Bounce {
    fn transform_internal(&self, t: f32) -> f32 {
        match self.0 {
            Direction::In => 1.0 - bounce(1.0 - t),
            Direction::Out => bounce(t),
            Direction::InOut if t < 0.5 => (1.0 - bounce(1.0 - t * 2.0)) * 0.5,
            Direction::InOut => bounce(t * 2.0 - 1.0) * 0.5 + 0.5,
        }
    }
}

// ELASTIC CURVES

/// An oscillating curve that overshoots its bounds (Flutter's `ElasticInCurve`, `ElasticOutCurve`,
/// `ElasticInOutCurve`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elastic {
    /// Which end oscillates.
    pub direction: Direction,
    /// The duration of one oscillation; Flutter's default is 0.4.
    pub period: f32,
}

impl Curve for Elastic {
    fn transform_internal(&self, t: f32) -> f32 {
        let period = self.period;
        let s = period / 4.0;
        match self.direction {
            Direction::In => {
                let t = t - 1.0;
                -(2.0f32.powf(10.0 * t)) * ((t - s) * (PI * 2.0) / period).sin()
            }
            Direction::Out => 2.0f32.powf(-10.0 * t) * ((t - s) * (PI * 2.0) / period).sin() + 1.0,
            Direction::InOut => {
                let t = 2.0 * t - 1.0;
                if t < 0.0 {
                    -0.5 * 2.0f32.powf(10.0 * t) * ((t - s) * (PI * 2.0) / period).sin()
                } else {
                    2.0f32.powf(-10.0 * t) * ((t - s) * (PI * 2.0) / period).sin() * 0.5 + 1.0
                }
            }
        }
    }
}

// PREDEFINED CURVES

/// Flutter's predefined curves (`Curves.*`), as constants. See Flutter's `Curves` docs for their plots.
pub struct Curves;

const fn point(x: f32, y: f32) -> Point<f32> {
    Point { x, y }
}

const fn elastic(direction: Direction) -> Elastic {
    Elastic {
        direction,
        period: 0.4,
    }
}

// To add a curve: one constant, named as Flutter's in SCREAMING_SNAKE_CASE.
impl Curves {
    /// The identity curve.
    pub const LINEAR: Linear = Linear;
    /// A curve where the rate of change starts out quickly and then decelerates.
    pub const DECELERATE: Decelerate = Decelerate;
    /// A curve that is very steep and linear at the beginning, then slows down.
    pub const FAST_LINEAR_TO_SLOW_EASE_IN: Cubic = Cubic::new(0.18, 1.0, 0.04, 1.0);
    /// A curve that starts quickly and eases into its final position.
    pub const FAST_EASE_IN_TO_SLOW_EASE_OUT: ThreePointCubic = ThreePointCubic {
        a1: point(0.056, 0.024),
        b1: point(0.108, 0.3085),
        midpoint: point(0.198, 0.541),
        a2: point(0.3655, 1.0),
        b2: point(0.5465, 0.989),
    };
    /// A cubic animation curve that speeds up quickly and ends slowly.
    pub const EASE: Cubic = Cubic::new(0.25, 0.1, 0.25, 1.0);
    /// A cubic animation curve that starts slowly and ends quickly.
    pub const EASE_IN: Cubic = Cubic::new(0.42, 0.0, 1.0, 1.0);
    /// A cubic animation curve that starts slowly and ends linearly.
    pub const EASE_IN_TO_LINEAR: Cubic = Cubic::new(0.67, 0.03, 0.65, 0.09);
    /// A cubic easing in based on a sine wave.
    pub const EASE_IN_SINE: Cubic = Cubic::new(0.47, 0.0, 0.745, 0.715);
    /// A cubic easing in based on a quadratic.
    pub const EASE_IN_QUAD: Cubic = Cubic::new(0.55, 0.085, 0.68, 0.53);
    /// A cubic easing in based on a cubic.
    pub const EASE_IN_CUBIC: Cubic = Cubic::new(0.55, 0.055, 0.675, 0.19);
    /// A cubic easing in based on a quartic.
    pub const EASE_IN_QUART: Cubic = Cubic::new(0.895, 0.03, 0.685, 0.22);
    /// A cubic easing in based on a quintic.
    pub const EASE_IN_QUINT: Cubic = Cubic::new(0.755, 0.05, 0.855, 0.06);
    /// A cubic easing in based on an exponential.
    pub const EASE_IN_EXPO: Cubic = Cubic::new(0.95, 0.05, 0.795, 0.035);
    /// A cubic easing in based on a circle.
    pub const EASE_IN_CIRC: Cubic = Cubic::new(0.6, 0.04, 0.98, 0.335);
    /// A cubic easing in that first backs away, then overshoots below zero.
    pub const EASE_IN_BACK: Cubic = Cubic::new(0.6, -0.28, 0.735, 0.045);
    /// A cubic animation curve that starts quickly and ends slowly.
    pub const EASE_OUT: Cubic = Cubic::new(0.0, 0.0, 0.58, 1.0);
    /// A cubic animation curve that starts linearly and ends slowly.
    pub const LINEAR_TO_EASE_OUT: Cubic = Cubic::new(0.35, 0.91, 0.33, 0.97);
    /// A cubic easing out based on a sine wave.
    pub const EASE_OUT_SINE: Cubic = Cubic::new(0.39, 0.575, 0.565, 1.0);
    /// A cubic easing out based on a quadratic.
    pub const EASE_OUT_QUAD: Cubic = Cubic::new(0.25, 0.46, 0.45, 0.94);
    /// A cubic easing out based on a cubic.
    pub const EASE_OUT_CUBIC: Cubic = Cubic::new(0.215, 0.61, 0.355, 1.0);
    /// A cubic easing out based on a quartic.
    pub const EASE_OUT_QUART: Cubic = Cubic::new(0.165, 0.84, 0.44, 1.0);
    /// A cubic easing out based on a quintic.
    pub const EASE_OUT_QUINT: Cubic = Cubic::new(0.23, 1.0, 0.32, 1.0);
    /// A cubic easing out based on an exponential.
    pub const EASE_OUT_EXPO: Cubic = Cubic::new(0.19, 1.0, 0.22, 1.0);
    /// A cubic easing out based on a circle.
    pub const EASE_OUT_CIRC: Cubic = Cubic::new(0.075, 0.82, 0.165, 1.0);
    /// A cubic easing out that overshoots above one, then settles.
    pub const EASE_OUT_BACK: Cubic = Cubic::new(0.175, 0.885, 0.32, 1.275);
    /// A cubic animation curve that starts slowly, speeds up, and then ends slowly.
    pub const EASE_IN_OUT: Cubic = Cubic::new(0.42, 0.0, 0.58, 1.0);
    /// A cubic ease in and out based on a sine wave.
    pub const EASE_IN_OUT_SINE: Cubic = Cubic::new(0.445, 0.05, 0.55, 0.95);
    /// A cubic ease in and out based on a quadratic.
    pub const EASE_IN_OUT_QUAD: Cubic = Cubic::new(0.455, 0.03, 0.515, 0.955);
    /// A cubic ease in and out based on a cubic.
    pub const EASE_IN_OUT_CUBIC: Cubic = Cubic::new(0.645, 0.045, 0.355, 1.0);
    /// Material's emphasized easing: a fast start, a slow end, made of two cubics.
    pub const EASE_IN_OUT_CUBIC_EMPHASIZED: ThreePointCubic = ThreePointCubic {
        a1: point(0.05, 0.0),
        b1: point(0.133333, 0.06),
        midpoint: point(0.166666, 0.4),
        a2: point(0.208333, 0.82),
        b2: point(0.25, 1.0),
    };
    /// A cubic ease in and out based on a quartic.
    pub const EASE_IN_OUT_QUART: Cubic = Cubic::new(0.77, 0.0, 0.175, 1.0);
    /// A cubic ease in and out based on a quintic.
    pub const EASE_IN_OUT_QUINT: Cubic = Cubic::new(0.86, 0.0, 0.07, 1.0);
    /// A cubic ease in and out based on an exponential; jumps at its midpoint.
    pub const EASE_IN_OUT_EXPO: Cubic = Cubic::new(1.0, 0.0, 0.0, 1.0);
    /// A cubic ease in and out based on a circle.
    pub const EASE_IN_OUT_CIRC: Cubic = Cubic::new(0.785, 0.135, 0.15, 0.86);
    /// A cubic ease in and out that backs away and overshoots at both ends.
    pub const EASE_IN_OUT_BACK: Cubic = Cubic::new(0.68, -0.55, 0.265, 1.55);
    /// Material's standard curve: starts quickly, ends slowly.
    pub const FAST_OUT_SLOW_IN: Cubic = Cubic::new(0.4, 0.0, 0.2, 1.0);
    /// A cubic curve that starts quickly, slows in the middle, then speeds up again.
    pub const SLOW_MIDDLE: Cubic = Cubic::new(0.15, 0.85, 0.85, 0.15);
    /// An oscillating curve that grows in magnitude.
    pub const BOUNCE_IN: Bounce = Bounce(Direction::In);
    /// An oscillating curve that first grows and then shrinks in magnitude.
    pub const BOUNCE_OUT: Bounce = Bounce(Direction::Out);
    /// An oscillating curve that first grows and then shrinks in magnitude, at both ends.
    pub const BOUNCE_IN_OUT: Bounce = Bounce(Direction::InOut);
    /// An oscillating curve that grows in magnitude while overshooting its bounds.
    pub const ELASTIC_IN: Elastic = elastic(Direction::In);
    /// An oscillating curve that shrinks in magnitude while overshooting its bounds.
    pub const ELASTIC_OUT: Elastic = elastic(Direction::Out);
    /// An oscillating curve that grows and then shrinks in magnitude while overshooting its bounds.
    pub const ELASTIC_IN_OUT: Elastic = elastic(Direction::InOut);
}

#[cfg(test)]
mod tests;
