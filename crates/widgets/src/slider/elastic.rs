// The volume slider's feel is ported from the owner's design (widgets.tsx `ElasticSlider`, ultra.css `.ur-slider*`):
// the knob follows the finger while held, rubber-bands past both ends, stretches with speed and springs home on
// release; the value bubble shows while held and the value text hides. Same names and constants where kept.
// Changed ("calmer", owner, 2026-12-04): stretch up to 12% instead of 55%, damping raised so the settle is short,
// a small squash on release, a press that jumps the knob does not count as speed, and the stretch is symmetric about
// the fill's end (the original's 70%/30% transform origin would move the thumb off it). Added: the bubble follows a
// beat later (Overlap), a fixed-step clock so any time can be replayed, and every part snapped to device pixels.

//! The elastic slider: one value, horizontal, the owner's design made calmer. Its motion is a pure model
//! ([`ElasticModel`]) advanced by an explicit clock, so a harness can replay recorded input at any time, and its
//! geometry is a pure function ([`elastic_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, TouchDragKind, Window,
    canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, band_clamp, spring_step};

use super::{SliderEvent, SliderValue};
use crate::ActiveTheme as _;
use crate::fluid::{Width, fitted_line};
use crate::{TouchHold, TouchPointer, on_touch_pointer};

/// The fixed physics step: 0.25 ms, so a quarter of a 240 Hz frame is still a whole number of steps.
pub const STEP: f64 = 1. / 4000.;

/// The slider's base numbers. Every default in [`ElasticMetrics`] and [`ElasticTuning`] derives from these: change a
/// base, call [`ElasticMetrics::derive`], and every size hanging off it follows. The structural rules (flush ends,
/// one centre line, even sizes on whole pixels) hold for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x.
    pub u: f32,
    /// Minimum touch target, px (Apple HIG 44 pt; above WCAG 2.5.8's 24 px).
    pub target: f32,
    /// The golden ratio, for the bubble's proportions.
    pub phi: f32,
    /// Line-height ratio for the label row (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Label and value font size, px (owner's design 14).
    pub font: f32,
    /// Bubble font size, px (owner's 12.5 on the pixel grid).
    pub bubble_font: f32,
    /// The knob's spring home: damping ratio (1: no bounce, owner's Encouraged #13).
    pub settle_zeta: f32,
    /// The knob's settling time, s (Material medium 300 ms).
    pub settle_time: f32,
    /// The stretch spring's damping ratio.
    pub stretch_zeta: f32,
    /// The stretch spring's settling time, s (Material short 200 ms).
    pub stretch_time: f32,
    /// Most the knob stretches with speed (owner's Encouraged #5: 12%).
    pub stretch_max: f32,
    /// Speed per unit of stretch, px/s (the owner's 1500).
    pub stretch_speed: f32,
    /// Peak squash on release (4%, just over the ~3% Weber fraction for length).
    pub squash: f32,
    /// The bubble's lag behind the knob, s (Overlap: the owner's 70–120 ms staggers).
    pub detail_lag_time: f32,
    /// The bubble's show time, s (the owner's .2 s).
    pub fade_time: f32,
    /// Exit time over entrance time (owner's Encouraged #1: exits 20% faster).
    pub exit: f32,
}

impl ElasticBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        bubble_font: 12.,
        settle_zeta: 1.,
        settle_time: 0.3,
        stretch_zeta: 0.7,
        stretch_time: 0.2,
        stretch_max: 0.12,
        stretch_speed: 1500.,
        squash: 0.04,
        detail_lag_time: 0.1,
        fade_time: 0.2,
        exit: 0.8,
    };
}

impl Default for ElasticBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Rounds `v` to the nearest even number (a const twin of [`even`] for derived defaults).
pub(crate) const fn even_const(v: f32) -> f32 {
    2. * ((v / 2. + 0.5) as i32) as f32
}

/// Sizes, logical px. Every field's default is derived from [`ElasticBase`] ([`ElasticMetrics::derive`]); the
/// formula and reason of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticMetrics {
    /// The base numbers these were derived from (the harness compares each field with `derive(base)`).
    pub base: ElasticBase,
    /// Label row height: even(font·line) = 20.
    pub label_row: f32,
    /// Gap under the label row: track = 6.
    pub gap: f32,
    /// Pointer area height: T = 44; the track runs along its centre line.
    pub area: f32,
    /// Track thickness: 3u = 6 (owner's 6 px).
    pub track: f32,
    /// Thumb diameter at rest: 4·track = 24 (owner's 24 px).
    pub thumb: f32,
    /// Bubble width and height: (even(T/2·φ), T/2) = (36, 22).
    pub bubble: (f32, f32),
    /// Bubble corner radius: floor(bubble_h/φ²) = 8 (owner's 8).
    pub bubble_radius: f32,
    /// How far the bubble rises as it shows: 2u = 4 (owner's translate 4 px).
    pub bubble_rise: f32,
    /// How far the bubble's bottom sits into the pointer area: u = 2.
    pub bubble_drop: f32,
    /// Label and value font size: base font = 14.
    pub font: f32,
    /// Bubble font size: base bubble font = 12.
    pub bubble_font: f32,
}

impl ElasticMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ElasticBase) -> Self {
        let track = 3. * b.u;
        let bubble_h = b.target / 2.;
        Self {
            base: b,
            label_row: even_const(b.font * b.line),
            gap: track,
            area: b.target,
            track,
            thumb: 4. * track,
            bubble: (even_const(bubble_h * b.phi), bubble_h),
            bubble_radius: (bubble_h / (b.phi * b.phi)) as i32 as f32,
            bubble_rise: 2. * b.u,
            bubble_drop: b.u,
            font: b.font,
            bubble_font: b.bubble_font,
        }
    }

    /// The owner's design, derived from [`ElasticBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ElasticBase::DEFAULT);

    /// The widget's height.
    pub const fn height(&self) -> f32 {
        self.label_row + self.gap + self.area
    }

    /// Its least width while filling: the thumb and one target (T) of travel, so a drag still moves it = 68.
    pub const fn min_width(&self) -> f32 {
        self.thumb + self.base.target
    }
}

