// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/layoutReanimation/
// defaultAnimations/{Fade.ts, Slide.ts, Zoom.ts, Bounce.ts}, animationBuilder/{BaseAnimationBuilder.ts,
// ComplexAnimationBuilder.ts} and src/Easing.ts (`quad`, `inOut`) @ 4.8.0 (9262dae6a2f9ac39aab74f31dc83ce1d4363292a).
// Copyright (c) 2016 Software Mansion. MIT, see third_party/reanimated/LICENSE.
//
// Each preset is one row of data (its tracks: a property, where it starts and the keyframes it passes, as Reanimated's
// `initialValues` and `animations`), and the builder's modifiers fill one `LayoutAnimation`. `Effects::from` turns it
// into a flutter_animate chain: one row per keyframe, so there is no second animation system. Keyframes compose as
// flutter_animate's nested effects do: a later keyframe of a scale or opacity multiplies by its ratio to the one
// before, a later move adds its difference. Reanimated's `withTiming` default (300 ms, `Easing.inOut(Easing.quad)`)
// and `withSpring` (`springify`) become each row's duration and curve; a spring row runs its spring from 0 to 1,
// sampled once (`SpringCurve`), for as long as the spring takes to settle. Changed: positions are offsets from the
// element's layout place, not absolute origins (`SlideInUp` starts one window height above its place, Reanimated at
// `-windowHeight`; `SlideOut*` ends one window away, Reanimated at least one window away from the window's edge);
// `withInitialValues` takes `Values` (opacity, translate x/y in pixels, scale). Dropped: presets that rotate, skew
// or scale one axis (`*Rotate`, Flip, Stretch, Roll, Pinwheel, LightSpeed, Rotate; GPUI's paint transform is uniform
// scale and translation), the `*EasyUp`/`*EasyDown` zooms (they need the element's height before layout),
// `withTiming`, `withCallback` and `reduceMotion` (set on the `Animate` or `Presence`), `randomDelay`, the
// `rotate` modifier, `restDisplacementThreshold`/`restSpeedThreshold` (no-ops in Reanimated 4). `duration` and
// `delay` take a `Duration` (Reanimated: milliseconds), through `BaseAnimationBuilder`, which the layout transitions
// (implicit/presets.rs) share.

use std::{rc::Rc, time::Duration};

use gpui::{Pixels, Point, px};
use web_time::Instant;

use super::{Delay, EffectRow, Effects, FadeEffect, MoveEffect, Reach, RowKind, ScaleEffect};
use crate::curves::Curve;
use crate::motion::{Motion, Spring, SpringForm};

/// Reanimated's entering and exiting presets, through the facade:
///
/// ```
/// use std::time::Duration;
/// use parallax_motion::{AnimationBuilder as _, BaseAnimationBuilder as _, Preset::*};
/// // In an app: the same items from `parallax::motion`.
/// let entering = FadeIn
///     .duration(Duration::from_millis(300))
///     .delay(Duration::from_millis(100))
///     .springify();
/// # let _ = entering;
/// ```
///
/// To add one: a variant and its row in `Preset::row`.
#[allow(
    missing_docs,
    reason = "each variant is the Reanimated preset of the same name"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    FadeIn,
    FadeInRight,
    FadeInLeft,
    FadeInUp,
    FadeInDown,
    FadeOut,
    FadeOutRight,
    FadeOutLeft,
    FadeOutUp,
    FadeOutDown,
    SlideInRight,
    SlideInLeft,
    SlideInUp,
    SlideInDown,
    SlideOutRight,
    SlideOutLeft,
    SlideOutUp,
    SlideOutDown,
    ZoomIn,
    ZoomInLeft,
    ZoomInRight,
    ZoomInUp,
    ZoomInDown,
    ZoomOut,
    ZoomOutLeft,
    ZoomOutRight,
    ZoomOutUp,
    ZoomOutDown,
    BounceIn,
    BounceInDown,
    BounceInUp,
    BounceInLeft,
    BounceInRight,
    BounceOut,
    BounceOutDown,
    BounceOutUp,
    BounceOutLeft,
    BounceOutRight,
}

/// A property a preset animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prop {
    Opacity,
    X,
    Y,
    Scale,
}

/// A value: a number (opacity, scale, pixels) plus a fraction of the window's size along the track's axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Amount {
    value: f32,
    window: f32,
}

