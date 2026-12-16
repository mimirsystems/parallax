# Motion values and the animation controller

`parallax::motion::motion` ([motion.rs](../crates/motion/src/motion.rs)); overview in [motion.md](motion.md).

## `Motion<T>`: a value that retargets and keeps its velocity

[value.rs](../crates/motion/src/motion/value.rs). A start always begins at the current value and velocity (Reanimated's
shared value), so a new target mid-flight carries on smoothly. `to` with the target the value rests at or already
heads to does nothing (Flutter: `animateTo` with no distance left completes at once, and an implicit animation restarts
only on a new target), so a view may call `to` on every render and a settled motion asks for no frames. A retarget
mid-flight starts its new driver at the last frame's time, so a target that moves every frame (a dragged slider, a
resize) still advances each frame; Flutter restarts its ticker there, which freezes such a value. A non-finite target
is ignored, as `Implicit` and `AnimationController` do. `every_screen_rests_once_settled`
([checks.rs](../examples/widgets/src/checks.rs)) holds every widget to it.

| Call | Driver | Source |
|---|---|---|
| `to(target, Timing::new(d, curve))` | timed, any `Curve` or `Fn(f32) -> f32`; velocity not carried | Flutter `_InterpolationSimulation`, Reanimated `withTiming` |
| `to(target, Spring::GENTLE)` | spring per component, keeps velocity toward the target | Reanimated `withSpring` on GPUI's `SpringConfig::step` |
| `decay(Decay::new().clamp(min, max))` | coast to a stop; `.rubber_band(min, max)` springs back | Reanimated `withDecay` on patch 0012's `FrictionSimulation` / `BouncingScrollSimulation` |
| `track(v, now)` per move, then `release(Release::To(..) / Release::Decay(..), now)` | a gesture moves it; on release the velocity GPUI's tracker measured goes to a spring or decay | Flutter `DragGestureRecognizer` (least-squares tracker, patch 0011) |
| `drive(Simulated(sim))` | any `gpui::physics::Simulation` on a one-component value | Flutter `animateWith` |
| `drive(my_driver)` | the app's `Driver` (`frame(elapsed) -> Frame`, `reduced(current)`); a driver sampled by time takes its velocity from `central_difference(value_at, t)` | Flutter `_InterpolationSimulation.dx` |

`T: MotionValue`: a `Lerp` (curves) split into up to four `f32` components (`f32`, `Pixels`, `Point`, `Size`,
`Bounds`, `Edges`, `Corners`, `Hsla`, `Rgba`, `Oklab`; add a type with one row in
[components.rs](../crates/motion/src/motion/components.rs)). A timed transition lerps (`Hsla` per RGB channel,
Flutter's `Color.lerp`); springs and decay run per component, so an `Hsla` springs in HSL with a hue that does not
wrap. Animate colours as `Oklab` (premultiplied OKLab, `From` `Rgba`/`Hsla`): even, perceptual blends with no hue sweep.
Velocities are `T`s in units per second. `track` feeds each pair of components to a `gpui::VelocityTracker` (public
since [patch 0099](../patches/0099-public-velocity-tracker.patch)); a value held still 40 ms releases at rest. `set(v)`
jumps without tracking.

Reanimated's `withSpring` names: `stiffness`/`damping` or `duration`/`dampingRatio` → `SpringForm`, `mass`,
`overshootClamping`, `energyThreshold` (Reanimated 4's replacement for `restDisplacementThreshold`/`restSpeedThreshold`);
presets `GENTLE` (default), `WIGGLY`, `SNAPPY`, `REANIMATED_3`, each also `_WITH_DURATION`; `From<SpringConfig>`.
Other platforms' forms, mass 1, on GPUI's `SpringConfig::with_damping_ratio`: `from_ratio_stiffness(ratio, k)`
(Compose, Android `SpringForce`), `from_response(response, damping_fraction)` (SwiftUI; stiffness (2π / response)²)
and `from_duration_bounce(duration, bounce)` (SwiftUI `Spring(duration:bounce:)`, Flutter `withDurationAndBounce`):
`from_response` with damping ratio 1 − bounce, or 1 / (1 + bounce) below 0, so 0 is critically damped, toward 1
bouncier, toward −1 overdamped. An invalid config (`checkIfConfigIsValid`: a field at or below zero, NaN or infinite;
a bounce of ±1 or past it) skips to the target, as in Reanimated. `withDecay`: `deceleration` (velocity kept per ms;
drag per second is its 1000th power; outside 0..1 the decay stops at once), `clamp`, `rubberBandEffect`. What each
port changed or dropped is in its file header and the [Reanimated ledger](../third_party/reanimated/PORTED.md).

## `AnimationController`

[controller.rs](../crates/motion/src/motion/controller.rs): Flutter's controller as a state machine: `forward`,
`reverse`, `toggle`, `animate_to`, `animate_back`, `repeat(Repeat { min, max, reverse, period, count })`,
`fling(Fling)`, `animate_with`, `stop`, `reset`, `set_value`, bounds, `status()`, `velocity()`, `drive(&tween)`.
Where Flutter asserts or would run on NaN, it returns an `Error`: no duration, a repeat range, count or period of zero,
an `animate_to`/`animate_back` target that is not finite. A remaining duration no `Duration` holds (equal bounds, a
target far past them) is zero: the value jumps there. `AnimationStatus::reversed()` is `ReverseAnimation`'s status.
Listeners are queued `ControllerEvent`s (`Value`, `Status`); `CurvedAnimation`
([curved.rs](../crates/motion/src/motion/curved.rs)) adds a reverse curve. Flutter's `animation_controller_test.dart`
is the table in [controller_tests.rs](../crates/motion/src/motion/controller_tests.rs), one row per Flutter test.

## Ticking

[element.rs](../crates/motion/src/motion/element.rs), upstream `AnimationElement`'s pull model: call
`motion.sample(window, cx)` (or, on an `Entity<AnimationController>`, `controller.sample(window, cx)`, which also emits
its events for `cx.subscribe`) while rendering; it ticks at `cx.background_executor().now()` and calls
`window.request_animation_frame()` only while moving: at rest nothing asks for frames, timers or tasks (a chain's
`delay` is one timer). `div().with_motion(&entity, |el, v| el.opacity(v))` reads an `Entity<Motion<T>>` at layout
time. [ticker.rs](../crates/motion/src/motion/ticker.rs) is Flutter's `Ticker` clock: time zero is the first frame
after a start from rest (a retarget mid-flight begins at the last frame's time, carrying at most a 50 ms gap).
A window GPUI reports hidden (`Window::is_visible`) gets no frames, so its motions do no work. When frames return the
clock is the wall clock, as in Flutter, Core Animation and the web: a timed motion, decay or controller is where its
time says (finished if it ran out, a repeat in phase); a spring steps at most 64 ms a frame (Reanimated), so it
resumes where it stopped. Tests drive GPUI's fake clock (`advance_clock`, `simulate_next_frame`); no `timeDilation`.

## Reduce motion

What each kind of animation does when the OS asks to reduce motion: [motion-reduce.md](motion-reduce.md).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