impl Default for ElasticMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers. Every default is derived from the metrics' base ([`ElasticTuning::derive`]); the harness
/// tunes them live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElasticTuning {
    /// Most the knob stretches with speed: base stretch max (the original's 0.55, calmer 0.12).
    pub stretch_max: f32,
    /// Speed (px/s) per unit of stretch: base stretch speed (the original's 1500).
    pub stretch_speed: f32,
    /// Rubber band asymptote past either end, px: thumb + u = 26 (the original's 26).
    pub band: f32,
    /// The knob's spring home after release: (ω², 2ζω), ω = 5.83/settle time for ζ = 1, else 4/(ζ·t).
    pub settle: (f32, f32),
    /// The stretch spring: (ω², 2ζω), ω = 4/(ζ·t).
    pub stretch_spring: (f32, f32),
    /// Velocity kicked into the stretch on release, per second: the squash's peak over the spring's peak response.
    pub release_squash: f32,
    /// The bubble's follow spring, ζ = 1, ω = 2/lag: it settles a beat after the knob (Overlap).
    pub detail: (f32, f32),
    /// Most the bubble trails the knob, px: thumb / 2, a beat behind, never detached.
    pub detail_lag: f32,
    /// The bubble's show spring, ζ = 1, ω = 5.83/fade.
    pub fade: (f32, f32),
    /// The bubble's hide spring: fade × exit (owner's Encouraged #1: exits 20% faster).
    pub fade_out: (f32, f32),
}

/// (stiffness, damping) of a spring with damping ratio `zeta` that settles in `time` s: ω = 5.83/t critically
/// damped (2% band), 4/(ζ·t) underdamped; k = ω², c = 2ζω.
pub fn spring_for(zeta: f32, time: f32) -> (f32, f32) {
    let omega = if zeta >= 1. {
        5.83 / time
    } else {
        4. / (zeta * time)
    };
    (omega * omega, 2. * zeta * omega)
}

/// The kick velocity that peaks an underdamped (ζ < 1) spring of stiffness `k` at `peak`: v0 = peak·ω /
/// exp(−ζ/√(1−ζ²)·atan(√(1−ζ²)/ζ)).
pub fn kick_for(peak: f32, zeta: f32, k: f32) -> f32 {
    let omega = k.sqrt();
    let wd = (1. - zeta * zeta).max(1e-6).sqrt();
    peak * omega / (-zeta / wd * (wd / zeta).atan()).exp()
}

impl ElasticTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &ElasticMetrics) -> Self {
        let b = m.base;
        let stretch_spring = spring_for(b.stretch_zeta, b.stretch_time);
        Self {
            stretch_max: b.stretch_max,
            stretch_speed: b.stretch_speed,
            band: m.thumb + b.u,
            settle: spring_for(b.settle_zeta, b.settle_time),
            stretch_spring,
            release_squash: kick_for(b.squash, b.stretch_zeta, stretch_spring.0),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            detail_lag: m.thumb / 2.,
            fade: spring_for(1., b.fade_time),
            fade_out: spring_for(1., b.fade_time * b.exit),
        }
    }

    /// The calmer feel the owner chose: derived from [`ElasticMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&ElasticMetrics::DESIGN)
    }
}

impl Default for ElasticTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic slider's defaults in the theme (`theme.parts.elastic_slider`): a brand sets them app-wide; an
/// instance's `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSliderTokens {
    /// Sizes.
    pub metrics: ElasticMetrics,
    /// The feel.
    pub tuning: ElasticTuning,
}

/// When a row of [`geometry`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Every frame.
    Always,
    /// At rest (nothing moving).
    Rest,
    /// At rest at the minimum.
    RestAtMin,
    /// At rest at the maximum.
    RestAtMax,
    /// While the bubble is fully shown.
    Shown,
    /// A number of the feel, not measured on screen.
    Spec,
}

/// A part's edge or centre line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
    /// Top edge.
    Top,
    /// Bottom edge.
    Bottom,
    /// Centre, x.
    CentreX,
    /// Centre, y.
    CentreY,
}