const fn n(value: f32) -> Amount {
    Amount { value, window: 0. }
}

const fn window(window: f32) -> Amount {
    Amount { value: 0., window }
}

/// One property's animation: where it starts and the keyframes it passes, each with its share of the duration.
struct Track {
    prop: Prop,
    from: Amount,
    keyframes: &'static [(Amount, f32)],
}

/// How a preset's keyframes are timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pacing {
    /// By the builder: `duration`/`easing`, or `springify`; default 300 ms.
    Builder,
    /// Bounce: fixed `withTiming` keyframes, default 600 ms; the builder's easing and spring are ignored.
    Keyframes,
}

/// A track literal (a macro, so its keyframes live in the preset table).
macro_rules! track {
    ($prop:expr, $from:expr, $to:expr) => {
        Track {
            prop: $prop,
            from: $from,
            keyframes: $to,
        }
    };
}

/// Bounce's keyframe shares of the duration, in and out.
const IN: [f32; 4] = [0.55, 0.15, 0.15, 0.15];
const OUT: [f32; 4] = [0.15, 0.15, 0.15, 0.55];

impl Preset {
    /// The preset's tracks and timing: Reanimated's `initialValues` and `animations`. One row per preset.
    #[rustfmt::skip]
    fn row(self) -> (Pacing, &'static [Track]) {
        use Preset::*;
        use Prop::{Opacity, Scale, X, Y};
        use Pacing::{Builder as B, Keyframes as K};
        const ONE: f32 = 1.0;
        match self {
            FadeIn => (B, const { &[track!(Opacity, n(0.), &[(n(1.), ONE)])] }),
            FadeInRight => (B, const { &[track!(Opacity, n(0.), &[(n(1.), ONE)]), track!(X, n(25.), &[(n(0.), ONE)])] }),
            FadeInLeft => (B, const { &[track!(Opacity, n(0.), &[(n(1.), ONE)]), track!(X, n(-25.), &[(n(0.), ONE)])] }),
            FadeInUp => (B, const { &[track!(Opacity, n(0.), &[(n(1.), ONE)]), track!(Y, n(-25.), &[(n(0.), ONE)])] }),
            FadeInDown => (B, const { &[track!(Opacity, n(0.), &[(n(1.), ONE)]), track!(Y, n(25.), &[(n(0.), ONE)])] }),
            FadeOut => (B, const { &[track!(Opacity, n(1.), &[(n(0.), ONE)])] }),
            FadeOutRight => (B, const { &[track!(Opacity, n(1.), &[(n(0.), ONE)]), track!(X, n(0.), &[(n(25.), ONE)])] }),
            FadeOutLeft => (B, const { &[track!(Opacity, n(1.), &[(n(0.), ONE)]), track!(X, n(0.), &[(n(-25.), ONE)])] }),
            FadeOutUp => (B, const { &[track!(Opacity, n(1.), &[(n(0.), ONE)]), track!(Y, n(0.), &[(n(-25.), ONE)])] }),
            FadeOutDown => (B, const { &[track!(Opacity, n(1.), &[(n(0.), ONE)]), track!(Y, n(0.), &[(n(25.), ONE)])] }),
            SlideInRight => (B, const { &[track!(X, window(1.), &[(n(0.), ONE)])] }),
            SlideInLeft => (B, const { &[track!(X, window(-1.), &[(n(0.), ONE)])] }),
            SlideInUp => (B, const { &[track!(Y, window(-1.), &[(n(0.), ONE)])] }),
            SlideInDown => (B, const { &[track!(Y, window(1.), &[(n(0.), ONE)])] }),
            SlideOutRight => (B, const { &[track!(X, n(0.), &[(window(1.), ONE)])] }),
            SlideOutLeft => (B, const { &[track!(X, n(0.), &[(window(-1.), ONE)])] }),
            SlideOutUp => (B, const { &[track!(Y, n(0.), &[(window(-1.), ONE)])] }),
            SlideOutDown => (B, const { &[track!(Y, n(0.), &[(window(1.), ONE)])] }),
            ZoomIn => (B, const { &[track!(Scale, n(0.), &[(n(1.), ONE)])] }),
            ZoomInLeft => (B, const { &[track!(X, window(-1.), &[(n(0.), ONE)]), track!(Scale, n(0.), &[(n(1.), ONE)])] }),
            ZoomInRight => (B, const { &[track!(X, window(1.), &[(n(0.), ONE)]), track!(Scale, n(0.), &[(n(1.), ONE)])] }),
            ZoomInUp => (B, const { &[track!(Y, window(-1.), &[(n(0.), ONE)]), track!(Scale, n(0.), &[(n(1.), ONE)])] }),
            ZoomInDown => (B, const { &[track!(Y, window(1.), &[(n(0.), ONE)]), track!(Scale, n(0.), &[(n(1.), ONE)])] }),
            ZoomOut => (B, const { &[track!(Scale, n(1.), &[(n(0.), ONE)])] }),
            ZoomOutLeft => (B, const { &[track!(X, n(0.), &[(window(-1.), ONE)]), track!(Scale, n(1.), &[(n(0.), ONE)])] }),
            ZoomOutRight => (B, const { &[track!(X, n(0.), &[(window(1.), ONE)]), track!(Scale, n(1.), &[(n(0.), ONE)])] }),
            ZoomOutUp => (B, const { &[track!(Y, n(0.), &[(window(-1.), ONE)]), track!(Scale, n(1.), &[(n(0.), ONE)])] }),
            ZoomOutDown => (B, const { &[track!(Y, n(0.), &[(window(1.), ONE)]), track!(Scale, n(1.), &[(n(0.), ONE)])] }),
            BounceIn => (K, const { &[track!(Scale, n(0.), &[(n(1.2), IN[0]), (n(0.9), IN[1]), (n(1.1), IN[2]), (n(1.), IN[3])])] }),
            BounceInDown => (K, const { &[track!(Y, window(1.), &[(n(-20.), IN[0]), (n(10.), IN[1]), (n(-10.), IN[2]), (n(0.), IN[3])])] }),
            BounceInUp => (K, const { &[track!(Y, window(-1.), &[(n(20.), IN[0]), (n(-10.), IN[1]), (n(10.), IN[2]), (n(0.), IN[3])])] }),
            BounceInLeft => (K, const { &[track!(X, window(-1.), &[(n(20.), IN[0]), (n(-10.), IN[1]), (n(10.), IN[2]), (n(0.), IN[3])])] }),
            BounceInRight => (K, const { &[track!(X, window(1.), &[(n(-20.), IN[0]), (n(10.), IN[1]), (n(-10.), IN[2]), (n(0.), IN[3])])] }),
            BounceOut => (K, const { &[track!(Scale, n(1.), &[(n(1.1), OUT[0]), (n(0.9), OUT[1]), (n(1.2), OUT[2]), (n(0.), OUT[3])])] }),
            BounceOutDown => (K, const { &[track!(Y, n(0.), &[(n(-10.), OUT[0]), (n(10.), OUT[1]), (n(-20.), OUT[2]), (window(1.), OUT[3])])] }),
            BounceOutUp => (K, const { &[track!(Y, n(0.), &[(n(10.), OUT[0]), (n(-10.), OUT[1]), (n(20.), OUT[2]), (window(-1.), OUT[3])])] }),
            BounceOutLeft => (K, const { &[track!(X, n(0.), &[(n(10.), OUT[0]), (n(-10.), OUT[1]), (n(20.), OUT[2]), (window(-1.), OUT[3])])] }),
            BounceOutRight => (K, const { &[track!(X, n(0.), &[(n(-10.), OUT[0]), (n(10.), OUT[1]), (n(-20.), OUT[2]), (window(1.), OUT[3])])] }),
        }
    }
}

