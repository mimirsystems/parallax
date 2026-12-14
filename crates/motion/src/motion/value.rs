//! [`Motion`]: an animated value that can be retargeted mid-flight and keeps its velocity (Reanimated's shared value
//! with `withTiming`, `withSpring` and `withDecay`: a new animation starts from the current value and velocity).

use std::time::Duration;

use gpui::{VelocityTracker, VelocityTrackerKind, point, px};
use web_time::Instant;

use super::{
    components::{Components, MAX_COMPONENTS, MotionValue, zero},
    decay::Decay,
    driver::{Driver, Release, Transition},
    reduce::{MotionKind, REDUCED_DURATION_SCALE, ReduceMotion, Reduced},
    ticker::Ticker,
};

/// The longest frame gap a retarget mid-flight carries into its new driver (a slow frame, not a pause).
const MAX_CARRIED_GAP: Duration = Duration::from_millis(50);

/// Whether a motion moves, and what moves it.
enum State<T> {
    /// At rest: no frames wanted.
    Rest,
    /// A gesture moves the value: one velocity tracker per pair of components (GPUI's port of Flutter's
    /// `VelocityTracker`, public since patch 0099) estimates the release velocity. No frames wanted.
    Tracking { trackers: Vec<VelocityTracker> },
    /// A driver moves the value from its first frame on; `target` is where [`Motion::to`] sent it (`None` for a
    /// decay or the app's own driver); `last_frame` is the time of the last frame it ticked (`None` before the first).
    Running {
        driver: Box<dyn Driver<T>>,
        ticker: Ticker,
        target: Option<T>,
        last_frame: Option<Instant>,
        /// The reduce-motion reaction, latched on the run's first frame (like `AnimationController`'s ticker):
        /// flipping the setting mid-run must not rewind or freeze the driver. `None` is "not resolved yet";
        /// `Some(None)` is no reduction.
        reduce: Option<Option<Reduced>>,
    },
}

/// An animated value. Start it with [`Self::to`] (timed or spring), [`Self::decay`] or [`Self::drive`]; let a gesture
/// move it with [`Self::track`] and hand the gesture's velocity over with [`Self::release`]. Each start begins at the
/// current value and velocity, so retargeting mid-flight is smooth.
///
/// Pure: [`Self::tick`] advances it to a frame time. In a view, call [`Self::sample`] while rendering: it ticks and
/// asks for the next frame only while the value moves.
pub struct Motion<T: MotionValue> {
    value: T,
    velocity: T,
    state: State<T>,
    reduce_motion: ReduceMotion,
    kind: MotionKind,
}

impl<T: MotionValue> Motion<T> {
    /// A motion resting at `value`, following the OS reduce-motion setting.
    pub fn new(value: T) -> Self {
        Motion {
            value,
            velocity: zero(),
            state: State::Rest,
            reduce_motion: ReduceMotion::System,
            kind: MotionKind::Motion,
        }
    }

    /// Sets how this motion answers the OS reduce-motion setting: when reduced, a started animation does what its
    /// kind's row says (a `Motion` jumps to where its driver ends).
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// Sets whose row of the reduce-motion table ([`MotionKind::reduced`]) this motion follows (default
    /// [`MotionKind::Motion`]).
    pub fn with_kind(mut self, kind: MotionKind) -> Self {
        self.kind = kind;
        self
    }

    /// The value at the last frame.
    pub fn value(&self) -> T {
        self.value.clone()
    }

    /// The velocity at the last frame, in value units per second (zero at rest).
    pub fn velocity(&self) -> T {
        self.velocity.clone()
    }

