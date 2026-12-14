// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/layoutReanimation/
// defaultTransitions/{LinearTransition,SequencedTransition,FadingTransition,JumpingTransition,CurvedTransition,
// EntryExitTransition}.ts, animationBuilder/{BaseAnimationBuilder,ComplexAnimationBuilder}.ts, src/Easing.ts and the
// `withTiming` defaults of src/animation/timing.ts @ 4.8.0 (9262dae6a2f9ac39aab74f31dc83ce1d4363292a).
// Copyright (c) 2016 Software Mansion. MIT, see third_party/reanimated/LICENSE.
//
// Each preset's `build()` worklet becomes `plan`: from the current and target rects to one sequence of `Step`s per
// rect component (and opacity), with Reanimated's defaults, durations and easings. Kept: `getDelayFunction`'s rule
// that a delay of 0 adds no hold (so `EntryExitTransition` moves its rect at once unless a delay is set, as in
// Reanimated). Changed: width and height are planned as Reanimated plans them, but the element is painted at its new
// size (see layout.rs). Dropped: `randomDelay`, `withCallback`, per-builder `reduceMotion` (the element's motion
// follows the OS), `EntryExitTransition`'s custom `entering`/`exiting` builders (it always runs Reanimated's
// defaults, `FadeOut` then `FadeIn`; its `duration` sets `FadeOut`'s, where Reanimated ignores it),
// `springify(duration)` (use `spring` with a `Spring` of the duration form), `rotate`.

use std::{rc::Rc, time::Duration};

use gpui::{Bounds, Pixels};

use super::steps::Step;
use crate::{
    // Reanimated's `Easing.inOut(Easing.quad)`, `withTiming`'s defaults and `BaseAnimationBuilder`: one port, the
    // chain presets'.
    chain::{Base, BaseAnimationBuilder, TIMING_DURATION, in_out_quad},
    curves::{Curve, Curves},
    motion::{Spring, SpringForm, Timing, Transition},
};

/// Reanimated's `Easing.exp` (`Easing.in(Easing.exp)`).
fn in_exp(t: f32) -> f32 {
    2_f32.powf(10. * (t - 1.))
}

/// Reanimated's `Easing.out(Easing.exp)`.
fn out_exp(t: f32) -> f32 {
    1. - in_exp(1. - t)
}

/// `SequencedTransition`'s and `FadingTransition`'s default duration (both halves).
const SEQUENCED: Duration = Duration::from_millis(500);

fn timing(duration: Duration) -> Transition {
    Timing::new(duration, in_out_quad).into()
}

/// What a layout transition runs: one sequence per rect component (x, y, width, height), and one for opacity if it
/// fades.
pub struct Plan {
    /// x, y, width, height.
    pub rect: [Vec<Step>; 4],
    /// Opacity, from 1.
    pub opacity: Option<Vec<Step>>,
}

/// How an element with a layout id moves to its new place (Reanimated's layout transitions, the `layout` prop). Build
/// one from a preset: `LinearTransition::default().springify().into()`.
#[derive(Clone)]
pub enum LayoutTransition {
    /// [`LinearTransition`].
    Linear(LinearTransition),
    /// [`SequencedTransition`].
    Sequenced(SequencedTransition),
    /// [`FadingTransition`].
    Fading(FadingTransition),
    /// [`JumpingTransition`].
    Jumping(JumpingTransition),
    /// [`CurvedTransition`].
    Curved(CurvedTransition),
    /// [`EntryExitTransition`].
    EntryExit(EntryExitTransition),
}

impl Default for LayoutTransition {
    fn default() -> Self {
        LayoutTransition::Linear(LinearTransition::default())
    }
}

impl LayoutTransition {
    /// The steps from the rect `current` (where the element is painted now) to `target` (its new layout). One arm
    /// per preset; a new preset adds its arm here and its row in `base_builder!`.
    pub fn plan(&self, current: Bounds<Pixels>, target: Bounds<Pixels>) -> Plan {
        let (c, t) = (components(current), components(target));
        match self {
            LayoutTransition::Linear(linear) => linear.plan(t),
            LayoutTransition::Sequenced(sequenced) => sequenced.plan(c, t),
            LayoutTransition::Fading(fading) => fading.plan(t),
            LayoutTransition::Jumping(jumping) => jumping.plan(c, t),
            LayoutTransition::Curved(curved) => curved.plan(t),
            LayoutTransition::EntryExit(entry_exit) => entry_exit.plan(t),
        }
    }
}

/// A plain transition as a [`LinearTransition`]: a spring springs there, a timing moves there on its duration and
/// curve. So a widget's theme transition (`theme.motion.swipe`) or one of `Spring`'s presets drives a layout too.
impl From<Transition> for LayoutTransition {
    fn from(transition: Transition) -> Self {
        let linear = LinearTransition::default();
        LayoutTransition::Linear(match transition {
            Transition::Spring(spring) => linear.spring(spring),
            Transition::Timing(Timing { duration, curve }) => LinearTransition {
                easing: Some(curve),
                ..linear.duration(duration)
            },
        })
    }
}