/// Values to start from instead of a preset's (Reanimated's `withInitialValues`); `None` keeps the preset's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values {
    /// Opacity.
    pub opacity: Option<f32>,
    /// Horizontal offset from the element's place.
    pub translate_x: Option<Pixels>,
    /// Vertical offset from the element's place.
    pub translate_y: Option<Pixels>,
    /// Scale.
    pub scale: Option<f32>,
}

impl Values {
    fn get(&self, prop: Prop) -> Option<Amount> {
        match prop {
            Prop::Opacity => self.opacity.map(n),
            Prop::X => self.translate_x.map(|x| n(f32::from(x))),
            Prop::Y => self.translate_y.map(|y| n(f32::from(y))),
            Prop::Scale => self.scale.map(n),
        }
    }
}

/// Which function drives a preset (Reanimated's `type`: `withTiming` unless `springify` was called).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Driven {
    /// `withTiming`.
    #[default]
    Timing,
    /// `withSpring`.
    Spring,
}

/// A preset with its modifiers (Reanimated's `ComplexAnimationBuilder` instance). Turn it into a chain with
/// `Effects::from`, or pass it to [`Chain::add_effects`](super::Chain::add_effects) or a [`Presence`](super::Presence).
#[derive(Clone)]
pub struct LayoutAnimation {
    /// The preset.
    pub preset: Preset,
    /// `durationV` (the timing's duration, or with `springify` the spring's perceptual duration) and `delayV`.
    pub base: Base,
    /// `easingV` (timing only; default `Easing.inOut(Easing.quad)`).
    pub easing: Option<Rc<dyn Curve>>,
    /// Timing or spring.
    pub driven: Driven,
    /// `dampingV`.
    pub damping: Option<f32>,
    /// `dampingRatioV`.
    pub damping_ratio: Option<f32>,
    /// `massV`.
    pub mass: Option<f32>,
    /// `stiffnessV`.
    pub stiffness: Option<f32>,
    /// `overshootClampingV`.
    pub overshoot_clamping: Option<bool>,
    /// `energyThresholdV`.
    pub energy_threshold: Option<f32>,
    /// `initialValues`.
    pub initial: Values,
}