/// How a row is measured on the drawn parts, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    /// A part's width.
    Width(&'static str),
    /// A part's height.
    Height(&'static str),
    /// A part's corner radius as drawn (half its shorter side).
    Radius(&'static str),
    /// From one edge to another: `to − from`.
    Distance((&'static str, Side), (&'static str, Side)),
    /// Not on screen (a timing or a ratio).
    None,
}

/// One dimension: its value, its derivation and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// The part it belongs to (the harness lists a hovered part's rows).
    pub part: &'static str,
    /// What it is.
    pub name: &'static str,
    /// Its value (logical px unless the formula says otherwise).
    pub value: f32,
    /// Allowed difference when measured.
    pub tolerance: f32,
    /// How it is derived from the base quantities.
    pub formula: &'static str,
    /// Why, citing the source.
    pub reason: &'static str,
    /// When it holds.
    pub when: When,
    /// How it is measured.
    pub measure: Measure,
}

impl Rule {
    /// The same row with tolerance `t`.
    pub const fn tol(mut self, t: f32) -> Self {
        self.tolerance = t;
        self
    }
}

pub(crate) const fn rule(
    part: &'static str,
    name: &'static str,
    value: f32,
    formula: &'static str,
    reason: &'static str,
    when: When,
    measure: Measure,
) -> Rule {
    Rule {
        part,
        name,
        value,
        tolerance: 0.001,
        formula,
        reason,
        when,
        measure,
    }
}

/// The slider's geometry table for `m` and `t`: every size, position, gap, radius and timing, derived. Add a row per
/// new dimension; the harness shows a part's rows (J), compares each with the row of the derived defaults
/// (`geometry(&ElasticMetrics::derive(m.base), &ElasticTuning::derive(&..))`) and checks every measured row in every
/// recorded frame.
pub fn geometry(m: &ElasticMetrics, t: &ElasticTuning) -> Vec<Rule> {
    let b = &m.base;
    vec![
        rule(
            "base",
            "u (grid unit)",
            b.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "base",
            "target",
            b.target,
            "T = 44",
            "Minimum touch target: Apple HIG 44 pt (Material 48 dp, WCAG 2.5.8 24 px minimum).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "rail",
            "track height",
            m.track,
            "track_h = 3u",
            "Pixel grid (even, centred on a whole pixel); owner's design 6 px. Owner's Avoid #8: no border on it.",
            When::Always,
            Measure::Height("rail"),
        ),
        rule(
            "rail",
            "track radius",
            m.track / 2.,
            "track_r = track_h / 2",
            "A capsule: radius is half the height. Owner's Avoid #1 allows it: a slider track is a real groove, a capsule in the world.",
            When::Always,
            Measure::Radius("rail"),
        ),
        rule(
            "fill",
            "fill height",
            m.track,
            "fill_h = track_h",
            "The fill is the track's own band, coloured.",
            When::Always,
            Measure::Height("fill"),
        ),
        rule(
            "fill",
            "fill radius",
            m.track / 2.,
            "fill_r = track_r",
            "Concentric with the track (same inset 0, same radius).",
            When::Always,
            Measure::Radius("fill"),
        ),
        rule(
            "fill",
            "fill start",
            0.,
            "fill_left − track_left = 0",
            "Owner 2026-12-04: no gap between the left side and the knob; the fill starts at the track's edge.",
            When::Always,
            Measure::Distance(("rail", Side::Left), ("fill", Side::Left)),
        ),
        rule(
            "fill",
            "fill end on knob centre",
            0.,
            "knob_cx − fill_right = 0",
            "Owner's design (fill width = knob x): the fill runs under the knob to its centre.",
            When::Always,
            Measure::Distance(("fill", Side::Right), ("thumb", Side::CentreX)),
        ),
        rule(
            "fill",
            "fill centre on track centre",
            0.,
            "fill_cy − track_cy = 0",
            "Shared centre line.",
            When::Always,
            Measure::Distance(("rail", Side::CentreY), ("fill", Side::CentreY)),
        ),
        rule(
            "thumb",
            "knob diameter",
            m.thumb,
            "thumb_d = 4·track_h",
            "Modular scale x2 twice from the track (owner's 24 px); even, so it centres on a whole pixel. Hit area is the 44 px target (Fitts).",
            When::Rest,
            Measure::Width("thumb"),
        ),
        rule(
            "thumb",
            "knob height",
            m.thumb,
            "thumb_h = thumb_d at rest; thumb_d/√stretch moving",
            "Owner's Encouraged #5: the knob stretches with speed, area kept (scale(s, 1/√s)).",
            When::Rest,
            Measure::Height("thumb"),
        ),
        rule(
            "thumb",
            "knob radius",
            m.thumb / 2.,
            "thumb_r = thumb_d / 2",
            "A circle (owner's Avoid #16: no squircle). Owner's Encouraged #4: no 0.97 press scale, physics owns the knob's transform.",
            When::Rest,
            Measure::Radius("thumb"),
        ),
        rule(
            "thumb",
            "knob on track centre",
            0.,
            "knob_cy − track_cy = 0",
            "Shared centre line, every frame.",
            When::Always,
            Measure::Distance(("rail", Side::CentreY), ("thumb", Side::CentreY)),
        ),
        rule(
            "thumb",
            "flush left at 0",
            0.,
            "knob_left − track_left = 0",
            "Owner 2026-12-04: the knob sits flush with the track's left edge; travel = track_w − thumb_d.",
            When::RestAtMin,
            Measure::Distance(("rail", Side::Left), ("thumb", Side::Left)),
        ),
        rule(
            "thumb",
            "flush right at max",
            0.,
            "track_right − knob_right = 0",
            "The same at the other end.",
            When::RestAtMax,
            Measure::Distance(("thumb", Side::Right), ("rail", Side::Right)),
        ),
        rule(
            "area",
            "pointer area height",
            b.target,
            "area_h = T",
            "Fitts / Apple HIG: the whole 44 px row takes the press, not just the 24 px knob.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "rail",
            "track centre from label top",
            m.label_row + m.gap + m.area / 2.,
            "label_row + gap + T/2",
            "The track runs on the pointer area's centre line (T/2 = 22, whole px).",
            When::Always,
            Measure::Distance(("label", Side::Top), ("rail", Side::CentreY)),
        ),
        rule(
            "label",
            "font size",
            m.font,
            "font = 14",
            "Owner's design (ultra.css 14 px); Material body 14. Owner's Avoid #4: no negative kerning (not display type); Avoid #18: label in sentence case.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "label",
            "label row",
            m.label_row,
            "even(font·√2)",
            "No HCI rule fixes a one-line label's box: √2 ≈ 1.41 is inside the 1.3–1.5 UI line-height band and lands on an even pixel.",
            When::Always,
            Measure::Height("label"),
        ),
        rule(
            "label",
            "label on track left",
            0.,
            "label_left − track_left = 0",
            "Shared left edge (alignment).",
            When::Rest,
            Measure::Distance(("rail", Side::Left), ("label", Side::Left)),
        ),
        rule(
            "value",
            "value on track right",
            0.,
            "track_right − value_right = 0",
            "Shared right edge (alignment). Owner's Avoid #17: tabular digits, so the right edge holds while the number changes.",
            When::Rest,
            Measure::Distance(("value", Side::Right), ("rail", Side::Right)),
        ),
        rule(
            "value",
            "value on label centre",
            0.,
            "value_cy − label_cy = 0",
            "One baseline row.",
            When::Always,
            Measure::Distance(("label", Side::CentreY), ("value", Side::CentreY)),
        ),
        rule(
            "label",
            "gap under label",
            m.track,
            "gap = track_h",
            "One step of the same scale (owner's 6 px).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "bubble",
            "bubble height",
            m.bubble.1,
            "bubble_h = T/2",
            "Half the touch target: the label belongs to the target's scale.",
            When::Shown,
            Measure::Height("bubble"),
        ),
        rule(
            "bubble",
            "bubble width",
            m.bubble.0,
            "even(bubble_h·φ)",
            "Golden ratio (22·1.618 = 35.6, even 36); fits \"100\" with padding (owner's min-width 36).",
            When::Shown,
            Measure::Width("bubble"),
        ),
        rule(
            "bubble",
            "bubble radius",
            m.bubble_radius,
            "floor(bubble_h / φ²)",
            "Golden ratio (22 / 2.618 = 8.4, whole px 8); owner's 8 px.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "bubble",
            "bubble over knob",
            0.,
            "|bubble_cx − knob_cx| ≤ thumb_d/2",
            "Overlap: the bubble trails a beat, never more than half a knob (it stays attached).",
            When::Always,
            Measure::Distance(("thumb", Side::CentreX), ("bubble", Side::CentreX)),
        )
        .tol(m.thumb / 2.),
        rule(
            "bubble-text",
            "bubble text centred",
            0.,
            "text_cx − bubble_cx = 0 (±0.5)",
            "Optical centring within the half pixel the text grid allows.",
            When::Shown,
            Measure::Distance(("bubble", Side::CentreX), ("bubble-text", Side::CentreX)),
        )
        .tol(0.5),
        rule(
            "bubble",
            "bubble rise",
            m.bubble_rise,
            "2u",
            "Owner's design (translate 4 px); one grid step pair.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "bubble",
            "bubble font",
            m.bubble_font,
            "12",
            "Owner's 12.5 px rounded to a whole pixel (pixel grid).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ζ",
            b.settle_zeta,
            "ζ = 1 (critically damped)",
            "Owner's Encouraged #13: no bounce on everyday UI; the knob lands without overshoot.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle time",
            b.settle_time,
            "t = 0.3 s; ω = 5.83/t, k = ω², c = 2ω",
            "Material medium duration 300 ms.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch ζ, time",
            b.stretch_time,
            "ζ = 0.7, t = 0.2 s",
            "Material short duration 200 ms. Owner's Encouraged #13: overshoot only where it is the point (the squash), damped (ζ 0.7, 4.6%).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "release squash",
            b.squash,
            "peak 4%: v0 = 0.04·ω / exp(−ζ/√(1−ζ²)·atan(√(1−ζ²)/ζ))",
            "Owner's Encouraged #13 (overshoot where it is the point, damped) and #5; 4% is just over the ~3% Weber fraction for length: felt, not a wobble.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stretch max",
            t.stretch_max,
            "12%",
            "Owner's Encouraged #5: stretch knobs 12% with speed.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            t.band,
            "band = thumb_d + u",
            "Owner's Encouraged #19: rubber band at edges; the asymptote is one knob and a grid unit (owner's 26 px).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "bubble lag",
            b.detail_lag_time,
            "2/ω = 0.1 s, ζ = 1",
            "Overlap: details a beat later; the owner's follow-through staggers are 70–120 ms.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "value",
            "value swap",
            0.,
            "none",
            "Owner's Encouraged #18 (crossfade + blur for swaps) is NOT applied: while dragging the number changes every frame and a crossfade would smear it; it applies to discrete swaps, which this slider has none of yet.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "bubble fade",
            b.fade_time,
            "critically damped, 5.83/ω = 0.2 s",
            "The owner's bubble transition, 0.2 s in; owner's Encouraged #1: the exit is 20% faster (0.16 s), critically damped like an ease-out.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle spring",
            t.settle.0,
            "k = ω², c = 2ζω (c below)",
            "From settle ζ and settle time.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle damping",
            t.settle.1,
            "c = 2ζω",
            "From settle ζ and settle time.",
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
            "stretch speed",
            t.stretch_speed,
            "1500 px/s per unit",
            "The owner's design (touch-physics 1500).",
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
            "bubble follow",
            t.detail.0,
            "k = (2/lag)², ζ = 1",
            "From bubble lag.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "bubble trail",
            t.detail_lag,
            "thumb_d / 2",
            "Overlap: a beat behind, never detached.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "bubble show",
            t.fade.0,
            "k = (5.83/fade)²",
            "From bubble fade.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "bubble hide",
            t.fade_out.0,
            "k = (5.83/(fade·exit))²",
            "Owner's Encouraged #1: exits 20% faster.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// The value `rule` measures on `parts` (logical px, at `scale`), if its parts are drawn.
pub fn measure(rule: &Rule, parts: &[Part], scale: f32) -> Option<f32> {
    let find = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
    let edge = |(name, side): (&str, Side)| {
        let b = find(name)?.bounds;
        Some(match side {
            Side::Left => b.origin.x,
            Side::Right => b.origin.x + b.size.width,
            Side::Top => b.origin.y,
            Side::Bottom => b.origin.y + b.size.height,
            Side::CentreX => b.origin.x + b.size.width / 2.,
            Side::CentreY => b.origin.y + b.size.height / 2.,
        })
    };
    let px = match rule.measure {
        Measure::Width(name) => find(name)?.bounds.size.width,
        Measure::Height(name) => find(name)?.bounds.size.height,
        Measure::Radius(name) => {
            let b = find(name)?.bounds;
            b.size.width.min(b.size.height) / 2.
        }
        Measure::Distance(from, to) => edge(to)? - edge(from)?,
        Measure::None => return None,
    };
    Some(px / scale)
}

/// Whether `rule` holds for `model` now.
pub fn applies(rule: &Rule, model: &ElasticModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && model.fraction() <= 0.,
        When::RestAtMax => rest && model.fraction() >= 1.,
        When::Shown => model.shown.x >= 0.999,
        When::Spec => false,
    }
}

/// The allowed difference when measured (a row's own tolerance).
pub fn tolerance(rule: &Rule) -> f32 {
    rule.tolerance
}

/// Who moves the knob: the finger while held, else its spring toward a resting fraction of the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A pointer holds the knob at `raw` px along the track (unclamped).
    Held {
        /// Pointer position along the track, px.
        raw: f32,
    },
    /// The knob springs toward `target`, a fraction of the track.
    Free {
        /// Resting fraction, 0..=1.
        target: f32,
    },
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// A pointer pressed at `raw` px along the track.
    Press(f32),
    /// The held pointer moved to `raw` px along the track.
    Move(f32),
    /// The pointer let go.
    Release,
    /// Keys or the app set the resting fraction.
    Jump(f32),
    /// The track's width became this many px.
    Width(f32),
}

/// An input at a time on the model's clock, seconds (the elastic switch reuses it with its own inputs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed<I = Input> {
    /// When, seconds.
    pub t: f64,
    /// What.
    pub input: I,
}

/// The slider's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct ElasticModel {
    /// The feel.
    pub tuning: ElasticTuning,
    /// Track width, px.
    pub width: f32,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// Who moves the knob.
    pub hold: Hold,
    /// The knob along the track, px.
    pub x: SpringState,
    /// The knob's stretch (1 = round).
    pub stretch: SpringState,
    /// The bubble along the track, px.
    pub bubble: SpringState,
    /// The bubble's presence, 0..=1.
    pub shown: SpringState,
    /// Filtered knob speed, px/s.
    pub velocity: f32,
}