impl From<Spring> for LayoutTransition {
    fn from(spring: Spring) -> Self {
        Transition::from(spring).into()
    }
}

impl From<Timing> for LayoutTransition {
    fn from(timing: Timing) -> Self {
        Transition::from(timing).into()
    }
}

/// x, y, width, height.
fn components(rect: Bounds<Pixels>) -> [f32; 4] {
    [
        rect.origin.x.as_f32(),
        rect.origin.y.as_f32(),
        rect.size.width.as_f32(),
        rect.size.height.as_f32(),
    ]
}

/// `getDelayFunction`: a hold of `hold` before `steps` when a delay is set, none when it is 0.
fn delayed(delay: Duration, hold: Duration, mut steps: Vec<Step>) -> Vec<Step> {
    if !delay.is_zero() {
        steps.insert(0, Step::Hold(hold));
    }
    steps
}

/// `BaseAnimationBuilder` (`duration`, `delay`) and the `LayoutTransition` variant of each preset. To add a preset:
/// a struct with a `base: Base` field, a `LayoutTransition` variant, its arm in `LayoutTransition::plan`, and its row
/// here.
macro_rules! base_builder {
    ($($preset:ident => $variant:ident),*) => {$(
        impl BaseAnimationBuilder for $preset {
            type Output = $preset;

            fn edit_base(mut self, edit: impl FnOnce(&mut Base)) -> $preset {
                edit(&mut self.base);
                self
            }
        }

        impl From<$preset> for LayoutTransition {
            fn from(preset: $preset) -> Self {
                LayoutTransition::$variant(preset)
            }
        }
    )*};
}

/// Moves and resizes straight to the new layout: timed (300 ms, `Easing.inOut(Easing.quad)`), or a spring that keeps
/// the velocity of the move it interrupts (`.springify()`).
#[derive(Clone, Default)]
pub struct LinearTransition {
    base: Base,
    easing: Option<Rc<dyn Curve>>,
    spring: Option<Spring>,
}

/// Rename: Reanimated's `Layout` (deprecated there).
pub type Layout = LinearTransition;

impl LinearTransition {
    /// Moves on Reanimated's default spring.
    pub fn springify(self) -> Self {
        self.spring(Spring::default())
    }

    /// Moves on this spring.
    pub fn spring(mut self, spring: Spring) -> Self {
        self.spring = Some(spring);
        self
    }

    /// The timed move's easing.
    pub fn easing(mut self, easing: impl Curve + 'static) -> Self {
        self.easing = Some(Rc::new(easing));
        self
    }

    pub(crate) fn plan(&self, target: [f32; 4]) -> Plan {
        let transition: Transition = match (self.spring, &self.easing) {
            (Some(spring), _) => {
                // Reanimated's `springify(duration)` / `.duration(d)` is a duration-form spring: the perceptual
                // duration is `d`, with the default damping ratio when the spring was physical.
                let spring = match self.base.duration {
                    Some(duration) => {
                        let damping_ratio = match spring.form {
                            SpringForm::Duration { damping_ratio, .. } => damping_ratio,
                            SpringForm::Physical { .. } => 1.0,
                        };
                        Spring {
                            form: SpringForm::Duration {
                                duration,
                                damping_ratio,
                            },
                            ..spring
                        }
                    }
                    None => spring,
                };
                spring.into()
            }
            (None, Some(easing)) => Timing {
                duration: self.base.duration.unwrap_or(TIMING_DURATION),
                curve: easing.clone(),
            }
            .into(),
            (None, None) => timing(self.base.duration.unwrap_or(TIMING_DURATION)),
        };
        let step = |target| {
            delayed(
                self.base.delay,
                self.base.delay,
                vec![Step::To(target, transition.clone())],
            )
        };
        Plan {
            rect: target.map(step),
            opacity: None,
        }
    }
}

/// Moves x and width first, then y and height (`.reverse()`: y and height first), each half of 500 ms.
#[derive(Clone, Default)]
pub struct SequencedTransition {
    base: Base,
    reversed: bool,
}

impl SequencedTransition {
    /// Flips the order.
    pub fn reverse(mut self) -> Self {
        self.reversed = !self.reversed;
        self
    }

    fn plan(&self, current: [f32; 4], target: [f32; 4]) -> Plan {
        let half = timing(self.base.duration.unwrap_or(SEQUENCED) / 2);
        // Per component: whether it moves in the first half (x and width; y and height reversed).
        let first = [!self.reversed, self.reversed, !self.reversed, self.reversed];
        let rect = std::array::from_fn(|i| {
            let midway = if first[i] { target[i] } else { current[i] };
            let steps = vec![
                Step::To(midway, half.clone()),
                Step::To(target[i], half.clone()),
            ];
            delayed(self.base.delay, self.base.delay, steps)
        });
        Plan {
            rect,
            opacity: None,
        }
    }
}