impl From<Preset> for LayoutAnimation {
    fn from(preset: Preset) -> Self {
        LayoutAnimation {
            preset,
            base: Base::default(),
            easing: None,
            driven: Driven::Timing,
            damping: None,
            damping_ratio: None,
            mass: None,
            stiffness: None,
            overshoot_clamping: None,
            energy_threshold: None,
            initial: Values::default(),
        }
    }
}

/// Reanimated's `withTiming` default duration (`BaseAnimationBuilder.getDuration`'s 300 ms): every entering, exiting
/// and layout preset that names none.
pub const TIMING_DURATION: Duration = Duration::from_millis(300);

/// `durationV` and `delayV`, the fields of Reanimated's `BaseAnimationBuilder`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Base {
    /// The duration (`None`: the preset's default).
    pub duration: Option<Duration>,
    /// How long to wait before starting.
    pub delay: Duration,
}

/// Reanimated's `BaseAnimationBuilder` modifiers, shared by the entering and exiting presets ([`Preset`],
/// [`LayoutAnimation`]) and the layout transitions (`LinearTransition`, …). `Output` is what a modifier returns: a
/// [`Preset`] becomes a [`LayoutAnimation`].
pub trait BaseAnimationBuilder: Sized {
    /// What the modifiers return.
    type Output;

    /// Changes the base fields with `edit`.
    fn edit_base(self, edit: impl FnOnce(&mut Base)) -> Self::Output;

    /// `duration(ms)`.
    fn duration(self, duration: Duration) -> Self::Output {
        self.edit_base(|base| base.duration = Some(duration))
    }

    /// `delay(ms)`.
    fn delay(self, delay: Duration) -> Self::Output {
        self.edit_base(|base| base.delay = delay)
    }
}

impl BaseAnimationBuilder for LayoutAnimation {
    type Output = LayoutAnimation;

    fn edit_base(mut self, edit: impl FnOnce(&mut Base)) -> LayoutAnimation {
        edit(&mut self.base);
        self
    }
}

impl BaseAnimationBuilder for Preset {
    type Output = LayoutAnimation;

    fn edit_base(self, edit: impl FnOnce(&mut Base)) -> LayoutAnimation {
        LayoutAnimation::from(self).edit_base(edit)
    }
}

/// Reanimated's `ComplexAnimationBuilder` modifiers, on a [`Preset`] or a [`LayoutAnimation`].
pub trait AnimationBuilder: Into<LayoutAnimation> {
    /// Changes the animation with `edit`.
    fn edit(self, edit: impl FnOnce(&mut LayoutAnimation)) -> LayoutAnimation {
        let mut animation = self.into();
        edit(&mut animation);
        animation
    }

    /// `easing(curve)` (timing only).
    fn easing(self, curve: impl Curve + 'static) -> LayoutAnimation {
        self.edit(|a| a.easing = Some(Rc::new(curve)))
    }

