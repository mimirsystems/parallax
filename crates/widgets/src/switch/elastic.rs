// Ported from the owner's design: widgets.tsx `Toggle` and ultra.css `.ur-toggle*` (a 92 × 52 capsule, 5 px padding,
// a 42 px knob, the knob widening on press, an overshooting move and a squash on arrival, the track colour fading).
// Changed ("calmer", owner, 2026-12-04, as on the elastic slider): no overshoot on the move (a critically damped
// spring instead of `cubic-bezier(.3,1.55,.5,1)`), the knob stretches with speed up to 12% instead of a 30% squash
// keyframe, and it stretches in width only, so its inset to the track stays equal in every frame. Added: the knob
// follows a dragging finger (the owner's touch physics, touch-physics.ts `springStep`) and snaps to the nearer side
// with its velocity carried; the colour follows the knob a beat later (Overlap); keyboard, focus ring, disabled; a
// fixed-step clock for sub-frame replay; every part on whole device pixels; every size derived ([`GEOMETRY`]).

//! The elastic switch: on or off, the owner's toggle made calmer. Its motion is a pure model ([`SwitchModel`])
//! advanced by an explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure
//! function ([`switch_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, Toggled, TouchDragKind, Window,
    canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::fluid::{Width, fitted_line};
use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, dev, elastic_font, even, even_const,
    kick_for, rect, rule, spring_for,
};
use crate::text_field::elastic::text_width;
use crate::theme_tokens::ColorTokens;
use crate::{TouchHold, TouchPointer, on_touch_pointer};

/// The switch's base numbers. Every default in [`SwitchMetrics`] and [`SwitchTuning`] derives from these: change a
/// base, call [`SwitchMetrics::derive`], and every size hanging off it follows. The structural rules (equal inset on
/// all sides and both ends, one centre line, concentric radii, even sizes on whole pixels) hold for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x (shared with the slider).
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio: the track's height under the target and its width over its height.
    pub phi: f32,
    /// Line-height ratio for the label row (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Label font size, px (owner's .ur-toggle-label 14 px).
    pub font: f32,
    /// The knob's spring to its side: damping ratio (1: no bounce, owner's Encouraged #13).
    pub settle_zeta: f32,
    /// The knob's settling time, s (Material medium 300 ms; the owner's track fade .3 s).
    pub settle_time: f32,
    /// The stretch spring's damping ratio (0.7: the squash may overshoot, damped).
    pub stretch_zeta: f32,
    /// The stretch spring's settling time, s (Material short 200 ms).
    pub stretch_time: f32,
    /// Most the knob stretches with speed (owner's Encouraged #5: 12%).
    pub stretch_max: f32,
    /// Peak squash on every toggle (4%, just over the ~3% Weber fraction for length).
    pub squash: f32,
    /// The colour's lag behind the knob, s (Overlap: the owner's 70–120 ms staggers).
    pub detail_lag_time: f32,
    /// Least contrast for the state's parts (WCAG 1.4.11 non-text contrast 3:1).
    pub contrast: f32,
}

impl SwitchBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        settle_zeta: 1.,
        settle_time: 0.3,
        stretch_zeta: 0.7,
        stretch_time: 0.2,
        stretch_max: 0.12,
        squash: 0.04,
        detail_lag_time: 0.1,
        contrast: 3.,
    };
}

impl Default for SwitchBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px. Every field's default is derived from [`SwitchBase`] ([`SwitchMetrics::derive`]); the formula
/// and reason of each is its row in [`geometry`]. The knob's diameter and travel are not fields: they follow from the
/// track and the inset, so the inset is equal on every side for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchMetrics {
    /// The base numbers these were derived from (the harness compares each field with `derive(base)`).
    pub base: SwitchBase,
    /// Row height: T = 44, the touch target; the whole row takes the press.
    pub height: f32,
    /// Track height: even(T/φ) = 28.
    pub track_h: f32,
    /// Track width: even(track_h·φ) = 46.
    pub track_w: f32,
    /// The knob's inset from the track on all four sides: u = 2 (iOS's 2 pt).
    pub inset: f32,
    /// The knob's width while pressed: knob_d + u = 26 (8%, under #5's 12%).
    pub press_w: f32,
    /// Focus ring width: u = 2 (the owner's outline 2 px).
    pub ring_w: f32,
    /// Gap between the track and the focus ring: 2u = 4 (the owner's outline-offset 4 px).
    pub ring_gap: f32,
    /// Label font size: base font = 14.
    pub font: f32,
    /// Label row height: even(font·line) = 20.
    pub label_row: f32,
}