/// Fades out where it was over half of 500 ms, jumps, fades in at the new place.
#[derive(Clone, Default)]
pub struct FadingTransition {
    base: Base,
}

impl FadingTransition {
    fn plan(&self, target: [f32; 4]) -> Plan {
        let half = self.base.duration.unwrap_or(SEQUENCED) / 2;
        let opacity = vec![Step::To(0., timing(half)), Step::To(1., timing(half))];
        // The rect always waits (`withDelay`, not the delay function).
        let jump = |target| {
            vec![
                Step::Hold(self.base.delay + half),
                Step::To(target, timing(Duration::ZERO)),
            ]
        };
        Plan {
            rect: target.map(jump),
            opacity: Some(delayed(self.base.delay, self.base.delay, opacity)),
        }
    }
}

/// Jumps up and bounces down into the new place over 300 ms; x and size move straight.
#[derive(Clone, Default)]
pub struct JumpingTransition {
    base: Base,
}

impl JumpingTransition {
    fn plan(&self, current: [f32; 4], target: [f32; 4]) -> Plan {
        let duration = self.base.duration.unwrap_or(TIMING_DURATION);
        let half = duration / 2;
        let d = (target[0] - current[0])
            .abs()
            .max((target[1] - current[1]).abs());
        let straight = |target| vec![Step::To(target, timing(duration))];
        let y = vec![
            Step::To(
                target[1].min(current[1]) - d,
                Timing::new(half, out_exp).into(),
            ),
            Step::To(target[1], Timing::new(half, Curves::BOUNCE_OUT).into()),
        ];
        let [x, _, width, height] = target.map(straight);
        Plan {
            rect: [x, y, width, height]
                .map(|steps| delayed(self.base.delay, self.base.delay, steps)),
            opacity: None,
        }
    }
}

/// Moves each component on its own easing over 300 ms: x `Easing.in(Easing.ease)`, y `Easing.out(Easing.ease)`,
/// width `Easing.in(Easing.exp)`, height `Easing.out(Easing.exp)`, so the element travels along a curve.
#[derive(Clone)]
pub struct CurvedTransition {
    base: Base,
    easings: [Rc<dyn Curve>; 4],
}

impl Default for CurvedTransition {
    fn default() -> Self {
        CurvedTransition {
            base: Base::default(),
            // `Easing.in(Easing.ease)` is `Bezier(0.42, 0, 1, 1)`, Flutter's `easeIn`; `Easing.out` of it is
            // `easeOut`.
            easings: [
                Rc::new(Curves::EASE_IN),
                Rc::new(Curves::EASE_OUT),
                Rc::new(in_exp),
                Rc::new(out_exp),
            ],
        }
    }
}

impl CurvedTransition {
    /// x's easing.
    pub fn easing_x(mut self, easing: impl Curve + 'static) -> Self {
        self.easings[0] = Rc::new(easing);
        self
    }

    /// y's easing.
    pub fn easing_y(mut self, easing: impl Curve + 'static) -> Self {
        self.easings[1] = Rc::new(easing);
        self
    }

    /// Width's easing.
    pub fn easing_width(mut self, easing: impl Curve + 'static) -> Self {
        self.easings[2] = Rc::new(easing);
        self
    }

    /// Height's easing.
    pub fn easing_height(mut self, easing: impl Curve + 'static) -> Self {
        self.easings[3] = Rc::new(easing);
        self
    }

    fn plan(&self, target: [f32; 4]) -> Plan {
        let duration = self.base.duration.unwrap_or(TIMING_DURATION);
        let rect = std::array::from_fn(|i| {
            let curve = self.easings[i].clone();
            let step = Step::To(target[i], Timing { duration, curve }.into());
            delayed(self.base.delay, self.base.delay, vec![step])
        });
        Plan {
            rect,
            opacity: None,
        }
    }
}

/// Fades out (Reanimated's `FadeOut`, 300 ms) while it moves to the new place, then fades in there (`FadeIn`).
#[derive(Clone, Default)]
pub struct EntryExitTransition {
    base: Base,
}

impl EntryExitTransition {
    fn plan(&self, target: [f32; 4]) -> Plan {
        // `exitingV.getDuration()`: `FadeOut`'s, 300 ms unless set.
        let exiting = self.base.duration.unwrap_or(TIMING_DURATION);
        let opacity = vec![
            Step::To(0., timing(exiting)),
            Step::To(0., timing(Duration::ZERO)),
            Step::To(1., timing(TIMING_DURATION)),
        ];
        let moving = |target| {
            let steps = vec![Step::To(target, timing(exiting))];
            delayed(self.base.delay, self.base.delay + exiting, steps)
        };
        Plan {
            rect: target.map(moving),
            opacity: Some(delayed(self.base.delay, self.base.delay, opacity)),
        }
    }
}

base_builder!(
    LinearTransition => Linear,
    SequencedTransition => Sequenced,
    FadingTransition => Fading,
    JumpingTransition => Jumping,
    CurvedTransition => Curved,
    EntryExitTransition => EntryExit
);
