// Ported from flutter/flutter packages/flutter/lib/src/animation/tween.dart and tween_sequence.dart
// @ 3.50.1 (ae9b586f34).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Flutter's `Tween<T>` multiplies `dynamic` values and needs a subclass per type (`ColorTween`, `RectTween`,
// `SizeTween`, `IntTween`); here one `Tween<T: Lerp>` covers them all, and a type that cannot lerp is a compile
// error instead of Flutter's runtime `FlutterError`. Every `Curve` is an `Animatable<f32>` with Flutter's
// `CurveTween` rule, so `tween.chain(Curves::EASE)` reads as Flutter's `tween.chain(CurveTween(curve: ...))`.

use super::{Curve, Lerp};
use crate::Error;
use gpui::Hsla;

/// Maps a parameter `t` (usually an animation's value in `[0, 1]`) to a value (Flutter's `Animatable`).
pub trait Animatable<T> {
    /// The value at `t` (Flutter's `transform`, and `evaluate(animation)` with the animation's value). Named
    /// `evaluate` so it never clashes with `Curve::transform` on a curve, which is both.
    fn evaluate(&self, t: f32) -> T;

    /// Runs `parent` first and feeds its value to this one: `tween.chain(Curves::EASE)`.
    fn chain<P: Animatable<f32>>(self, parent: P) -> Chained<P, Self>
    where
        Self: Sized,
    {
        Chained {
            parent,
            evaluatable: self,
        }
    }
}

/// Every curve is an animatable `f32` (Flutter's `CurveTween`): exact at 0.0 and 1.0, the curve in between.
impl<C: Curve> Animatable<f32> for C {
    fn evaluate(&self, t: f32) -> f32 {
        if t == 0.0 || t == 1.0 {
            debug_assert!(self.transform(t).round() == t);
            return t;
        }
        self.transform(t)
    }
}

/// An animatable made from a function of `t` (Flutter's `Animatable.fromCallback`).
#[derive(Debug, Clone, Copy)]
pub struct FromCallback<F>(pub F);

impl<T, F: Fn(f32) -> T> Animatable<T> for FromCallback<F> {
    fn evaluate(&self, t: f32) -> T {
        (self.0)(t)
    }
}

/// `evaluatable` run on `parent`'s value; made by `Animatable::chain`.
#[derive(Debug, Clone, Copy)]
pub struct Chained<P, E> {
    parent: P,
    evaluatable: E,
}

impl<T, P: Animatable<f32>, E: Animatable<T>> Animatable<T> for Chained<P, E> {
    fn evaluate(&self, t: f32) -> T {
        self.evaluatable.evaluate(self.parent.evaluate(t))
    }
}

/// A linear interpolation between `begin` and `end` (Flutter's `Tween`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween<T> {
    /// The value at `t = 0.0`.
    pub begin: T,
    /// The value at `t = 1.0`.
    pub end: T,
}

impl<T: Lerp + Clone> Tween<T> {
    /// A tween from `begin` to `end`.
    pub const fn new(begin: T, end: T) -> Self {
        Self { begin, end }
    }

    /// The value `t` of the way from `begin` to `end`, with no endpoint shortcut (Flutter's `Tween.lerp`).
    pub fn lerp(&self, t: f32) -> T {
        T::lerp(self.begin.clone(), self.end.clone(), t)
    }
}

impl<T: Lerp + Clone> Animatable<T> for Tween<T> {
    fn evaluate(&self, t: f32) -> T {
        if t == 0.0 {
            return self.begin.clone();
        }
        if t == 1.0 {
            return self.end.clone();
        }
        self.lerp(t)
    }
}

/// A tween between two colours in RGB space (Flutter's `ColorTween`; `Tween<Rgba>` works the same way).
pub type ColorTween = Tween<Hsla>;

/// A tween run backwards: begins at `parent.end`, ends at `parent.begin` (Flutter's `ReverseTween`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverseTween<T>(pub Tween<T>);

impl<T: Lerp + Clone> ReverseTween<T> {
    /// The parent's value at `1 - t`.
    pub fn lerp(&self, t: f32) -> T {
        self.0.lerp(1.0 - t)
    }
}

impl<T: Lerp + Clone> Animatable<T> for ReverseTween<T> {
    fn evaluate(&self, t: f32) -> T {
        if t == 0.0 {
            return self.0.end.clone();
        }
        if t == 1.0 {
            return self.0.begin.clone();
        }
        self.lerp(t)
    }
}