impl SwitchMetrics {
    /// Every size from `b`.
    pub const fn derive(b: SwitchBase) -> Self {
        let track_h = even_const(b.target / b.phi);
        let inset = b.u;
        Self {
            base: b,
            height: b.target,
            track_h,
            track_w: even_const(track_h * b.phi),
            inset,
            press_w: track_h - 2. * inset + b.u,
            ring_w: b.u,
            ring_gap: 2. * b.u,
            font: b.font,
            label_row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`SwitchBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(SwitchBase::DEFAULT);

    /// The knob's diameter: track_h − 2·inset (structural: equal inset above and below).
    pub fn knob_d(&self) -> f32 {
        self.track_h - 2. * self.inset
    }

    /// The knob's travel at rest: track_w − 2·inset − knob_d (structural: equal inset at both ends).
    pub fn travel(&self) -> f32 {
        (self.track_w - 2. * self.inset - self.knob_d()).max(0.)
    }

    /// The least room between the label and the track: ring_gap + ring_w = 6, so the focus ring never touches the
    /// label.
    pub fn label_gap(&self) -> f32 {
        self.ring_gap + self.ring_w
    }

    /// A labelled row's least width: one target (T) of label (an ellipsis and a few letters), the gap and the track.
    pub fn min_row(&self) -> f32 {
        self.height + self.label_gap() + self.track_w
    }
}

impl Default for SwitchMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers. Every default is derived from the metrics and their base ([`SwitchTuning::derive`]); the
/// harness tunes them live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchTuning {
    /// Most the knob stretches with speed: base stretch max.
    pub stretch_max: f32,
    /// Speed (px/s) per unit of stretch: travel·ω/e / stretch max, so a tap's peak speed gives the full stretch.
    pub stretch_speed: f32,
    /// The knob's width while pressed, a multiple of its diameter: press_w / knob_d.
    pub press: f32,
    /// The knob's spring to its side: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The stretch spring: (ω², 2ζω) from stretch ζ and time.
    pub stretch_spring: (f32, f32),
    /// Velocity kicked into the stretch on every toggle, per second: peaks the squash at base squash.
    pub release_squash: f32,
    /// The colour's follow spring, ζ = 1, ω = 2/lag: it settles a beat after the knob (Overlap).
    pub detail: (f32, f32),
    /// Pointer travel before the finger owns the knob, px: u (Flutter kPrecisePointerPanSlop 2.0).
    pub slop: f32,
}

impl SwitchTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &SwitchMetrics) -> Self {
        let b = m.base;
        let settle = spring_for(b.settle_zeta, b.settle_time);
        let stretch_spring = spring_for(b.stretch_zeta, b.stretch_time);
        // A critically damped move across the travel peaks at travel·ω/e px/s.
        let tap_peak = m.travel() * settle.0.sqrt() / std::f32::consts::E;
        Self {
            stretch_max: b.stretch_max,
            stretch_speed: tap_peak / b.stretch_max,
            press: m.press_w / m.knob_d(),
            settle,
            stretch_spring,
            release_squash: kick_for(b.squash, b.stretch_zeta, stretch_spring.0),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            slop: b.u,
        }
    }

    /// The calmer feel: derived from [`SwitchMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SwitchMetrics::DESIGN)
    }
}

impl Default for SwitchTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic switch's defaults in the theme (`theme.parts.elastic_switch`): a brand sets them app-wide; an
/// instance's `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSwitchTokens {
    /// Sizes.
    pub metrics: SwitchMetrics,
    /// The feel.
    pub tuning: SwitchTuning,
}