    /// `springify()`: run on a spring. As in Reanimated, it clears an earlier `duration`; a later `duration` is the
    /// spring's perceptual duration.
    fn springify(self) -> LayoutAnimation {
        self.edit(|a| {
            a.base.duration = None;
            a.driven = Driven::Spring;
        })
    }

    /// `damping(value)`.
    fn damping(self, damping: f32) -> LayoutAnimation {
        self.edit(|a| a.damping = Some(damping))
    }

    /// `dampingRatio(value)`.
    fn damping_ratio(self, damping_ratio: f32) -> LayoutAnimation {
        self.edit(|a| a.damping_ratio = Some(damping_ratio))
    }

    /// `mass(value)`.
    fn mass(self, mass: f32) -> LayoutAnimation {
        self.edit(|a| a.mass = Some(mass))
    }

    /// `stiffness(value)`.
    fn stiffness(self, stiffness: f32) -> LayoutAnimation {
        self.edit(|a| a.stiffness = Some(stiffness))
    }

    /// `overshootClamping(value)`.
    fn overshoot_clamping(self, overshoot_clamping: bool) -> LayoutAnimation {
        self.edit(|a| a.overshoot_clamping = Some(overshoot_clamping))
    }

    /// `energyThreshold(value)`.
    fn energy_threshold(self, energy_threshold: f32) -> LayoutAnimation {
        self.edit(|a| a.energy_threshold = Some(energy_threshold))
    }

    /// `withInitialValues(values)`.
    fn with_initial_values(self, values: Values) -> LayoutAnimation {
        self.edit(|a| a.initial = values)
    }
}

impl AnimationBuilder for Preset {}
impl AnimationBuilder for LayoutAnimation {}

/// Bounce's `getDuration` default.
const BOUNCE_DURATION: Duration = Duration::from_millis(600);

/// Reanimated's `withTiming` default easing, `Easing.inOut(Easing.quad)`.
pub fn in_out_quad(t: f32) -> f32 {
    let quad = |t: f32| t * t;
    if t < 0.5 {
        quad(t * 2.) / 2.
    } else {
        1. - quad((1. - t) * 2.) / 2.
    }
}

impl LayoutAnimation {
    /// The spring `springify` runs: Reanimated's config defaults with this builder's values.
    pub fn spring(&self) -> Spring {
        let base = match self.base.duration {
            Some(_) => Spring::GENTLE_WITH_DURATION,
            None => Spring::GENTLE,
        };
        let mass = self.mass.unwrap_or(base.mass);
        let form = match (base.form, self.base.duration) {
            (SpringForm::Duration { damping_ratio, .. }, Some(duration)) => SpringForm::Duration {
                duration,
                damping_ratio: self.damping_ratio.unwrap_or(damping_ratio),
            },
            (SpringForm::Physical { stiffness, damping }, _) => {
                let stiffness = self.stiffness.unwrap_or(stiffness);
                // A ratio with no duration is damping for the stiffness: `c = 2ζ√(km)`.
                let damping = self.damping.unwrap_or_else(|| match self.damping_ratio {
                    Some(ratio) => 2. * ratio * (stiffness * mass).sqrt(),
                    None => damping,
                });
                SpringForm::Physical { stiffness, damping }
            }
            // `base` is the physical preset when no duration is given.
            (form @ SpringForm::Duration { .. }, None) => form,
        };
        Spring {
            form,
            mass,
            overshoot_clamping: self.overshoot_clamping.unwrap_or(base.overshoot_clamping),
            energy_threshold: self.energy_threshold.unwrap_or(base.energy_threshold),
        }
    }
}