impl ElasticModel {
    /// At rest at `fraction`, at time `t`.
    pub fn new(fraction: f32, t: f64) -> Self {
        let at_rest = |x| SpringState { x, v: 0. };
        Self {
            tuning: ElasticTuning::calm(),
            width: 0.,
            time: t,
            hold: Hold::Free { target: fraction },
            x: at_rest(0.),
            stretch: at_rest(1.),
            bubble: at_rest(0.),
            shown: at_rest(0.),
            velocity: 0.,
        }
    }

    /// The fraction the value reads: the knob while held, else where it rests.
    pub fn fraction(&self) -> f32 {
        match self.hold {
            Hold::Held { .. } if self.width > 0. => (self.x.x / self.width).clamp(0., 1.),
            Hold::Held { .. } => 0.,
            Hold::Free { target } => target,
        }
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        // Held, the knob is pinned to the pointer (a move is its own notify) but the label fade, the detail
        // spring and the stretch still run; they decide, so a finger resting still draws nothing.
        let (home, shown) = match self.hold {
            Hold::Held { .. } => (self.x.x, 1.),
            Hold::Free { target } => (target * self.width, 0.),
        };
        !(rest(&self.x, home)
            && rest(&self.stretch, 1.)
            && rest(&self.bubble, self.x.x)
            && rest(&self.shown, shown)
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
    pub fn apply(&mut self, timed: Timed) {
        self.advance_to(timed.t);
        match timed.input {
            Input::Press(raw) => {
                self.hold = Hold::Held { raw };
                // A press away from the knob jumps it to the finger: that jump is not speed.
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, self.tuning.band),
                    v: 0.,
                };
            }
            Input::Move(raw) => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Held { raw };
                }
            }
            Input::Release => {
                if let Hold::Held { .. } = self.hold {
                    self.hold = Hold::Free {
                        target: self.fraction(),
                    };
                    self.stretch.v -= self.tuning.release_squash;
                }
            }
            Input::Jump(fraction) => {
                self.hold = Hold::Free {
                    target: fraction.clamp(0., 1.),
                };
            }
            Input::Width(width) => {
                // As the original's ResizeObserver: the knob lands on its value at the new width, without motion.
                self.width = width;
                self.x = SpringState {
                    x: self.fraction() * width,
                    v: 0.,
                };
                self.bubble = self.x;
            }
        }
    }

    /// The original's frame loop body, frame-rate independent: one fixed step of `dt` seconds.
    fn step(&mut self, dt: f32) {
        let tuning = self.tuning;
        let before = self.x.x;
        let held = match self.hold {
            Hold::Held { raw } => {
                self.x = SpringState {
                    x: band_clamp(raw, 0., self.width, tuning.band),
                    v: 0.,
                };
                true
            }
            Hold::Free { target } => {
                let (k, c) = tuning.settle;
                spring_step(&mut self.x, target * self.width, k, c, dt);
                false
            }
        };
        // The original filters per 60 Hz frame: vel = vel·0.6 + inst·0.4. The same filter for any step length.
        let inst = (self.x.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.velocity = self.velocity * keep + inst * (1. - keep);
        if self.velocity.abs() < 0.5 && !held {
            self.velocity = 0.;
        }
        let stretch = 1. + (self.velocity.abs() / tuning.stretch_speed).min(tuning.stretch_max);
        let (k, c) = tuning.stretch_spring;
        spring_step(&mut self.stretch, stretch, k, c, dt);
        let (k, c) = tuning.detail;
        spring_step(&mut self.bubble, self.x.x, k, c, dt);
        let lag = tuning.detail_lag;
        self.bubble.x = self.bubble.x.clamp(self.x.x - lag, self.x.x + lag);
        let (k, c) = if held { tuning.fade } else { tuning.fade_out };
        spring_step(&mut self.shown, if held { 1. } else { 0. }, k, c, dt);
    }
}