/// The switch's geometry table for `m` and `t`: every size, position, gap, radius and timing, derived. Add a row per
/// new dimension; the harness shows a part's rows (J), compares each with the row of the derived defaults and checks
/// every measured row in every recorded frame.
pub fn geometry(m: &SwitchMetrics, t: &SwitchTuning) -> Vec<Rule> {
    let b = &m.base;
    vec![
        rule(
            "base",
            "u (grid unit)",
            b.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the slider).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "base",
            "target",
            b.target,
            "T = 44",
            "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). The whole row takes the press.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "row",
            "row height",
            m.height,
            "h = T",
            "The row is the touch target; the track runs on its centre line.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "track",
            "track height",
            m.track_h,
            "track_h = even(T / φ) = even(27.19)",
            "Golden ratio below the touch target; even, so it centres on a whole pixel. Near iOS 31 and Material 32.",
            When::Always,
            Measure::Height("track"),
        ),
        rule(
            "track",
            "track width",
            m.track_w,
            "track_w = even(track_h · φ) = even(45.3)",
            "Golden ratio (iOS's 51 × 31 is 1.65); ≥ T, so the track alone meets the 44 px target across.",
            When::Always,
            Measure::Width("track"),
        ),
        rule(
            "track",
            "track radius",
            m.track_h / 2.,
            "track_r = track_h / 2",
            "A capsule: owner's Avoid #1 allows it, a switch track is a real capsule (the owner's radius 26 on 52). Avoid #8: no border.",
            When::Always,
            Measure::Radius("track"),
        ),
        rule(
            "knob",
            "inset",
            m.inset,
            "inset = u",
            "Equal on all four sides and at both ends. One grid unit (iOS's 2 pt); the owner's 5 px on 52 scaled to 28 is 2.7, the grid takes 2.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "knob",
            "knob diameter",
            m.knob_d(),
            "knob_d = track_h − 2·inset (structural)",
            "Fills the track less the inset; equals the slider's knob (24): one knob size across the widgets.",
            When::Rest,
            Measure::Width("knob"),
        ),
        rule(
            "knob",
            "knob height",
            m.knob_d(),
            "knob_h = knob_d, every frame",
            "The knob stretches in width only, so the inset above and below never changes (no sliver, no gap).",
            When::Always,
            Measure::Height("knob"),
        ),
        rule(
            "knob",
            "knob radius",
            m.knob_d() / 2.,
            "knob_r = track_r − inset",
            "Concentric radii: the knob's curve runs parallel to the track's. A circle at rest (owner's Avoid #16: no squircle).",
            When::Rest,
            Measure::Radius("knob"),
        ),
        rule(
            "knob",
            "inset above",
            m.inset,
            "knob_top − track_top = inset",
            "Equal inset, every frame.",
            When::Always,
            Measure::Distance(("track", Side::Top), ("knob", Side::Top)),
        ),
        rule(
            "knob",
            "inset below",
            m.inset,
            "track_bottom − knob_bottom = inset",
            "Equal inset, every frame.",
            When::Always,
            Measure::Distance(("knob", Side::Bottom), ("track", Side::Bottom)),
        ),
        rule(
            "knob",
            "knob centred on track",
            0.,
            "knob_cy − track_cy = 0",
            "Shared centre line, every frame (both heights even about one whole-pixel centre).",
            When::Always,
            Measure::Distance(("track", Side::CentreY), ("knob", Side::CentreY)),
        ),
        rule(
            "knob",
            "inset at the off end",
            m.inset,
            "knob_left − track_left = inset",
            "The same inset as above and below.",
            When::RestAtMin,
            Measure::Distance(("track", Side::Left), ("knob", Side::Left)),
        ),
        rule(
            "knob",
            "inset at the on end",
            m.inset,
            "track_right − knob_right = inset",
            "Identical to the off end.",
            When::RestAtMax,
            Measure::Distance(("knob", Side::Right), ("track", Side::Right)),
        ),
        rule(
            "knob",
            "travel",
            m.travel(),
            "travel = track_w − 2·inset − knob_w (structural)",
            "The knob's left edge runs inset + p·travel: at p = 0 and 1 it sits one inset from the end, whatever its stretch.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "knob",
            "press width",
            m.press_w,
            "knob_d + u (8%)",
            "The owner's press (knob scale 1.16 × .88) made calmer: wider by one grid unit, height kept. Owner's Encouraged #4 (0.97 press scale) skipped: physics owns the knob.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "label",
            "font size",
            m.font,
            "font = 14",
            "Owner's design (.ur-toggle-label 14 px). Owner's Avoid #4: no negative kerning; Avoid #18/#20: sentence case, no period.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "label",
            "label row",
            m.label_row,
            "even(font·√2)",
            "As the slider's label: inside the 1.3–1.5 UI line-height band, on an even pixel.",
            When::Always,
            Measure::Height("label"),
        ),
        rule(
            "label",
            "label centred on track",
            0.,
            "label_cy − track_cy = 0",
            "One centre line for the row (line boxes, both even).",
            When::Always,
            Measure::Distance(("track", Side::CentreY), ("label", Side::CentreY)),
        ),
        rule(
            "ring",
            "focus ring offset",
            m.ring_gap + m.ring_w,
            "track_left − ring_left = gap + width = 2u + u",
            "Owner's design (:focus-visible outline 2 px, offset 4 px). Keyboard focus only (WCAG 2.4.7).",
            When::Always,
            Measure::Distance(("ring", Side::Left), ("track", Side::Left)),
        ),
        rule(
            "ring",
            "focus ring radius",
            m.track_h / 2. + m.ring_gap + m.ring_w,
            "ring_r = track_r + gap + width",
            "Concentric radii: the ring's curve runs parallel to the track's.",
            When::Always,
            Measure::Radius("ring"),
        ),
        rule(
            "colour",
            "contrast",
            b.contrast,
            "off track: first of secondary, input, ring, muted-fg with ≥ 3:1 on the surface; knob: the higher of background/foreground on its track",
            "WCAG 1.4.11 non-text contrast 3:1. Owner's Avoid #7: on/off by colour role, never opacity; disabled uses the muted roles (WCAG exempts it), not opacity.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph, never teleport",
            0.,
            "position, width and colour are springs; inputs retarget them",
            "Owner's baseline: morph over teleport. The knob travels and stretches, the colours interpolate, an interruption retargets from the current position and velocity. No glyph, so nothing to crossfade (#18).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ζ",
            b.settle_zeta,
            "ζ = 1 (critically damped)",
            "Owner's Encouraged #13: no bounce; replaces the owner's overshooting cubic-bezier(.3,1.55,.5,1).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle time",
            b.settle_time,
            "t = 0.3 s; ω = 5.83/t",
            "Material medium duration 300 ms; the owner's track fade .3 s. Same as the slider.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle spring",
            t.settle.0,
            "k = ω²",
            "From settle ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle damping",
            t.settle.1,
            "c = 2ζω",
            "From settle ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch max",
            t.stretch_max,
            "12%",
            "Owner's Encouraged #5: stretch knobs 12% with speed (width only: the inset holds).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch speed",
            t.stretch_speed,
            "travel·ω/e / 12%",
            "A critically damped tap peaks at travel·ω/e px/s: the tap reaches the full 12% at its fastest, a slow drag less.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch ζ, time",
            b.stretch_time,
            "ζ = 0.7, t = 0.2 s",
            "Material short duration 200 ms; overshoot only where it is the point (the squash), damped. Same as the slider.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch spring",
            t.stretch_spring.0,
            "k = ω², ω = 4/(ζ·t)",
            "From stretch ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch damping",
            t.stretch_spring.1,
            "c = 2ζω",
            "From stretch ζ and time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "press",
            t.press,
            "press_w / knob_d",
            "The press width as a stretch.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "release squash",
            b.squash,
            "peak 4% narrower",
            "The owner's ur-squash keyframe (1.3, .78) made calmer: ~3% Weber fraction, felt not a wobble. Kicked on every toggle.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "squash kick",
            t.release_squash,
            "v0 for the 4% peak",
            "From release squash and the stretch spring.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "colour lag",
            b.detail_lag_time,
            "2/ω = 0.1 s, ζ = 1",
            "Overlap: the knob (body) moves first, the track colour follows a beat later; the owner's staggers are 70–120 ms. Morph: the colour interpolates.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "colour follow",
            t.detail.0,
            "k = (2/lag)²",
            "From colour lag.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "drag slop",
            t.slop,
            "u = 2 px",
            "Flutter kPrecisePointerPanSlop 2.0: past it the finger owns the knob; under it a release is a tap.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            0.,
            "none",
            "Owner's Encouraged #19 NOT applied: the knob lives inside its track; banding past an end would break the equal inset. The owner decides.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// Whether `rule` holds for `model` now. Rest at min is at rest off; at max, at rest on.
pub fn applies(rule: &Rule, model: &SwitchModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && !model.on(),
        When::RestAtMax => rest && model.on(),
        When::Shown | When::Spec => false,
    }
}

/// Who moves the knob: its spring toward a side, or a pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A pointer is down. Until it moves past the slop the knob keeps springing toward `was` (a tap); past it, the
    /// finger owns the knob.
    Held {
        /// The value when the pointer went down.
        was: bool,
        /// Where it went down, px.
        press: f32,
        /// Where it is now, px.
        raw: f32,
        /// Whether the finger owns the knob.
        grip: Grip,
    },
    /// The knob springs toward a side.
    Free {
        /// The value.
        on: bool,
    },
}

