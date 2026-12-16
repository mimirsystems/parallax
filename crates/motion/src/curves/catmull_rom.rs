// Ported from flutter/flutter packages/flutter/lib/src/animation/curves.dart (`Curve2D`, `Curve2DSample`,
// `CatmullRomSpline`, `CatmullRomCurve`) @ 3.50.1 (ae9b586f34).
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// `DartRandom` is ported from dart-lang/sdk sdk/lib/_internal/vm/lib/math_patch.dart (`Random`, `_Random`)
// @ fa8c1270c374c1346931583a17c3b7f278d3822d (the Dart SDK of Flutter 3.50.1), so `generate_samples` picks Flutter's
// exact sample points. Copyright 2012, the Dart project authors. BSD-3-Clause, see third_party/dart/LICENSE.
//
// Flutter computes a spline's segments (and a curve's samples) lazily unless built with `.precompute`; here they
// are always computed when built, so a bad input is an error from `new`, not an assertion at first use.

use super::Curve;
use crate::Error;
use gpui::Point;

/// A 2D curve over a parameter `t` in `[0, 1]` (Flutter's `Curve2D`), in `f64` as Flutter's.
pub trait Curve2D {
    /// The point at `t`, for `t` in `[0, 1]` (Flutter's `transformInternal`).
    fn transform_internal(&self, t: f64) -> Point<f64>;

    /// The point at `t` in `[0, 1]` (outside it is a bug: debug assertion).
    fn transform(&self, t: f64) -> Point<f64> {
        debug_assert!(
            (0.0..=1.0).contains(&t),
            "parametric value {t} is outside of [0, 1] range."
        );
        self.transform_internal(t)
    }

    /// The seed for `generate_samples`' subdivision points.
    fn sampling_seed(&self) -> i64 {
        0
    }

    /// Samples dense where the curve bends, sparse where it is flat, from `start` to `end`.
    fn generate_samples(&self, start: f64, end: f64, tolerance: f64) -> Vec<Curve2DSample> {
        // The sampling algorithm is:
        // 1. Evaluate the area of the triangle (a proxy for the "flatness" of the
        //    curve) formed by two points and a test point.
        // 2. If the area of the triangle is small enough (below tolerance), then
        //    the two points form the final segment.
        // 3. If the area is still too large, divide the interval into two parts
        //    using a random subdivision point to avoid aliasing.
        // 4. Recursively sample the two parts.
        //
        // This algorithm concentrates samples in areas of high curvature.
        debug_assert!(end > start);
        // A tolerance of 0, negative or NaN never satisfies the stop below and the
        // recursion would run until the stack gives out: floor it (NaN.max is the floor).
        let tolerance = tolerance.max(1e-12);
        // We want to pick a random seed that will keep the result stable if
        // evaluated again, so we use the first non-generated control point.
        let mut rand = DartRandom::new(self.sampling_seed());
        let first = Curve2DSample {
            t: start,
            value: self.transform(start),
        };
        let last = Curve2DSample {
            t: end,
            value: self.transform(end),
        };
        let mut samples = vec![first];
        // If the curve starts and ends on the same point, then we force it to
        // subdivide at least once, because otherwise it will terminate immediately.
        let force_subdivide = (first.value.x - last.value.x).abs() < tolerance
            && (first.value.y - last.value.y).abs() < tolerance;
        sample(
            self,
            &mut rand,
            &mut samples,
            tolerance,
            first,
            last,
            force_subdivide,
        );
        samples
    }

    /// The `t` whose point has x `x`, by bisection to 1e-6 or 100 steps.
    fn find_inverse(&self, x: f64) -> f64 {
        let mut start = 0.0;
        let mut end = 1.0;
        let mut mid = 0.0;
        let offset_to_origin = |pos: f64| x - self.transform(pos).x;
        // Dart's `double.sign`: -1.0, 1.0, or the value itself for zeros and NaN.
        let sign = |v: f64| {
            if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                v
            }
        };
        // Use a binary search to find the inverse point within 1e-6, or 100
        // subdivisions, whichever comes first.
        const ERROR_LIMIT: f64 = 1e-6;
        let mut count = 100;
        let start_value = offset_to_origin(start);
        while (end - start) / 2.0 > ERROR_LIMIT && count > 0 {
            mid = (end + start) / 2.0;
            let value = offset_to_origin(mid);
            if sign(value) == sign(start_value) {
                start = mid;
            } else {
                end = mid;
            }
            count -= 1;
        }
        mid
    }
}