    /// Whether a driver moves the value (and so the motion wants frames).
    pub fn is_animating(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// Animates to `target` by a timed or spring transition, from the current value and velocity. The target it
    /// already rests at or heads to is a no-op, so a view may call this on every render: re-entering the current
    /// state starts nothing and asks for no frames (Flutter's `AnimationController.animateTo` with no distance left
    /// completes at once; `ImplicitlyAnimatedWidget` restarts only on a new target).
    pub fn to(&mut self, target: T, transition: impl Into<Transition>) {
        // state → whether `target` is already where the motion is or goes. A gesture's release always starts.
        let current = match &self.state {
            State::Rest => self.value == target,
            State::Running { target: going, .. } => going.as_ref() == Some(&target),
            State::Tracking { .. } => false,
        };
        // A non-finite target would never settle (a spring's energy goes NaN), asking for frames forever and drawing
        // NaN: ignore it, as `Implicit::update` and `AnimationController::animate_to` do.
        let finite = target.to_components()[..T::COMPONENTS]
            .iter()
            .all(|c| c.is_finite());
        if current || !finite {
            return;
        }
        let driver = transition
            .into()
            .driver(self.value(), self.velocity(), target.clone());
        self.start(driver, Some(target));
    }

    /// Coasts from the current velocity to a stop.
    pub fn decay(&mut self, decay: Decay<T>) {
        let driver = Box::new(decay.driver(self.value(), self.velocity()));
        self.start(driver, None);
    }

    /// Runs the app's own driver.
    pub fn drive(&mut self, driver: impl Driver<T> + 'static) {
        self.start(Box::new(driver), None);
    }

    /// Sets the value and stops (Flutter's `value` setter).
    pub fn set(&mut self, value: T) {
        self.value = value;
        self.stop();
    }

    /// A gesture moved the value to `value` at `now` (the event's frame time, `cx.background_executor().now()`):
    /// sets it, stops any animation and records the sample the release velocity is estimated from. Flutter's
    /// `DragGestureRecognizer` tracks a drag with the least-squares tracker; so does this.
    pub fn track(&mut self, value: T, now: Instant) {
        let components = value.to_components();
        self.value = value;
        self.velocity = zero();
        if !matches!(self.state, State::Tracking { .. }) {
            let trackers = (0..T::COMPONENTS.div_ceil(2))
                .map(|_| VelocityTracker::with_kind(VelocityTrackerKind::LeastSquares))
                .collect();
            self.state = State::Tracking { trackers };
        }
        if let State::Tracking { trackers } = &mut self.state {
            for (pair, tracker) in components.chunks(2).zip(trackers) {
                tracker.add_position(now, point(px(pair[0]), px(pair[1])));
            }
        }
    }

    /// Ends a gesture at `now`: the velocity the tracked samples give (zero if the value was not tracked, or held
    /// still for 40 ms) goes to `then`.
    pub fn release(&mut self, then: Release<T>, now: Instant) {
        let mut velocity: Components = [0.; MAX_COMPONENTS];
        if let State::Tracking { trackers } = &self.state {
            for (pair, tracker) in velocity.chunks_mut(2).zip(trackers) {
                let estimate = tracker.get_velocity(now);
                pair.copy_from_slice(&[estimate.x, estimate.y]);
            }
        }
        self.velocity = T::from_components(velocity);
        match then {
            Release::To(target, transition) => self.to(target, transition),
            Release::Decay(decay) => self.decay(decay),
        }
    }

    /// Stops where the value is.
    pub fn stop(&mut self) {
        self.velocity = zero();
        self.state = State::Rest;
    }

    fn start(&mut self, driver: Box<dyn Driver<T>>, target: Option<T>) {
        // A retarget mid-flight keeps the last frame's time: the new driver's first frame then advances by the real
        // frame gap (see `tick`). Starting fresh (as Flutter's `animateTo` does) makes each retarget's first frame
        // time zero, so a target that changes every frame (a dragged slider, a resize) would never move.
        let last_frame = match &self.state {
            State::Running { last_frame, .. } => *last_frame,
            State::Rest | State::Tracking { .. } => None,
        };
        self.state = State::Running {
            driver,
            ticker: Ticker::Started,
            target,
            last_frame,
            reduce: None,
        };
    }

    /// Advances to the frame at `now`; `os_reduce_motion` is `App::reduce_motion`. Returns whether the value still
    /// moves (and so wants another frame).
    pub fn tick(&mut self, now: Instant, os_reduce_motion: bool) -> bool {
        let State::Running {
            driver,
            ticker,
            last_frame,
            reduce,
            ..
        } = &mut self.state
        else {
            // At rest or tracking a gesture: nothing moves on its own.
            return false;
        };
        if let (Ticker::Started, Some(last)) = (*ticker, *last_frame) {
            // The first frame after a mid-flight start advances by the gap since the last frame, at most
            // `MAX_CARRIED_GAP`: after frames stopped for a while (a hidden window), the new animation still plays.
            let floor = now.checked_sub(MAX_CARRIED_GAP).unwrap_or(last);
            *ticker = Ticker::Ticking {
                start: last.max(floor),
            };
        }
        *last_frame = Some(now);
        let elapsed = ticker.elapsed(now);
        let reaction = match *reduce {
            Some(reaction) => reaction,
            None => {
                let reaction = self.reduce_motion.reaction(self.kind, os_reduce_motion);
                *reduce = Some(reaction);
                reaction
            }
        };
        let elapsed = match reaction {
            None => elapsed,
            Some(Reduced::Faster) => {
                Duration::try_from_secs_f64(elapsed.as_secs_f64() / REDUCED_DURATION_SCALE)
                    .unwrap_or(Duration::MAX)
            }
            Some(Reduced::Jump) => {
                self.value = driver.reduced(&self.value);
                self.stop();
                return false;
            }
        };
        let frame = driver.frame(elapsed);
        self.value = frame.value;
        self.velocity = frame.velocity;
        if frame.done {
            self.stop();
        }
        !frame.done
    }
}

#[cfg(test)]
mod tests {