/// A held pointer's hold on the knob.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// Not past the slop yet: the release is a tap.
    Waiting,
    /// Past it: the knob is `from_x + (raw − from_raw)`, so it follows the finger from where it was.
    Dragging {
        /// Knob position when the drag began, px.
        from_x: f32,
        /// Pointer position when the drag began, px.
        from_raw: f32,
    },
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwitchInput {
    /// A pointer went down at `raw` px along the row.
    Press(f32),
    /// The held pointer moved to `raw` px.
    Move(f32),
    /// The pointer let go.
    Release,
    /// Keys or the app set the value.
    Set(bool),
    /// The knob's travel became this many px.
    Width(f32),
}

/// The switch's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchModel {
    /// The feel.
    pub tuning: SwitchTuning,
    /// The knob's travel, px.
    pub width: f32,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// Who moves the knob.
    pub hold: Hold,
    /// The knob along its travel, px.
    pub x: SpringState,
    /// The knob's width stretch (1 = round).
    pub stretch: SpringState,
    /// Where the colour is along the travel, px (0 off colour, `width` on colour).
    pub tint: SpringState,
    /// Filtered knob speed, px/s.
    pub velocity: f32,
}

impl SwitchModel {
    /// At rest `on` or off, at time `t`.
    pub fn new(on: bool, t: f64) -> Self {
        let at_rest = |x| SpringState { x, v: 0. };
        Self {
            tuning: SwitchTuning::calm(),
            width: 0.,
            time: t,
            hold: Hold::Free { on },
            x: at_rest(0.),
            stretch: at_rest(1.),
            tint: at_rest(0.),
            velocity: 0.,
        }
    }