// One step of `generate_samples`: keeps `q` when `p`, `q` and a point between them are flat, else splits.
fn sample<C: Curve2D + ?Sized>(
    curve: &C,
    rand: &mut DartRandom,
    samples: &mut Vec<Curve2DSample>,
    tolerance: f64,
    p: Curve2DSample,
    q: Curve2DSample,
    force_subdivide: bool,
) {
    // Pick a random point somewhat near the center, which avoids aliasing
    // problems with periodic curves.
    let t = p.t + (0.45 + 0.1 * rand.next_double()) * (q.t - p.t);
    let r = Curve2DSample {
        t,
        value: curve.transform(t),
    };
    // Calculates the area of the triangle given by the three points.
    let pr = p.value - r.value;
    let qr = q.value - r.value;
    let z = pr.x * qr.y - qr.x * pr.y;
    // At float resolution the midpoint lands on an end: stop there whatever the area
    // (a relative test, so it holds at any magnitude of `t`).
    if !force_subdivide && ((z * z) < tolerance || r.t <= p.t || r.t >= q.t) {
        samples.push(q);
    } else {
        sample(curve, rand, samples, tolerance, p, r, false);
        sample(curve, rand, samples, tolerance, r, q, false);
    }
}

/// A sample of a `Curve2D`: its parameter and its point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve2DSample {
    /// The parameter the sample was taken at.
    pub t: f64,
    /// The curve's point at `t`.
    pub value: Point<f64>,
}

/// A centripetal Catmull-Rom spline through control points, from the first to the last.
#[derive(Debug, Clone, PartialEq)]
pub struct CatmullRomSpline {
    // The list of control point lists for each cubic segment of the spline.
    cubic_segments: Vec<[Point<f64>; 4]>,
}

impl CatmullRomSpline {
    /// A spline through `control_points` (at least four). `tension` in `[0, 1]` (0 is a Catmull-Rom spline, 1
    /// straight lines). The handles shape the ends; by default they extend the first and last segments.
    pub fn new(
        control_points: &[Point<f64>],
        tension: f64,
        start_handle: Option<Point<f64>>,
        end_handle: Option<Point<f64>>,
    ) -> Result<Self, Error> {
        if !(0.0..=1.0).contains(&tension) {
            return Err(Error::TensionOutOfRange(tension));
        }
        if control_points.len() <= 3 {
            return Err(Error::TooFewSplinePoints(control_points.len()));
        }
        let finite = |p: &Point<f64>| p.x.is_finite() && p.y.is_finite();
        if !start_handle.as_ref().is_none_or(finite) {
            return Err(Error::NotFinite("startHandle"));
        }
        if !end_handle.as_ref().is_none_or(finite) {
            return Err(Error::NotFinite("endHandle"));
        }
        if !control_points.iter().all(finite) {
            return Err(Error::NotFinite("control point"));
        }
        let n = control_points.len();
        // If not specified, select the first and last control points (which are
        // handles: they are not intersected by the resulting curve) so that they
        // extend the first and last segments, respectively.
        let start_handle = start_handle.unwrap_or(control_points[0] * 2.0 - control_points[1]);
        let end_handle = end_handle.unwrap_or(control_points[n - 1] * 2.0 - control_points[n - 2]);
        let mut all_points = Vec::with_capacity(n + 2);
        all_points.push(start_handle);
        all_points.extend_from_slice(control_points);
        all_points.push(end_handle);

        // An alpha of 0.5 is what makes it a centripetal Catmull-Rom spline. A
        // value of 0.0 would make it a uniform Catmull-Rom spline, and a value of
        // 1.0 would make it a chordal Catmull-Rom spline. Non-centripetal values
        // for alpha can give self-intersecting behavior or looping within a
        // segment.
        const ALPHA: f64 = 0.5;
        let reverse_tension = 1.0 - tension;
        let distance = |p: Point<f64>| (p.x * p.x + p.y * p.y).sqrt();
        let cubic_segments = all_points
            .windows(4)
            .map(|curve| {
                let diff_curve10 = curve[1] - curve[0];
                let diff_curve21 = curve[2] - curve[1];
                let diff_curve32 = curve[3] - curve[2];
                let t01 = distance(diff_curve10).powf(ALPHA);
                let t12 = distance(diff_curve21).powf(ALPHA);
                let t23 = distance(diff_curve32).powf(ALPHA);
                let m1 = (diff_curve21
                    + (diff_curve10 / t01 - (curve[2] - curve[0]) / (t01 + t12)) * t12)
                    * reverse_tension;
                let m2 = (diff_curve21
                    + (diff_curve32 / t23 - (curve[3] - curve[1]) / (t12 + t23)) * t12)
                    * reverse_tension;
                let sum_m12 = m1 + m2;
                [
                    diff_curve21 * -2.0 + sum_m12,
                    diff_curve21 * 3.0 - m1 - sum_m12,
                    m1,
                    curve[1],
                ]
            })
            .collect();
        Ok(Self { cubic_segments })
    }
}