    use gpui::{Pixels, px};

    use super::*;
    use crate::motion::{Decay, Simulated, Spring, Timing};

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// A gesture moving the value at a steady `velocity` for 40 ms from `start` (a sample every 10 ms); returns the
    /// time of the last sample, when it lets go.
    fn fling<T: MotionValue>(motion: &mut Motion<T>, velocity: T, start: Instant) -> Instant {
        let (from, velocity) = (motion.value().to_components(), velocity.to_components());
        for sample in 0..=4 {
            let seconds = sample as f32 * 0.01;
            let value = std::array::from_fn(|i| from[i] + velocity[i] * seconds);
            motion.track(T::from_components(value), start + ms(sample * 10));
        }
        start + ms(40)
    }

    /// Ticks at 60 Hz from `start` until the motion rests; returns how many frames moved it.
    fn settle<T: MotionValue>(motion: &mut Motion<T>, start: Instant) -> u64 {
        (0..1000)
            .find(|frame| !motion.tick(start + Duration::from_micros(frame * 16_667), false))
            .unwrap_or(1000)
    }

    #[test]
    fn timing_follows_its_curve_and_ends_at_the_target() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.to(100.0, Timing::new(ms(100), |t: f32| t * t));
        // (time, value)
        let rows = [(0, 0.0), (50, 25.0), (100, 100.0)];
        for (time, value) in rows {
            motion.tick(start + ms(time), false);
            assert!(
                (motion.value() - value).abs() < 1e-3,
                "at {time} ms: {}",
                motion.value()
            );
        }
        assert!(!motion.tick(start + ms(101), false));
        assert_eq!((motion.value(), motion.velocity()), (100.0, 0.0));
    }

    #[test]
    fn retargeting_a_spring_keeps_its_velocity() {
        let start = Instant::now();
        let mut motion = Motion::new(px(0.));
        motion.to(px(100.), Spring::default());
        motion.tick(start, false);
        motion.tick(start + ms(50), false);
        let (value, velocity) = (motion.value(), motion.velocity());
        assert!(velocity > px(0.));
        // Retarget further on, from where it is: the next frame carries on at its speed, not from rest.
        motion.to(px(200.), Spring::default());
        motion.tick(start + ms(50), false);
        assert!((motion.value() - value).abs() < px(1e-3) && motion.velocity() == velocity);
        motion.tick(start + ms(66), false);
        let from_rest = {
            let mut rest = Motion::new(value);
            rest.to(px(200.), Spring::default());
            rest.tick(start, false);
            rest.tick(start + ms(16), false);
            rest.value()
        };
        assert!(
            motion.value() > from_rest,
            "{:?} <= {from_rest:?}",
            motion.value()
        );
    }