    /// The value: where it rests, or was when the pointer went down.
    pub fn on(&self) -> bool {
        match self.hold {
            Hold::Held { was, .. } => was,
            Hold::Free { on } => on,
        }
    }

    /// The knob's position, 0 off to 1 on.
    pub fn fraction(&self) -> f32 {
        if self.width > 0. {
            (self.x.x / self.width).clamp(0., 1.)
        } else {
            f32::from(u8::from(self.on()))
        }
    }

    /// The colour's position, 0 off colour to 1 on colour.
    pub fn tint(&self) -> f32 {
        if self.width > 0. {
            (self.tint.x / self.width).clamp(0., 1.)
        } else {
            f32::from(u8::from(self.on()))
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let home = match self.hold {
            Hold::Held { .. } => return true,
            Hold::Free { on } => f32::from(u8::from(on)) * self.width,
        };
        !(rest(&self.x, home)
            && rest(&self.stretch, 1.)
            && rest(&self.tint, home)
            && self.velocity == 0.)
    }

    /// Steps the springs up to `t` (whole steps; the rest waits for the next call).
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input.
    pub fn apply(&mut self, timed: Timed<SwitchInput>) {
        self.advance_to(timed.t);
        let squash = self.tuning.release_squash;
        // (hold, input) → next hold. Every input retargets the springs from where they are: nothing jumps.
        match (self.hold, timed.input) {
            (Hold::Free { on }, SwitchInput::Press(raw)) => {
                self.hold = Hold::Held {
                    was: on,
                    press: raw,
                    raw,
                    grip: Grip::Waiting,
                };
            }
            (Hold::Held { .. }, SwitchInput::Press(_)) => {}
            (
                Hold::Held {
                    was, press, grip, ..
                },
                SwitchInput::Move(raw),
            ) => {
                let grip = match grip {
                    Grip::Waiting if (raw - press).abs() > self.tuning.slop => Grip::Dragging {
                        from_x: self.x.x,
                        from_raw: raw,
                    },
                    grip => grip,
                };
                self.hold = Hold::Held {
                    was,
                    press,
                    raw,
                    grip,
                };
            }
            (Hold::Free { .. }, SwitchInput::Move(_) | SwitchInput::Release) => {}
            (Hold::Held { was, grip, .. }, SwitchInput::Release) => {
                let on = match grip {
                    Grip::Waiting => !was,
                    Grip::Dragging { .. } => {
                        // Snaps to the nearer side, carrying the finger's speed into the spring.
                        self.x.v = self.velocity;
                        self.x.x >= self.width / 2.
                    }
                };
                self.hold = Hold::Free { on };
                if on != was {
                    self.stretch.v -= squash;
                }
            }
            (hold, SwitchInput::Set(on)) => {
                let was = match hold {
                    Hold::Held { was, .. } => was,
                    Hold::Free { on } => on,
                };
                self.hold = Hold::Free { on };
                if on != was {
                    self.stretch.v -= squash;
                }
            }
            (_, SwitchInput::Width(width)) => {
                // As the slider's resize: the knob and colour keep their fraction at the new travel, without motion.
                let (p, q) = (self.fraction(), self.tint());
                self.width = width;
                self.x = SpringState {
                    x: p * width,
                    v: 0.,
                };
                self.tint = SpringState {
                    x: q * width,
                    v: 0.,
                };
            }
        }
    }

    /// One fixed step of `dt` seconds: the owner's spring step on the knob, its stretch and its colour.
    fn step(&mut self, dt: f32) {
        let tuning = self.tuning;
        let before = self.x.x;
        let side = |on: bool| f32::from(u8::from(on)) * self.width;
        let (k, c) = tuning.settle;
        let held = match self.hold {
            Hold::Held {
                raw,
                grip: Grip::Dragging { from_x, from_raw },
                ..
            } => {
                self.x = SpringState {
                    x: (from_x + raw - from_raw).clamp(0., self.width),
                    v: 0.,
                };
                true
            }
            Hold::Held {
                was,
                grip: Grip::Waiting,
                ..
            } => {
                spring_step(&mut self.x, side(was), k, c, dt);
                true
            }
            Hold::Free { on } => {
                spring_step(&mut self.x, side(on), k, c, dt);
                false
            }
        };
        // The track is a wall: a carried fling stops at the end instead of leaving the inset.
        if self.x.x < 0. || self.x.x > self.width {
            self.x = SpringState {
                x: self.x.x.clamp(0., self.width),
                v: 0.,
            };
        }
        // The slider's velocity filter: vel = vel·0.6 + inst·0.4 per 60 Hz frame, for any step.
        let inst = (self.x.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.velocity = self.velocity * keep + inst * (1. - keep);
        if self.velocity.abs() < 0.5 && !matches!(self.hold, Hold::Held { .. }) {
            self.velocity = 0.;
        }
        let speed = 1. + (self.velocity.abs() / tuning.stretch_speed).min(tuning.stretch_max);
        let stretch = if held { speed.max(tuning.press) } else { speed };
        let (k, c) = tuning.stretch_spring;
        spring_step(&mut self.stretch, stretch, k, c, dt);
        let (k, c) = tuning.detail;
        spring_step(&mut self.tint, self.x.x, k, c, dt);
    }
}

/// What [`switch_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The row's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The row's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The label (empty for none).
    pub label: &'a str,
    /// The label's width in logical px.
    pub label_width: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: SwitchMetrics,
}

/// The switch's parts for `model`, in drawing order, device px. The track and knob heights are even about one
/// whole-pixel centre and every horizontal edge is whole, so GPUI's edge snapping draws exactly these rectangles,
/// and the inset is the same whole number of device pixels on all four sides.
pub fn switch_parts(model: &SwitchModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let cy = oy + dev(m.height * s / 2.);
    let th = even(m.track_h * s);
    let tw = even(m.track_w * s);
    let inset = dev(m.inset * s);
    let kd = th - 2. * inset;
    let right = ox + dev(frame.width * s);
    let left = right - tw;
    let kw = dev(kd * model.stretch.x).min(tw - 2. * inset);
    let travel = tw - 2. * inset - kw;
    let knob = left + inset + dev(model.fraction() * travel);
    // Even, so the label's box centres on the track's whole-pixel centre line.
    let row = even(m.label_row * s);
    let ring = dev((m.ring_gap + m.ring_w) * s);
    vec![
        Part {
            name: "label",
            bounds: rect(ox, cy - row / 2., dev(frame.label_width * s), row),
            opacity: if frame.label.is_empty() { 0. } else { 1. },
        },
        Part {
            name: "ring",
            bounds: rect(
                left - ring,
                cy - th / 2. - ring,
                tw + 2. * ring,
                th + 2. * ring,
            ),
            opacity: if frame.ring { 1. } else { 0. },
        },
        Part {
            name: "track",
            bounds: rect(left, cy - th / 2., tw, th),
            opacity: 1.,
        },
        Part {
            name: "knob",
            bounds: rect(knob, cy - kd / 2., kw, kd),
            opacity: 1.,
        },
    ]
}

/// WCAG 2 contrast ratio of two colours (moved to [`crate::surface`]; kept here for existing callers).
pub use crate::surface::contrast;

/// The switch's colours, off and on, from the theme's roles (the `contrast` row of [`GEOMETRY`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// Track off, on.
    pub track: (Hsla, Hsla),
    /// Knob off, on.
    pub knob: (Hsla, Hsla),
    /// Label.
    pub label: Hsla,
    /// Focus ring.
    pub ring: Hsla,
}