impl From<LayoutAnimation> for Effects {
    /// One row per keyframe of each track, all starting after `delay`.
    fn from(animation: LayoutAnimation) -> Effects {
        let (timing, tracks) = animation.preset.row();
        let (duration, curve): (Duration, Rc<dyn Curve>) = match (timing, animation.driven) {
            (Pacing::Keyframes, _) => (
                animation.base.duration.unwrap_or(BOUNCE_DURATION),
                Rc::new(in_out_quad),
            ),
            (Pacing::Builder, Driven::Timing) => (
                animation.base.duration.unwrap_or(TIMING_DURATION),
                animation
                    .easing
                    .clone()
                    .unwrap_or_else(|| Rc::new(in_out_quad)),
            ),
            (Pacing::Builder, Driven::Spring) => {
                let curve = SpringCurve::new(animation.spring());
                (curve.duration(), Rc::new(curve))
            }
        };
        let mut rows = Vec::new();
        for track in tracks {
            let mut from = animation.initial.get(track.prop).unwrap_or(track.from);
            let mut at = animation.base.delay;
            for (index, &(to, share)) in track.keyframes.iter().enumerate() {
                let length = duration.mul_f32(share);
                let effect = keyframe(track.prop, index == 0, from, to);
                rows.push(EffectRow {
                    kind: RowKind::Draw(effect),
                    delay: Some(Delay::After(at)),
                    duration: Some(length),
                    curve: Some(curve.clone()),
                });
                at += length;
                from = to;
            }
        }
        Effects { rows }
    }
}

impl From<Preset> for Effects {
    fn from(preset: Preset) -> Effects {
        LayoutAnimation::from(preset).into()
    }
}

/// The effect of one keyframe from `from` to `to`. The first keyframe draws the property from `from`; a later one,
/// nested around the earlier ones, multiplies (opacity, scale) or adds (moves) what changes after them.
fn keyframe(prop: Prop, first: bool, from: Amount, to: Amount) -> Rc<dyn super::Effect> {
    let ratio = |from: Amount, to: Amount| match first || from.value == 0. {
        true => (from.value, to.value),
        false => (1., to.value / from.value),
    };
    // A move's amount along its axis.
    let reach = |a: Amount| match prop {
        Prop::X => Reach {
            px: Point::new(px(a.value), Pixels::ZERO),
            window: Point::new(a.window, 0.),
        },
        Prop::Opacity | Prop::Scale | Prop::Y => Reach {
            px: Point::new(Pixels::ZERO, px(a.value)),
            window: Point::new(0., a.window),
        },
    };
    match prop {
        Prop::Opacity => {
            let (begin, end) = ratio(from, to);
            Rc::new(FadeEffect { begin, end })
        }
        Prop::Scale => {
            let (begin, end) = ratio(from, to);
            Rc::new(ScaleEffect::new(Some(begin), Some(end)))
        }
        Prop::X | Prop::Y => {
            let (begin, end) = match first {
                true => (from, to),
                false => (
                    n(0.),
                    Amount {
                        value: to.value - from.value,
                        window: to.window - from.window,
                    },
                ),
            };
            Rc::new(MoveEffect {
                begin: reach(begin),
                end: reach(end),
            })
        }
    }
}

/// A spring from 0 to 1 as a curve (Reanimated's `withSpring` in a chain row): parallax-motion's spring, sampled once
/// at 240 Hz until it rests; its [`duration`](Self::duration) is how long that takes.
#[derive(Clone, Debug)]
pub struct SpringCurve {
    samples: Rc<[f32]>,
}

/// The sampling step (240 Hz) and the longest spring sampled (10 s).
const SAMPLE: Duration = Duration::from_micros(4167);
const MAX_SAMPLES: usize = 2400;

impl SpringCurve {
    /// Runs `spring` from 0 to 1 with no starting velocity.
    pub fn new(spring: Spring) -> Self {
        let mut motion = Motion::new(0.0_f32);
        motion.to(1.0, spring);
        let start = Instant::now();
        let mut samples = vec![0.0];
        let mut elapsed = Duration::ZERO;
        motion.tick(start, false);
        while samples.len() < MAX_SAMPLES {
            elapsed += SAMPLE;
            let moving = motion.tick(start + elapsed, false);
            samples.push(motion.value());
            if !moving {
                break;
            }
        }
        SpringCurve {
            samples: samples.into(),
        }
    }

    /// How long the spring takes to rest.
    pub fn duration(&self) -> Duration {
        SAMPLE * (self.samples.len().saturating_sub(1)) as u32
    }
}

impl Curve for SpringCurve {
    fn transform_internal(&self, t: f32) -> f32 {
        let last = self.samples.len().saturating_sub(1);
        let at = t.clamp(0., 1.) * last as f32;
        let index = (at.floor() as usize).min(last);
        let next = (index + 1).min(last);
        let (a, b) = (self.samples[index], self.samples[next]);
        a + (b - a) * (at - index as f32)
    }
}