    #[test]
    fn a_gesture_hands_its_velocity_to_a_decay() {
        let start = Instant::now();
        let mut motion: Motion<Pixels> = Motion::new(px(0.));
        // The gesture moves the value directly; no frames.
        let released = fling(&mut motion, px(1000.), start);
        assert!(!motion.is_animating() && !motion.tick(released, false));
        assert_eq!(motion.value(), px(40.));
        motion.release(Release::Decay(Decay::new()), released);
        assert!(motion.is_animating());
        assert!(
            (motion.velocity() - px(1000.)).abs() < px(1.),
            "the tracker's velocity: {:?}",
            motion.velocity()
        );
        let frames = settle(&mut motion, released);
        assert!(frames > 10, "coasted {frames} frames");
        assert!(motion.value() > px(40.) && motion.velocity() == px(0.));
    }

    #[test]
    fn a_gesture_held_still_releases_without_velocity() {
        // Flutter's tracker assumes the pointer stopped after 40 ms without a move.
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        let released = fling(&mut motion, 1000.0, start) + ms(41);
        motion.release(Release::Decay(Decay::new()), released);
        assert_eq!(motion.velocity(), 0.0);
    }

    #[test]
    fn a_clamped_decay_stops_at_the_bound() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        let released = fling(&mut motion, 5000.0, start);
        motion.release(Release::Decay(Decay::new().clamp(-10.0, 100.0)), released);
        settle(&mut motion, released);
        assert_eq!(motion.value(), 100.0);
    }

    #[test]
    fn a_rubber_band_decay_springs_back_to_the_bound() {
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        let released = fling(&mut motion, 5000.0, start);
        motion.release(
            Release::Decay(Decay::new().rubber_band(-10.0, 100.0)),
            released,
        );
        let mut furthest = 0.0_f32;
        for frame in 0..1000 {
            if !motion.tick(released + Duration::from_micros(frame * 16_667), false) {
                break;
            }
            furthest = furthest.max(motion.value());
        }
        assert!(furthest > 100.0, "ran past the bound");
        assert!(
            (motion.value() - 100.0).abs() < 1.0,
            "came back: {}",
            motion.value()
        );
    }

    #[test]
    fn reduced_motion_jumps_to_the_end() {
        // (name, reduce setting, OS reduces, value after one frame)
        let rows = [
            ("system, OS reduces", ReduceMotion::System, true, 100.0),
            ("system, OS animates", ReduceMotion::System, false, 0.0),
            ("always", ReduceMotion::Always, false, 100.0),
            ("never", ReduceMotion::Never, true, 0.0),
        ];
        for (name, reduce, os, value) in rows {
            let mut motion = Motion::new(0.0_f32).with_reduce_motion(reduce);
            motion.to(100.0, Timing::new(ms(300), |t| t));
            motion.tick(Instant::now(), os);
            assert_eq!(motion.value(), value, "{name}");
        }
        // A kind whose row runs faster (`Reduced::Faster`): 300 ms at 5% is done in 15 ms.
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32)
            .with_reduce_motion(ReduceMotion::Always)
            .with_kind(MotionKind::Controller);
        motion.to(100.0, Timing::new(ms(300), |t| t));
        assert!(motion.tick(start, false));
        assert!(motion.tick(start + ms(10), false) && motion.value() > 50.0);
        assert!(!motion.tick(start + ms(16), false));
        assert_eq!(motion.value(), 100.0);
        // The reaction is latched on the first frame: turning reduced motion off mid-run does not rewind.
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32)
            .with_reduce_motion(ReduceMotion::Always)
            .with_kind(MotionKind::Controller);
        motion.to(1.0, Timing::new(ms(10_000), |t| t));
        motion.tick(start, true);
        motion.tick(start + ms(100), true);
        let before = motion.value();
        motion.tick(start + ms(116), false);
        assert!(motion.value() >= before, "{} < {before}", motion.value());
        // A decay has no target: it clamps into its bounds and stops.
        let mut motion = Motion::new(150.0_f32).with_reduce_motion(ReduceMotion::Always);
        let released = fling(&mut motion, 1000.0, Instant::now());
        motion.release(Release::Decay(Decay::new().clamp(0.0, 100.0)), released);
        assert!(!motion.tick(released, false));
        assert_eq!(motion.value(), 100.0);
    }

    #[test]
    fn any_simulation_drives_a_scalar() {
        use gpui::physics::{FrictionSimulation, Tolerance};
        let start = Instant::now();
        let mut motion = Motion::new(0.0_f32);
        motion.drive(Simulated(FrictionSimulation::new(
            0.135,
            0.0,
            100.0,
            Tolerance::DEFAULT_TOLERANCE,
            0.0,
        )));
        settle(&mut motion, start);
        let final_x = (100.0 / -0.135_f64.ln()) as f32;
        assert!(
            (motion.value() - final_x).abs() < 0.1,
            "{} vs {final_x}",
            motion.value()
        );
    }

    /// `to` with the target the motion rests at or heads to starts nothing (a view calls it on every render). Rows:
    /// (name, the first target, when the second `to` comes, the second target, still moving 150 ms in, value then).
    #[test]
    fn retargeting_to_the_current_target_is_a_no_op() {
        let rows = [
            (
                "at rest, its own value: no motion",
                None,
                0,
                0.0,
                false,
                0.0,
            ),
            (
                "on its way, the same target: carries on",
                Some(100.0),
                50,
                100.0,
                false,
                100.0,
            ),
            // The new run starts at the last frame's time, but carries at most MAX_CARRIED_GAP (50 ms) of the
            // 100 ms gap to the next frame, so it is 50 ms into 50 → 0 there: 25. Flutter would restart (50).
            (
                "on its way, a new target: carries on from the last frame",
                Some(100.0),
                50,
                0.0,
                true,
                25.0,
            ),
        ];
        let timing = || Timing::new(ms(100), |t: f32| t);
        for (name, first, at, second, moving, value) in rows {
            let start = Instant::now();
            let mut motion = Motion::new(0.0_f32);
            if let Some(first) = first {
                motion.to(first, timing());
            }
            motion.tick(start, false);
            motion.tick(start + ms(at), false);
            motion.to(second, timing());
            assert_eq!(
                motion.tick(start + ms(150), false),
                moving,
                "{name}: moving"
            );
            assert!(
                (motion.value() - value).abs() < 1e-3,
                "{name}: {}",
                motion.value()
            );
        }
    }

    /// A timed colour ends on its target exactly (Flutter's `Tween.transform` returns the end at t = 1; lerping there
    /// landed a rounding off, in HSL), so the target it rests at starts nothing.
    #[test]
    fn a_timed_colour_rests_exactly_at_its_target() {
        // (from, to): theme colours (a ring and a danger red, an input border).
        let rows = [
            (0x2563eb, 0xef4444),
            (0xe4e4e7, 0x2563eb),
            (0xef4444, 0xe4e4e7),
        ];
        for (from, to) in rows {
            let start = Instant::now();
            let target: gpui::Hsla = gpui::rgb(to).into();
            let mut motion = Motion::new(gpui::Hsla::from(gpui::rgb(from)));
            motion.to(target, Timing::new(ms(100), |t: f32| t));
            motion.tick(start, false);
            assert!(!motion.tick(start + ms(101), false));
            assert_eq!(motion.value(), target, "{from:06x} to {to:06x}");
            motion.to(target, Timing::new(ms(100), |t: f32| t));
            assert!(!motion.tick(start + ms(116), false), "{to:06x}: at rest");
        }
    }
}