impl Paints {
    /// From the theme, enabled or disabled.
    pub fn of(cx: &App, disabled: bool, min_contrast: f32) -> Self {
        let c = cx.theme().colors;
        Self::from_colors(&c, c.surface, disabled, min_contrast)
    }

    /// From colour roles (`theme.colors_on(tier)` for a switch on a raised surface) and the colour it sits on
    /// (`theme.ground(tier)`), enabled or disabled.
    pub fn from_colors(c: &ColorTokens, ground: Hsla, disabled: bool, min_contrast: f32) -> Self {
        let c = *c;
        let off_track = crate::feedback::quiet_track(&c, ground, min_contrast);
        let knob_on = |track: Hsla| crate::surface::ink_on(&c, track);
        match disabled {
            false => Self {
                track: (off_track, c.primary),
                knob: (knob_on(off_track), knob_on(c.primary)),
                label: c.foreground,
                ring: c.ring,
            },
            true => Self {
                track: (c.muted, c.muted),
                knob: (c.muted_foreground, c.muted_foreground),
                label: c.muted_foreground,
                ring: c.ring,
            },
        }
    }
}

/// `a` to `b` by `t`, in sRGB: the colour morphs, never snaps.
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (a.to_rgb(), b.to_rgb());
    let l = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
    .into()
}