/// A drawn part, in device pixels, exactly as GPUI rasterizes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name: `rail`, `fill`, `ring`, `thumb`, `bubble`, `bubble-text`, `label`, `value`.
    pub name: &'static str,
    /// Bounds, device px.
    pub bounds: Bounds<f32>,
    /// Opacity it is drawn with (0 = not drawn).
    pub opacity: f32,
}

/// What [`elastic_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The widget's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ElasticMetrics,
    /// The label (empty for none).
    pub label: &'a str,
    /// The value as shown (value text and bubble).
    pub value: &'a str,
    /// A text's width in logical px at a font size: the window's text system.
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

/// Rounds to whole device pixels as the slider places its parts.
pub(crate) fn dev(v: f32) -> f32 {
    v.round()
}

/// Rounds to an even number of device pixels, so a part centred on a whole pixel keeps both edges whole.
pub(crate) fn even(v: f32) -> f32 {
    (v / 2.).round() * 2.
}

pub(crate) fn rect(left: f32, top: f32, w: f32, h: f32) -> Bounds<f32> {
    Bounds::new(point(left, top), size(w, h))
}

/// The slider's parts for `model`, in drawing order. Every edge is a whole device pixel and every centred part has
/// an even size about a whole-pixel centre, so GPUI's edge snapping draws exactly these rectangles.
pub fn elastic_parts(model: &ElasticModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let w = dev(frame.width * s);
    let row = dev(m.label_row * s);
    let area_top = oy + row + dev(m.gap * s);
    let cy = area_top + dev(m.area * s / 2.);
    let track = even(m.track * s);
    // The knob travels inside the track: at 0 its left edge is flush with the track's, at the end its right edge.
    // The model's x is the travel (0 to track minus knob); the fill always starts at the track's edge and ends at the
    // knob's centre, so it runs under the knob and never leaves a gap. Banded or stretched past an end, the track
    // follows the knob's edge.
    let d = even(m.thumb * s);
    let x = dev(model.x.x * s);
    let knob = ox + d / 2. + x;
    let sx = model.stretch.x;
    let (tw, th) = (even(m.thumb * s * sx), even(m.thumb * s / sx.sqrt()));
    let rail_left = ox.min(knob - tw / 2.);
    let rail_right = (ox + w).max(knob + tw / 2.);
    let (bw, bh) = (even(m.bubble.0 * s), dev(m.bubble.1 * s));
    // The bubble follows the knob past the ends too (no clamp): it trails, never detaches.
    let bx = ox + d / 2. + dev(model.bubble.x * s);
    let shown = model.shown.x.clamp(0., 1.);
    let b_bottom = area_top + dev(m.bubble_drop * s) + dev((1. - shown) * m.bubble_rise * s);
    let measure = |text: &str, font: f32| (frame.measure)(text, font) * s;
    let (label_w, value_w, bubble_text_w) = (
        measure(frame.label, m.font),
        measure(frame.value, m.font),
        measure(frame.value, m.bubble_font),
    );
    let centred = |cx: f32, width: f32| cx - dev(width / 2.);
    let mut parts = vec![
        Part {
            name: "label",
            bounds: rect(ox, oy, dev(label_w), row),
            opacity: if frame.label.is_empty() { 0. } else { 1. },
        },
        // The value stays and updates every frame; the bubble repeats it at the knob while held.
        Part {
            name: "value",
            bounds: rect(ox + w - dev(value_w), oy, dev(value_w), row),
            opacity: 1.,
        },
        Part {
            name: "rail",
            bounds: rect(rail_left, cy - track / 2., rail_right - rail_left, track),
            opacity: 1.,
        },
        Part {
            name: "fill",
            bounds: rect(rail_left, cy - track / 2., knob - rail_left, track),
            opacity: 1.,
        },
        Part {
            name: "thumb",
            bounds: rect(knob - tw / 2., cy - th / 2., tw, th),
            opacity: 1.,
        },
        Part {
            name: "bubble",
            bounds: rect(bx - bw / 2., b_bottom - bh, bw, bh),
            opacity: shown,
        },
        Part {
            name: "bubble-text",
            bounds: rect(
                centred(bx, bubble_text_w),
                b_bottom - bh,
                dev(bubble_text_w),
                bh,
            ),
            opacity: shown,
        },
    ];
    parts.retain(|part| part.bounds.size.width >= 0.);
    parts
}