impl Curve2D for CatmullRomSpline {
    fn sampling_seed(&self) -> i64 {
        let seed_point = self.cubic_segments[0][1];
        ((seed_point.x + seed_point.y) * 10000.0).round() as i64
    }

    fn transform_internal(&self, t: f64) -> Point<f64> {
        let length = self.cubic_segments.len() as f64;
        let (local_t, index) = if t < 1.0 {
            let position = t * length;
            (position % 1.0, position.floor() as usize)
        } else {
            (1.0, self.cubic_segments.len() - 1)
        };
        let cubic_control_points = self.cubic_segments[index];
        let local_t2 = local_t * local_t;
        cubic_control_points[0] * local_t2 * local_t
            + cubic_control_points[1] * local_t2
            + cubic_control_points[2] * local_t
            + cubic_control_points[3]
    }
}

/// A curve through control points between (0, 0) and (1, 1), smooth, single-valued in x (Flutter's
/// `CatmullRomCurve`).
#[derive(Debug, Clone, PartialEq)]
pub struct CatmullRomCurve {
    /// The points the curve passes through, x strictly increasing inside `(0, 1)`.
    pub control_points: Vec<Point<f64>>,
    /// The spline's tension in `[0, 1]`.
    pub tension: f64,
    // The precomputed approximation curve, so that evaluation of the curve is
    // efficient.
    precomputed_samples: Vec<Curve2DSample>,
}

impl CatmullRomCurve {
    /// A curve through `control_points` (at least two); fails with every broken rule when
    /// `validate_control_points` does.
    pub fn new(control_points: Vec<Point<f64>>, tension: f64) -> Result<Self, Error> {
        Self::validate_control_points(&control_points, tension)
            .map_err(Error::InvalidControlPoints)?;
        // Force the first and last control points for the spline to be (0, 0)
        // and (1, 1), respectively.
        let spline = CatmullRomSpline::new(&with_unit_ends(&control_points), tension, None, None)?;
        let precomputed_samples = spline.generate_samples(0.0, 1.0, 1e-12);
        Ok(Self {
            control_points,
            tension,
            precomputed_samples,
        })
    }

    /// Whether `control_points` make a valid curve: at least two, x increasing inside `(0, 1)`, one y per x.
    /// The error lists every reason (Flutter's debug-mode reasons).
    pub fn validate_control_points(
        control_points: &[Point<f64>],
        tension: f64,
    ) -> Result<(), Vec<String>> {
        if control_points.len() < 2 {
            return Err(vec![
                "There must be at least two points supplied to create a valid curve.".into(),
            ]);
        }
        let control_points = with_unit_ends(control_points);
        let n = control_points.len();
        let start_handle = control_points[0] * 2.0 - control_points[1];
        let end_handle = control_points[n - 1] * 2.0 - control_points[n - 2];
        let control_points = [vec![start_handle], control_points, vec![end_handle]].concat();
        let mut last_x = f64::NEG_INFINITY;
        for (i, point) in control_points.iter().enumerate() {
            if i > 1 && i < control_points.len() - 2 && (point.x <= 0.0 || point.x >= 1.0) {
                return Err(vec![format!(
                    "Control points must have X values between 0.0 and 1.0, exclusive. \
                     Point {i} has an x value ({}) which is outside the range.",
                    point.x
                )]);
            }
            if point.x <= last_x {
                return Err(vec![format!(
                    "Each X coordinate must be greater than the preceding X coordinate \
                     (i.e. must be monotonically increasing in X). Point {i} has an x value of \
                     {}, which is not greater than {last_x}",
                    point.x
                )]);
            }
            last_x = point.x;
        }

        let mut reasons = Vec::new();
        // An empirical test to make sure things are single-valued in X.
        last_x = f64::NEG_INFINITY;
        const TOLERANCE: f64 = 1e-3;
        let test_spline = CatmullRomSpline::new(&control_points, tension, None, None)
            .map_err(|e| vec![e.to_string()])?;
        let start = test_spline.find_inverse(0.0);
        let end = test_spline.find_inverse(1.0);
        let sample_points = test_spline.generate_samples(start, end, 1e-10);
        let (first, last) = (
            sample_points[0].value,
            sample_points[sample_points.len() - 1].value,
        );
        if first.y.abs() > TOLERANCE || (1.0 - last.y).abs() > TOLERANCE {
            reasons.push(format!(
                "The curve has more than one Y value at X = {}. Try moving some control points further away \
                 from this value of X, or increasing the tension.",
                first.x
            ));
        }
        for sample in &sample_points {
            let x = sample.value.x;
            let t = sample.t;
            if t >= start && t <= end && (x < -1e-3 || x > 1.0 + 1e-3) {
                reasons.push(format!(
                    "The resulting curve has an X value ({x}) which is outside the range [0.0, 1.0], inclusive."
                ));
            }
            if x < last_x {
                reasons.push(format!(
                    "The curve has more than one Y value at x = {x}. Try moving some control points further \
                     apart in X, or increasing the tension."
                ));
            }
            last_x = x;
        }
        if reasons.is_empty() {
            Ok(())
        } else {
            Err(reasons)
        }
    }
}