/// The elastic switch's state: the motion model, its clock, focus and whether it is disabled.
pub struct ElasticSwitchState {
    /// The motion.
    pub model: SwitchModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<SwitchInput>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    focus: FocusHandle,
    /// A finger's drag on the row, which the model takes as a press, moves and a release.
    touch: TouchHold,
}

/// The value changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchChanged(pub bool);

impl EventEmitter<SwitchChanged> for ElasticSwitchState {}

impl ElasticSwitchState {
    /// At `on`, on the live clock.
    pub fn new(on: bool, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        Self {
            model: SwitchModel::new(on, clock.now()),
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            touch: TouchHold::IDLE,
        }
    }

    /// The value.
    pub fn on(&self) -> bool {
        self.model.on()
    }

    /// Applies `input` now: records it, advances the model, emits a change.
    pub fn input(&mut self, input: SwitchInput, cx: &mut Context<Self>) {
        // A held pointer is let go without acting, so disabling mid-press does not leave the knob held.
        let input = match (self.disabled, input) {
            (false, _) | (true, SwitchInput::Width(_)) => input,
            (true, _) => match self.model.hold {
                Hold::Held { was, .. } => SwitchInput::Set(was),
                Hold::Free { .. } => return,
            },
        };
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let was = self.on();
        self.model.apply(timed);
        if self.on() != was {
            cx.emit(SwitchChanged(self.on()));
        }
        cx.notify();
    }

    /// Handles `event`; true when it was the switch's key.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        // Key → action, as a native switch: Space and Enter toggle.
        let toggles = matches!(event.keystroke.key.as_str(), "space" | "enter");
        if toggles {
            let on = !self.on();
            self.input(SwitchInput::Set(on), cx);
        }
        toggles
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic switch element: a label at the start, the switch at the end of a 44 px row; the whole row toggles.
#[derive(IntoElement)]
pub struct ElasticSwitch {
    state: Entity<ElasticSwitchState>,
    label: SharedString,
    /// None: by the label ([`Width::row`]): a bare switch hugs, a labelled one fills its column.
    width: Option<Width>,
    max_w: Option<f32>,
    metrics: Option<SwitchMetrics>,
    tuning: Option<SwitchTuning>,
    on_parts: Option<PartsHook>,
    tier: crate::surface::SurfaceTier,
}

impl ElasticSwitch {
    /// A switch over `state`, labelled "Elastic mode" as the owner's design: a row that fills its column (the
    /// owner's design at 300 px in a 300 px column); with an empty label it hugs the track.
    pub fn new(state: &Entity<ElasticSwitchState>) -> Self {
        Self {
            state: state.clone(),
            label: "Elastic mode".into(),
            width: None,
            max_w: None,
            metrics: None,
            tuning: None,
            on_parts: None,
            tier: crate::surface::SurfaceTier::Ground,
        }
    }