/// An integer tween that rounds down (Flutter's `StepTween`); `Tween<i32>` rounds to nearest (`IntTween`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepTween {
    /// The value at `t = 0.0`.
    pub begin: i32,
    /// The value at `t = 1.0`.
    pub end: i32,
}

impl StepTween {
    /// The value `t` of the way from `begin` to `end`, rounded down.
    pub fn lerp(&self, t: f32) -> i32 {
        (self.begin as f32 + (self.end - self.begin) as f32 * t).floor() as i32
    }
}

impl Animatable<i32> for StepTween {
    fn evaluate(&self, t: f32) -> i32 {
        if t == 0.0 {
            return self.begin;
        }
        if t == 1.0 {
            return self.end;
        }
        self.lerp(t)
    }
}

/// The same value for every `t` (Flutter's `ConstantTween`); the value need not lerp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstantTween<T>(pub T);

impl<T: Clone> Animatable<T> for ConstantTween<T> {
    fn evaluate(&self, _t: f32) -> T {
        self.0.clone()
    }
}

/// One step of a `TweenSequence`: an animatable and its share of the sequence's duration.
pub struct TweenSequenceItem<T> {
    /// The animatable run over this item's interval.
    pub tween: Box<dyn Animatable<T>>,
    /// This item's share of the duration, relative to the other items' weights; must be positive.
    pub weight: f32,
}

impl<T> TweenSequenceItem<T> {
    /// An item running `tween` for `weight` parts of the sequence.
    pub fn new(tween: impl Animatable<T> + 'static, weight: f32) -> Self {
        Self {
            tween: Box::new(tween),
            weight,
        }
    }
}

/// Animatables run one after another, each over an interval proportional to its weight (Flutter's
/// `TweenSequence`).
pub struct TweenSequence<T> {
    items: Vec<TweenSequenceItem<T>>,
    // Each item's `start..end` within `[0, 1]`; the last ends at exactly 1.0.
    intervals: Vec<(f32, f32)>,
}

impl<T> TweenSequence<T> {
    /// A sequence of `items`; fails when it is empty or a weight is not positive (Flutter asserts both).
    pub fn new(items: Vec<TweenSequenceItem<T>>) -> Result<Self, Error> {
        if items.is_empty() {
            return Err(Error::EmptyTweenSequence);
        }
        if let Some(item) = items
            .iter()
            .find(|item| !item.weight.is_finite() || item.weight <= 0.0)
        {
            return Err(Error::NonPositiveWeight(item.weight));
        }
        // Summed in f64: finite weights like [1e38, 1e38] overflow an f32 total to
        // infinity, collapsing every interval but the last to (0, 0).
        let total_weight: f64 = items.iter().map(|item| f64::from(item.weight)).sum();
        if !total_weight.is_finite() {
            return Err(Error::NonPositiveWeight(f32::INFINITY));
        }
        let mut start = 0.0;
        let intervals = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let end = if i == items.len() - 1 {
                    1.0
                } else {
                    start + (f64::from(item.weight) / total_weight) as f32
                };
                let interval = (start, end);
                start = end;
                interval
            })
            .collect();
        Ok(Self { items, intervals })
    }

    fn evaluate_at(&self, t: f32, index: usize) -> T {
        let (start, end) = self.intervals[index];
        self.items[index]
            .tween
            .evaluate((t - start) / (end - start))
    }
}

impl<T> Animatable<T> for TweenSequence<T> {
    fn evaluate(&self, t: f32) -> T {
        debug_assert!((0.0..=1.0).contains(&t));
        let last = self.items.len() - 1;
        if t == 1.0 {
            return self.evaluate_at(t, last);
        }
        // Flutter throws if no interval holds `t` (only reachable for `t` outside [0, 1]); the nearest end item runs.
        let index = self
            .intervals
            .iter()
            .position(|&(start, end)| t >= start && t < end);
        self.evaluate_at(t, index.unwrap_or(if t < 0.0 { 0 } else { last }))
    }
}

/// A `TweenSequence<f32>` run backwards and upside down: `1 - sequence(1 - t)` (Flutter's `FlippedTweenSequence`).
pub struct FlippedTweenSequence(pub TweenSequence<f32>);

impl Animatable<f32> for FlippedTweenSequence {
    fn evaluate(&self, t: f32) -> f32 {
        1.0 - self.0.evaluate(1.0 - t)
    }
}