/// The elastic slider's state: value range and step, the motion model and its clock.
pub struct ElasticSliderState {
    pub(crate) min: f32,
    pub(crate) max: f32,
    step: f32,
    /// The motion.
    pub model: ElasticModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed>>,
    focus: FocusHandle,
    /// The value last emitted as a change: the controlled builder (`generic::Slider`) moves it with the app's value,
    /// so the app's own value is never reported back.
    pub(crate) last: f32,
    /// A finger's drag on the track, which the model takes as a press, moves and a release.
    touch: TouchHold,
}

/// The model's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    /// Seconds since the app's epoch, read from the system clock every frame.
    Live(web_time::Instant),
    /// A time a harness sets; nothing advances on its own.
    Virtual(f64),
}

impl Clock {
    /// The time now, seconds.
    pub fn now(&self) -> f64 {
        match self {
            Clock::Live(epoch) => epoch.elapsed().as_secs_f64(),
            Clock::Virtual(t) => *t,
        }
    }
}

impl EventEmitter<SliderEvent> for ElasticSliderState {}

impl ElasticSliderState {
    /// 0..=100 in steps of 1, at `value`, on the live clock.
    pub fn new(value: f32, cx: &mut Context<Self>) -> Self {
        Self::with_range(0., 100., 1., value, cx)
    }