    /// The tier the switch sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); its
    /// fill, track and text resolve against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_switch.metrics`).
    pub fn metrics(mut self, metrics: SwitchMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's (`theme.parts.elastic_switch.tuning`).
    pub fn tuning(mut self, tuning: SwitchTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The label; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The row's width, logical px: fixed, over the hug or fill default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(Width::Fixed(width));
        self
    }

    /// How it takes its width, over the default (a bare switch hugs, a labelled one fills).
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = Some(width);
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Instance over theme over the derived default (the theme's tokens default to it).
        let tokens = cx.theme().parts.elastic_switch;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
        });
        let (on, disabled, focus) = {
            let s = state.read(cx);
            (s.on(), s.disabled, s.focus.clone())
        };
        let (colors, ground) = (
            cx.theme().colors_on(self.tier),
            cx.theme().ground(self.tier),
        );
        let paints = Paints::from_colors(&colors, ground, disabled, metrics.base.contrast);
        let font = elastic_font(window, cx);
        let label = self.label.clone();
        let sizing = self.width.unwrap_or(Width::row(&label));
        // Hugging: the label (whole), the gap and the track; a bare switch is its track.
        let hug = match label.is_empty() {
            true => metrics.track_w,
            false => {
                text_width(window, &label, &font, metrics.font)
                    + metrics.label_gap()
                    + metrics.track_w
            }
        };
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let ring_focus = focus.clone();
        let root = div()
            .id(("elastic-switch", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Switch)
            .aria_label(label.clone())
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .aria_disabled(disabled);
        sizing
            .apply(root, hug, metrics.min_row(), self.max_w)
            .h(px(metrics.height))
            .on_key_down(move |event, _, cx| {
                if key_state.update(cx, |s, cx| s.key(event, cx)) {
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let width = f32::from(bounds.size.width);
                        // The label takes what the track and its gap leave, cut with an ellipsis past that.
                        let label_line = fitted_line(
                            window,
                            &label,
                            &font,
                            metrics.font,
                            paints.label,
                            width - metrics.track_w - metrics.label_gap(),
                        );
                        let travel = metrics.travel();
                        if paint_state.read(cx).model.width != travel {
                            paint_state.update(cx, |s, cx| s.input(SwitchInput::Width(travel), cx));
                        }
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            label: &label,
                            label_width: f32::from(label_line.width),
                            ring: ring_focus.is_focused(window) && window.last_input_was_keyboard(),
                            metrics,
                        };
                        let parts = switch_parts(&model, &frame);
                        let tint = model.tint();
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds);
                            let radius =
                                px(part.bounds.size.height.min(part.bounds.size.width) / 2. / s);
                            let fill = |color: Hsla| {
                                gpui::fill(b, color).corner_radii(gpui::Corners::all(radius))
                            };
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "track" => window.paint_quad(fill(mix(
                                    paints.track.0,
                                    paints.track.1,
                                    tint,
                                ))),
                                "knob" => {
                                    window.paint_quad(fill(mix(paints.knob.0, paints.knob.1, tint)))
                                }
                                "ring" => window.paint_quad(gpui::quad(
                                    b,
                                    gpui::Corners::all(radius),
                                    gpui::transparent_black(),
                                    gpui::Edges::all(px(dev(metrics.ring_w * s) / s)),
                                    paints.ring,
                                    gpui::BorderStyle::Solid,
                                )),
                                "label" => {
                                    let painted = label_line.paint(
                                        b.origin,
                                        b.size.height,
                                        TextAlign::Left,
                                        None,
                                        window,
                                        cx,
                                    );
                                    if let Err(error) = painted {
                                        log::warn!("elastic switch: {error}");
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let along =
                            move |position: Point<Pixels>| f32::from(position.x - bounds.origin.x);
                        let press_state = paint_state.clone();
                        let press_hit = hitbox.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && press_hit.is_hovered(window)
                            {
                                press_state.update(cx, |s, cx| {
                                    if s.touch.press(window) {
                                        window.focus(&s.focus, cx);
                                        s.input(SwitchInput::Press(along(event.position)), cx)
                                    }
                                });
                            }
                        });
                        // Touch: a won finger drag feeds the mouse's press, moves and release. A disabled switch
                        // leaves the drag to what holds it.
                        on_touch_pointer(
                            window,
                            &paint_state,
                            TouchDragKind::Horizontal,
                            |s| &mut s.touch,
                            move |s, _, window| hitbox.is_hovered(window) && !s.disabled,
                            move |s, pointer, window, cx| match pointer {
                                TouchPointer::Down(at) => {
                                    window.focus(&s.focus, cx);
                                    s.input(SwitchInput::Press(along(at)), cx)
                                }
                                TouchPointer::Move(at) => s.input(SwitchInput::Move(along(at)), cx),
                                TouchPointer::Up => s.input(SwitchInput::Release, cx),
                            },
                        );
                        if matches!(model.hold, Hold::Held { .. }) {
                            let move_state = paint_state.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, window, cx| {
                                    if phase.bubble() {
                                        move_state.update(cx, |s, cx| {
                                            if s.touch.is_own(window) {
                                                s.input(
                                                    SwitchInput::Move(along(event.position)),
                                                    cx,
                                                )
                                            }
                                        });
                                    }
                                },
                            );
                        }
                        // Every frame: a touch tap's up comes in the same frame as its down.
                        let up_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                up_state.update(cx, |s, cx| {
                                    if s.touch.release(window)
                                        && matches!(s.model.hold, Hold::Held { .. })
                                    {
                                        s.input(SwitchInput::Release, cx)
                                    }
                                });
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}