// `control_points` between (0, 0) and (1, 1), the ends Flutter forces on a `CatmullRomCurve`'s spline.
fn with_unit_ends(control_points: &[Point<f64>]) -> Vec<Point<f64>> {
    [
        &[Point { x: 0.0, y: 0.0 }],
        control_points,
        &[Point { x: 1.0, y: 1.0 }],
    ]
    .concat()
}

impl Curve for CatmullRomCurve {
    fn transform_internal(&self, t: f32) -> f32 {
        let t = f64::from(t);
        let samples = &self.precomputed_samples;
        // Linearly interpolate between the two closest samples generated when the
        // curve was created.
        let mut start = 0;
        let mut end = samples.len() - 1;
        let mut start_value = samples[start].value;
        let mut end_value = samples[end].value;
        // Use a binary search to find the index of the sample point that is just
        // before t.
        while end - start > 1 {
            let mid = (end + start) / 2;
            let value = samples[mid].value;
            if t >= value.x {
                start = mid;
                start_value = value;
            } else {
                end = mid;
                end_value = value;
            }
        }
        // Now interpolate between the found sample and the next one.
        let t2 = (t - start_value.x) / (end_value.x - start_value.x);
        // Flutter's `lerpDouble`.
        let y = if start_value.y == end_value.y {
            start_value.y
        } else {
            start_value.y * (1.0 - t2) + end_value.y * t2
        };
        y as f32
    }
}

/// Dart VM's seeded `Random`: multiply-with-carry, base 2^32. Dart ints are 64-bit two's complement, so the
/// arithmetic wraps on `u64`.
pub(super) struct DartRandom {
    state: u64,
}

impl DartRandom {
    pub(super) fn new(seed: i64) -> Self {
        let mut random = Self {
            state: Self::setup_seed(seed as u64),
        };
        // Crank a couple of times to distribute the seed bits a bit further.
        for _ in 0..4 {
            random.next_state();
        }
        random
    }

    // Thomas Wang 64-bit mix.
    fn setup_seed(n: u64) -> u64 {
        let mut n = (!n).wrapping_add(n << 21); // n = (n << 21) - n - 1;
        n ^= n >> 24;
        n = n.wrapping_mul(265); // n = (n + (n << 3)) + (n << 8);
        n ^= n >> 14;
        n = n.wrapping_mul(21); // n = (n + (n << 2)) + (n << 4);
        n ^= n >> 28;
        n = n.wrapping_add(n << 31);
        if n == 0 { 0x5a17 } else { n }
    }

    // The algorithm used here is Multiply with Carry (MWC) with a Base b = 2^32.
    // http://en.wikipedia.org/wiki/Multiply-with-carry
    // The constant A is selected from "Numerical Recipes 3rd Edition" p.348 B1.
    fn next_state(&mut self) {
        const A: u64 = 0xffffda61;
        let state_lo = self.state & 0xFFFFFFFF;
        let state_hi = self.state >> 32;
        self.state = A.wrapping_mul(state_lo).wrapping_add(state_hi);
    }

    // Dart's `nextInt` fast case for powers of two, the only one `nextDouble` takes.
    fn next_int_power_of_two(&mut self, max: u64) -> u64 {
        self.next_state();
        self.state & 0xFFFFFFFF & (max - 1)
    }

    pub(super) fn next_double(&mut self) -> f64 {
        const POW2_53_D: f64 = (1u64 << 53) as f64;
        const POW2_27_D: f64 = (1u64 << 27) as f64;
        ((self.next_int_power_of_two(1 << 26) as f64 * POW2_27_D)
            + self.next_int_power_of_two(1 << 27) as f64)
            / POW2_53_D
    }
}