    /// `min..=max` in steps of `step` (none for `0`), at `value`, on the live clock. A range with no width
    /// (`max <= min`) becomes `min..=min + 1`, so the knob's fraction stays defined.
    pub fn with_range(min: f32, max: f32, step: f32, value: f32, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        let max = if max > min { max } else { min + 1. };
        let value = value.clamp(min, max);
        Self {
            min,
            max,
            step,
            model: ElasticModel::new((value - min) / (max - min), clock.now()),
            clock,
            journal: None,
            focus: cx.focus_handle(),
            last: value,
            touch: TouchHold::IDLE,
        }
    }

    /// The value: the knob's while held, else where it rests, on the step grid.
    pub fn value(&self) -> f32 {
        self.value_of(&self.model)
    }

    /// The value `model` shows (a replayed model, for a harness).
    pub fn value_of(&self, model: &ElasticModel) -> f32 {
        let raw = self.min + model.fraction() * (self.max - self.min);
        super::snap_to_step(raw, self.min, self.max, self.step)
    }

    /// Applies `input` now: records it, advances the model, emits the value events.
    pub fn input(&mut self, input: Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
        if let Input::Release = input {
            // The knob rests on the step grid, as the original rounds to whole percent on release.
            let fraction = (self.value() - self.min) / (self.max - self.min);
            self.model.hold = Hold::Free { target: fraction };
        }
        let value = self.value();
        let event = match input {
            Input::Press(_) => Some(SliderEvent::Start(SliderValue::Single(value))),
            Input::Release | Input::Jump(_) => {
                Some(SliderEvent::Release(SliderValue::Single(value)))
            }
            Input::Move(_) | Input::Width(_) => None,
        };
        if let Some(event) = event {
            cx.emit(event);
        }
        if value != self.last {
            self.last = value;
            cx.emit(SliderEvent::Change(SliderValue::Single(value)));
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        // ARIA slider pattern: arrows step (a hundredth of the range when continuous); Page and Shift take a
        // tenth of it, on the step grid when there is one.
        let range = self.max - self.min;
        let small = if self.step > 0. {
            self.step
        } else {
            range / 100.
        };
        let large = if self.step > 0. {
            ((range / 10.) / self.step).round().max(1.) * self.step
        } else {
            range / 10.
        };
        let step = if event.keystroke.modifiers.shift {
            large
        } else {
            small
        };
        let value = self.value();
        let target = match event.keystroke.key.as_str() {
            "left" | "down" => value - step,
            "right" | "up" => value + step,
            "pagedown" => value - large,
            "pageup" => value + large,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        let target = target.clamp(self.min, self.max);
        self.input(Input::Jump((target - self.min) / (self.max - self.min)), cx);
    }
}

/// The font the slider's text is drawn in: the window's text style in the theme's family.
pub fn elastic_font(window: &Window, cx: &App) -> gpui::Font {
    let mut font = window.text_style().font();
    if let Some(family) = cx.theme().text.font_family.clone() {
        font.family = family;
    }
    // Owner's Avoid #17: numbers in tabular digits, so the value does not jitter as it changes.
    font.features = gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    font
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic slider element.
#[derive(IntoElement)]
pub struct ElasticSlider {
    state: Entity<ElasticSliderState>,
    label: SharedString,
    width: Width,
    max_w: Option<f32>,
    metrics: Option<ElasticMetrics>,
    tuning: Option<ElasticTuning>,
    on_parts: Option<PartsHook>,
    tier: crate::surface::SurfaceTier,
}

impl ElasticSlider {
    /// A slider over `state`, labelled "Volume" as the owner's design, filling its column (the owner's design at
    /// 300 px in a 300 px column).
    pub fn new(state: &Entity<ElasticSliderState>) -> Self {
        Self {
            state: state.clone(),
            label: "Volume".into(),
            width: Width::Fill,
            max_w: None,
            metrics: None,
            tuning: None,
            on_parts: None,
            tier: crate::surface::SurfaceTier::Ground,
        }
    }

    /// The tier the slider sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); its
    /// fill, track and text resolve against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_slider.metrics`).
    pub fn metrics(mut self, metrics: ElasticMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's (`theme.parts.elastic_slider.tuning`).
    pub fn tuning(mut self, tuning: ElasticTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The label above the track; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px: fixed, over filling the column.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Width::Fixed(width);
        self
    }

    /// How it takes its width, over filling the column.
    pub fn sizing(mut self, width: Width) -> Self {
        self.width = width;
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

/// Colours per part, from the neutral theme's roles.
struct Paints {
    rail: Hsla,
    fill: Hsla,
    bubble: Hsla,
    bubble_text: Hsla,
    label: Hsla,
    value: Hsla,
}

impl RenderOnce for ElasticSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Instance over theme over the derived default (the theme's tokens default to it).
        let tokens = cx.theme().parts.elastic_slider;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let colors = cx.theme().colors_on(self.tier);
        let paints = Paints {
            rail: colors.secondary,
            fill: colors.primary,
            bubble: colors.foreground,
            bubble_text: colors.background,
            label: colors.muted_foreground,
            value: colors.foreground,
        };
        let state = self.state.clone();
        // The clock advances the model before anything is measured, so every part reads the same instant.
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
        });
        let (model, value, focus) = {
            let s = state.read(cx);
            (s.model.clone(), s.value(), s.focus.clone())
        };
        let (min_value, max_value) = {
            let s = state.read(cx);
            (s.min, s.max)
        };
        let font = elastic_font(window, cx);
        let label = self.label.clone();
        let on_parts = self.on_parts;
        let held = matches!(model.hold, Hold::Held { .. });
        let paint_state = state.clone();
        let key_state = state.clone();
        let root = div()
            .id(("elastic-slider", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Slider)
            .aria_label(label.clone())
            .aria_numeric_value(f64::from(value))
            .aria_min_numeric_value(f64::from(min_value))
            .aria_max_numeric_value(f64::from(max_value));
        // Hugging (by choice only): the least width; it has no content width of its own.
        let min = metrics.min_width();
        self.width
            .apply(root, min, min, self.max_w)
            .h(px(metrics.height()))
            .on_key_down(move |event, _, cx| key_state.update(cx, |s, cx| s.key(event, cx)))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let area = Bounds::new(
                            point(
                                bounds.origin.x,
                                bounds.origin.y + px(metrics.label_row + metrics.gap),
                            ),
                            size(bounds.size.width, px(metrics.area)),
                        );
                        window.insert_hitbox(area, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let shape =
                            |text: SharedString, size: f32, color: Hsla, window: &mut Window| {
                                let run = TextRun {
                                    len: text.len(),
                                    font: font.clone(),
                                    color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                window
                                    .text_system()
                                    .shape_line(text, px(size), &[run], None)
                            };
                        let value_text: SharedString = format!("{value}").into();
                        let value_line =
                            shape(value_text.clone(), metrics.font, paints.value, window);
                        // The label takes the row less the value and a gap, cut with an ellipsis past that.
                        let label_line = fitted_line(
                            window,
                            &label,
                            &font,
                            metrics.font,
                            paints.label,
                            f32::from(bounds.size.width - value_line.width) - metrics.gap,
                        );
                        let label = label_line.text.clone();
                        let bubble_line =
                            shape(value_text, metrics.bubble_font, paints.bubble_text, window);
                        let track_px = f32::from(bounds.size.width);
                        // The knob's travel: the track less the knob, so the knob stays inside it.
                        let travel = (track_px - metrics.thumb).max(0.);
                        if model.width != travel {
                            paint_state.update(cx, |s, cx| s.input(Input::Width(travel), cx));
                        }
                        let widths = [
                            (label.to_string(), metrics.font, f32::from(label_line.width)),
                            (value.to_string(), metrics.font, f32::from(value_line.width)),
                            (
                                value.to_string(),
                                metrics.bubble_font,
                                f32::from(bubble_line.width),
                            ),
                        ];
                        let measure = |text: &str, font: f32| {
                            widths
                                .iter()
                                .find(|(t, f, _)| t == text && *f == font)
                                .map_or(0., |(_, _, w)| *w)
                        };
                        let value_string = value.to_string();
                        let frame = Frame {
                            origin: bounds.origin,
                            width: track_px,
                            scale: s,
                            metrics,
                            label: &label,
                            value: &value_string,
                            measure: &measure,
                        };
                        let model = paint_state.read(cx).model.clone();
                        let parts = elastic_parts(&model, &frame);
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for part in &parts {
                            if part.opacity <= 0. {
                                continue;
                            }
                            let b = logical(&part.bounds);
                            let radius =
                                px(part.bounds.size.height.min(part.bounds.size.width) / 2. / s);
                            let quad = |color: Hsla, radius: Pixels| {
                                gpui::fill(b, color.opacity(part.opacity))
                                    .corner_radii(gpui::Corners::all(radius))
                            };
                            let line_h = b.size.height;
                            let text = |line: &gpui::ShapedLine,
                                        window: &mut Window,
                                        cx: &mut App| {
                                window.with_element_opacity(Some(part.opacity), |window| {
                                    line.paint(b.origin, line_h, TextAlign::Left, None, window, cx)
                                })
                            };
                            // Part → how it is drawn. A new part adds a row.
                            let painted = match part.name {
                                "rail" => {
                                    window.paint_quad(quad(paints.rail, radius));
                                    Ok(())
                                }
                                "fill" => {
                                    window.paint_quad(quad(paints.fill, radius));
                                    Ok(())
                                }
                                "thumb" => {
                                    window.paint_quad(quad(paints.fill, radius));
                                    Ok(())
                                }
                                "bubble" => {
                                    window
                                        .paint_quad(quad(paints.bubble, px(metrics.bubble_radius)));
                                    Ok(())
                                }
                                "bubble-text" => text(&bubble_line, window, cx),
                                "label" => text(&label_line, window, cx),
                                "value" => text(&value_line, window, cx),
                                _ => Ok(()),
                            };
                            if let Err(error) = painted {
                                log::warn!("elastic slider: {error}");
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        // Pointer: a press in the pointer area holds the knob; moves and the release go anywhere.
                        let along = move |position: Point<Pixels>| {
                            f32::from(position.x - bounds.origin.x) - metrics.thumb / 2.
                        };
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
                                        s.input(Input::Press(along(event.position)), cx)
                                    }
                                });
                            }
                        });
                        // Touch: a won finger drag feeds the mouse's press, moves and release.
                        on_touch_pointer(
                            window,
                            &paint_state,
                            TouchDragKind::Horizontal,
                            |s| &mut s.touch,
                            move |_, _, window| hitbox.is_hovered(window),
                            move |s, pointer, window, cx| match pointer {
                                TouchPointer::Down(at) => {
                                    window.focus(&s.focus, cx);
                                    s.input(Input::Press(along(at)), cx)
                                }
                                TouchPointer::Move(at) => s.input(Input::Move(along(at)), cx),
                                TouchPointer::Up => s.input(Input::Release, cx),
                            },
                        );
                        if held {
                            let move_state = paint_state.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, window, cx| {
                                    if phase.bubble() {
                                        move_state.update(cx, |s, cx| {
                                            if s.touch.is_own(window) {
                                                s.input(Input::Move(along(event.position)), cx)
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
                                        s.input(Input::Release, cx)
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
