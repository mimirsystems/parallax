// Ported from the owner's design: overlays.tsx `Input` and overlays.css `.ur-o-field` (a raised, borderless 44 px field,
// 14 px left padding, 13 px radius, a label above, a hint line below that swaps its text). Changed ("calmer", owner,
// 2026-12-04): the label floats into the field instead of sitting above it (one left edge for label, value and hint),
// the 1 px focus glow is a 2 px indicator that grows from the centre of the field's bottom edge, the shake on error is
// a colour morph with the hint's text sliding in; every number is a derived, cited field ([`geometry`]); a fixed-step
// clock replays any motion at sub-frame times. The editor is the existing [`TextField`], restyled borderless.

//! The elastic text field: a filled, borderless field around the existing [`TextField`] editor. A floating label,
//! the value, a focus indicator that morphs, and helper or error text, all on whole device pixels. Its motion is a
//! pure model ([`FieldModel`]) advanced by an explicit clock; its geometry is a pure function ([`field_parts`]).

use std::rc::Rc;

use gpui::{
    App, Bounds, Context, Entity, Font, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, TextAlign, TextRun, Window, canvas, div, point, px, size, transparent_black,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use super::{Editing, TextField};
use crate::capsize::first_baseline;
use crate::fluid::Width;
use crate::part_draw::stroke_polyline;
use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, dev, elastic_font, even, even_const, rect,
    rule, spring_for,
};
use crate::switch::elastic::{contrast, mix};
use crate::{ActiveTheme as _, theme_tokens::ColorTokens};

/// Progress springs run in hundredths so `spring_step`'s rest band (0.02) is a fiftieth of a pixel at most.
const UNIT: f32 = 100.;

/// The field's base numbers. Every default in [`FieldMetrics`] and [`FieldTuning`] derives from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x.
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// Line-height ratio (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Value, label-at-rest and option font size, px (owner's field 15 px, toggle label 14 px).
    pub font: f32,
    /// The floated label's and helper text's size: font − u.
    pub small: f32,
    /// Label float time, s (Material short 200 ms).
    pub float_time: f32,
    /// Focus indicator time, s (Material medium 300 ms, as the switch's settle).
    pub bar_time: f32,
    /// Error colour and helper swap time, s (Material short 200 ms).
    pub error_time: f32,
    /// Icon morph time, s (Material short 200 ms).
    pub icon_time: f32,
    /// Exits take this fraction of an entrance (owner's Encouraged #1: exits about 20% faster).
    pub exit: f32,
    /// Least contrast for text (WCAG 1.4.3).
    pub text_contrast: f32,
    /// Least contrast for the indicator and icons (WCAG 1.4.11).
    pub ui_contrast: f32,
}

impl FieldBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        small: 12.,
        float_time: 0.2,
        bar_time: 0.3,
        error_time: 0.2,
        icon_time: 0.2,
        exit: 0.8,
        text_contrast: 4.5,
        ui_contrast: 3.,
    };
}

impl Default for FieldBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px. Every default derives from [`FieldBase`] ([`FieldMetrics::derive`]); the formula and reason of
/// each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMetrics {
    /// The base numbers these were derived from.
    pub base: FieldBase,
    /// Field height: T = 44.
    pub height: f32,
    /// Left and right padding; label, value and helper text share this left edge: 6u = 12.
    pub pad_x: f32,
    /// Corner radius: 6u = 12 (the owner's 13 on the grid).
    pub radius: f32,
    /// Value and resting label size: base font = 14.
    pub font: f32,
    /// Floated label and helper size: base small = 12.
    pub small: f32,
    /// Value row: even(font·√2) = 20.
    pub value_row: f32,
    /// Floated label row: even(small·√2) = 16.
    pub label_row: f32,
    /// Focus indicator thickness: u = 2.
    pub indicator_h: f32,
    /// Gap from the field to its helper text: 2u = 4.
    pub helper_gap: f32,
    /// Helper row: even(small·√2) = 16.
    pub helper_row: f32,
    /// Icon box: the value row = 20.
    pub icon: f32,
    /// Gap between an icon and the value: 4u = 8.
    pub icon_gap: f32,
    /// Keeps the helper/error row's room whether or not text shows, so setting an error never changes the box size.
    pub reserve_helper: bool,
}

impl FieldMetrics {
    /// Every size from `b`.
    pub const fn derive(b: FieldBase) -> Self {
        Self {
            base: b,
            height: b.target,
            pad_x: 6. * b.u,
            radius: 6. * b.u,
            font: b.font,
            small: b.small,
            value_row: even_const(b.font * b.line),
            label_row: even_const(b.small * b.line),
            indicator_h: b.u,
            helper_gap: 2. * b.u,
            helper_row: even_const(b.small * b.line),
            icon: even_const(b.font * b.line),
            icon_gap: 4. * b.u,
            reserve_helper: true,
        }
    }

    /// The owner's design, derived from [`FieldBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(FieldBase::DEFAULT);

    /// The resting label's top: centred in the field.
    pub fn label_rest_top(&self) -> f32 {
        (self.height - self.value_row) / 2.
    }

    /// The floated label's top: label and value rows stacked, centred in the field.
    pub fn label_float_top(&self) -> f32 {
        (self.height - self.label_row - self.value_row) / 2.
    }

    /// The value row's top: under the floated label, or centred when there is no label.
    pub fn value_top(&self, labelled: bool) -> f32 {
        match labelled {
            true => self.label_float_top() + self.label_row,
            false => self.label_rest_top(),
        }
    }

    /// The value's left edge: the padding, then an icon and its gap when a leading icon is shown.
    pub fn value_left(&self, lead: Lead) -> f32 {
        match lead {
            Lead::None => self.pad_x,
            Lead::Search => self.pad_x + self.icon + self.icon_gap,
        }
    }

    /// The value's right inset: the padding, then an icon and its gap when a trailing chevron is shown.
    pub fn value_right(&self, trail: Trail) -> f32 {
        match trail {
            Trail::None => self.pad_x,
            Trail::Chevron => self.pad_x + self.icon + self.icon_gap,
        }
    }

    /// Its least width while filling: both icon columns and one target (T) of text between them.
    pub fn min_width(&self) -> f32 {
        self.value_left(Lead::Search) + self.value_right(Trail::Chevron) + self.base.target
    }
}

impl Default for FieldMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// A spring's (stiffness, damping) going in and coming out.
pub type InOut = ((f32, f32), (f32, f32));

/// The feel's numbers, derived from the metrics' base ([`FieldTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldTuning {
    /// The label's float, in and out.
    pub float: InOut,
    /// The focus indicator's growth, in and out.
    pub bar: InOut,
    /// The error colour and hint swap, in and out.
    pub error: InOut,
    /// The leading icon's morph, in and out.
    pub icon: InOut,
}

impl FieldTuning {
    /// The feel from `m`'s base: ζ = 1 (no bounce on everyday UI, owner's Encouraged #13), exits `exit`× the time.
    pub fn derive(m: &FieldMetrics) -> Self {
        let b = m.base;
        let pair = |t: f32| (spring_for(1., t), spring_for(1., t * b.exit));
        Self {
            float: pair(b.float_time),
            bar: pair(b.bar_time),
            error: pair(b.error_time),
            icon: pair(b.icon_time),
        }
    }

    /// The calmer feel: derived from [`FieldMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&FieldMetrics::DESIGN)
    }
}

impl Default for FieldTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic field's defaults in the theme (`theme.parts.elastic_field`); an instance's override wins.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticFieldTokens {
    /// Sizes.
    pub metrics: FieldMetrics,
    /// The feel.
    pub tuning: FieldTuning,
}

/// What stands before the value. Add a variant with its icon, its row in [`FieldMetrics::value_left`] and in
/// [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lead {
    /// Nothing.
    #[default]
    None,
    /// A magnifier that morphs into a clear ×.
    Search,
}

/// What stands after the value. Add a variant like [`Lead`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Trail {
    /// Nothing.
    #[default]
    None,
    /// A chevron that turns with the list's opening.
    Chevron,
}

/// How a field is composed: what leads, what trails, whether it has a floating label and a helper line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Config {
    /// The leading icon.
    pub lead: Lead,
    /// The trailing icon.
    pub trail: Trail,
    /// A floating label.
    pub labelled: bool,
    /// A helper line under the field (its room is kept whether or not text shows, so nothing reflows).
    pub helper: bool,
}

/// The field's geometry table for `m`, `t` and `cfg`: every size, position, gap, radius and timing, derived. Add a row
/// per new dimension; the harness shows a part's rows, compares each with the derived defaults' and checks every
/// measured row in every replayed frame.
pub fn geometry(m: &FieldMetrics, t: &FieldTuning, cfg: Config) -> Vec<Rule> {
    let b = &m.base;
    let mut rows = vec![
        rule("base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the switch and slider).", When::Spec, Measure::None),
        rule("base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). The field is one target tall.", When::Spec, Measure::None),
        rule("field", "size constant across phases (height)", m.height, "h = T in every phase", "Owner-passed pattern (the Button): the box never changes size when its state changes; the whole field takes the press. Helper room is reserved by `reserve_helper`, so an error never resizes it.", When::Always, Measure::Height("field")).tol(0.5),
        rule("value", "value slot constant", m.value_left(cfg.lead), "value_left − field_left, every phase", "Changing text crossfades in place at one x and one baseline; the slot never moves.", When::Always, Measure::Distance(("field", Side::Left), ("value", Side::Left))).tol(0.5),
        rule("field", "field radius", m.radius, "r = 6u", "The owner's 13 on the 2 px grid. No border (owner's Avoid #8): a filled surface carries the shape.", When::Spec, Measure::None),
        rule("field", "side padding", m.pad_x, "pad = 6u", "The owner's 14 on the grid; equal at both ends. The label, value and helper text start at this one left edge.", When::Spec, Measure::None),
        rule("value", "value size", m.font, "font = 14", "The owner's toggle and label size; no negative kerning (Avoid #4), sentence case, no period (Avoid #18, #20).", When::Spec, Measure::None),
        rule("value", "value row", m.value_row, "even(font·√2) = 20", "Inside the 1.3–1.5 UI line-height band, on an even pixel so the text box centres on a whole line.", When::Always, Measure::Height("value")),
        rule("value", "value left inset", m.value_left(cfg.lead), match cfg.lead { Lead::None => "pad", Lead::Search => "pad + icon + gap = 12 + 20 + 8" }, "The value starts at the shared left edge; a leading icon pushes it right by the icon and one 4u gap.", When::Always, Measure::Distance(("field", Side::Left), ("value", Side::Left))),
        rule("value", "value right inset", m.value_right(cfg.trail), match cfg.trail { Trail::None => "pad", Trail::Chevron => "pad + icon + gap" }, "Equal to the left padding unless a trailing chevron needs its box.", When::Always, Measure::Distance(("value", Side::Right), ("field", Side::Right))),
        rule("indicator", "indicator thickness", m.indicator_h, "u = 2", "WCAG 2.4.7 focus visible with 1.4.11 3:1; the owner's focus outline is 2 px. A bar, not a ring: it stays inside the field's silhouette (no bordered container, Avoid #8).", When::Spec, Measure::None),
        rule("indicator", "indicator flush", 0., "indicator_bottom − field_bottom = 0", "Sits on the field's bottom edge in every frame while shown, inside the straight run between the corner arcs.", When::Always, Measure::Distance(("indicator", Side::Bottom), ("field", Side::Bottom))),
        rule("indicator", "indicator centred", 0., "indicator_cx − field_cx = 0", "It grows from the centre outwards, so it stays centred at every width (width even, field even).", When::Always, Measure::Distance(("field", Side::CentreX), ("indicator", Side::CentreX))),
    ];
    if cfg.labelled {
        rows.extend([
            rule("label", "floated size", m.small, "small = font − u = 12", "Smallest comfortable label (Material label-small 11–12); the label shrinks by one grid unit.", When::Spec, Measure::None),
            rule("label", "floated row", m.label_row, "even(small·√2) = 16", "As the value row: line-height band on an even pixel.", When::Always, Measure::None),
            rule("label", "floating label is one text travelling", 0., "same text, left edge fixed", "The label is the SAME text moving and shrinking (morph over teleport); the crossfade-in-place rule is for text that CHANGES (the select value, the helper and error text).", When::Spec, Measure::None),
            rule("label", "label left edge", 0., "label_left − value_left = 0", "Label and value share one left edge, in every frame of the float.", When::Always, Measure::Distance(("label", Side::Left), ("value", Side::Left))),
            rule("label", "label at rest centred", 0., "label_cy − field_cy = 0", "An empty, unfocused field shows the label in the value's place, centred on the field's centre line.", When::RestAtMin, Measure::Distance(("field", Side::CentreY), ("label", Side::CentreY))),
            rule("label", "label floated top", (m.height - m.label_row - m.value_row) / 2., "(T − label_row − value_row)/2 = 4", "Label row and value row stack, centred as a pair: the gap above equals the gap below.", When::RestAtMax, Measure::Distance(("field", Side::Top), ("label", Side::Top))),
            rule("label", "label meets value", 0., "value_top − label_bottom = 0", "Rows touch: no gap between the floated label and the value.", When::RestAtMax, Measure::Distance(("label", Side::Bottom), ("value", Side::Top))),
            rule("value", "value bottom inset", (m.height - m.label_row - m.value_row) / 2., "(T − label_row − value_row)/2 = 4", "Equal to the inset above the floated label.", When::RestAtMax, Measure::Distance(("value", Side::Bottom), ("field", Side::Bottom))),
        ]);
    } else {
        rows.push(rule(
            "value",
            "value centred",
            0.,
            "value_cy − field_cy = 0",
            "One centre line: the value row is centred in the field (both even).",
            When::Always,
            Measure::Distance(("field", Side::CentreY), ("value", Side::CentreY)),
        ));
    }
    if cfg.lead == Lead::Search {
        rows.extend([
            rule("icon", "icon size", m.icon, "icon = value_row = 20", "The icon is as tall as the text line, so it centres optically with the cap height of the value.", When::Always, Measure::Width("icon")),
            rule("icon", "icon left inset", m.pad_x, "pad = 6u", "Same left edge as every other part.", When::Always, Measure::Distance(("field", Side::Left), ("icon", Side::Left))),
            rule("icon", "icon slot centre constant", m.pad_x + m.icon / 2., "icon_cx − field_left = pad + icon/2, every phase", "Owner-passed pattern (the Button): one fixed slot, magnifier and × morph inside it and never move; the box never changes size across phases.", When::Always, Measure::Distance(("field", Side::Left), ("icon", Side::CentreX))).tol(0.5),
            rule("icon", "icon centred", 0., "icon_cy − field_cy = 0", "One centre line for icon, value and field.", When::Always, Measure::Distance(("field", Side::CentreY), ("icon", Side::CentreY))),
            rule("icon", "icon to value gap", m.icon_gap, "gap = 4u = 8", "Two grid units of breathing room per side of the icon's visual edge (the strokes sit inside the box).", When::Always, Measure::Distance(("icon", Side::Right), ("value", Side::Left))),
            rule("icon", "icon target", b.target, "hit = T wide × T tall", "Fitts: the clear × is tapped; its target is the whole leading 44 px column.", When::Spec, Measure::None),
        ]);
    }
    if cfg.trail == Trail::Chevron {
        rows.extend([
            rule(
                "chevron",
                "chevron size",
                m.icon,
                "icon = value_row = 20",
                "As the leading icon: one icon size across the field family.",
                When::Always,
                Measure::Width("chevron"),
            ),
            rule(
                "chevron",
                "chevron right inset",
                m.pad_x,
                "pad = 6u",
                "Mirrors the left padding.",
                When::Always,
                Measure::Distance(("chevron", Side::Right), ("field", Side::Right)),
            ),
            rule(
                "chevron",
                "chevron slot centre constant",
                m.pad_x + m.icon / 2.,
                "field_right − chevron_cx = pad + icon/2, every phase",
                "One fixed slot: the chevron turns inside it and never moves.",
                When::Always,
                Measure::Distance(("chevron", Side::CentreX), ("field", Side::Right)),
            )
            .tol(0.5),
            rule(
                "chevron",
                "chevron centred",
                0.,
                "chevron_cy − field_cy = 0",
                "One centre line.",
                When::Always,
                Measure::Distance(("field", Side::CentreY), ("chevron", Side::CentreY)),
            ),
        ]);
    }
    if cfg.helper {
        rows.extend([
            rule(
                "helper",
                "helper size",
                m.small,
                "small = 12",
                "Secondary text one unit under the value (owner's hint 13 px on the grid).",
                When::Spec,
                Measure::None,
            ),
            rule(
                "helper",
                "helper row",
                m.helper_row,
                "even(small·√2) = 16",
                "Line-height band on an even pixel.",
                When::Always,
                Measure::Height("helper"),
            ),
            rule(
                "helper",
                "helper gap",
                m.helper_gap,
                "2u = 4",
                "Close enough to read as the field's own text, a grid step apart.",
                When::Always,
                Measure::Distance(("field", Side::Bottom), ("helper", Side::Top)),
            ),
            rule(
                "helper",
                "helper left edge",
                m.pad_x,
                "pad = 6u",
                "Under the value's left edge: label, value and helper text share one left edge.",
                When::Always,
                Measure::Distance(("field", Side::Left), ("helper", Side::Left)),
            ),
        ]);
    }
    rows.extend([
        rule("colour", "contrast", b.text_contrast, "text ≥ 4.5:1, indicator and icons ≥ 3:1", "WCAG 1.4.3 and 1.4.11, light and dark; roles only (Avoid #7): the first role that passes is used, never opacity. Disabled uses muted roles (WCAG exempts it).", When::Spec, Measure::None),
        rule("motion", "morph, never teleport", 0., "label, indicator, error colour and icon are springs", "Every state change reshapes or travels from what is on screen; an interruption retargets from the current value and velocity.", When::Spec, Measure::None),
        rule("motion", "float spring", t.float.0.0, "ζ = 1, t = 0.2 s, ω = 5.83/t", "Material short 200 ms, critically damped (Encouraged #13).", When::Spec, Measure::None),
        rule("motion", "float exit spring", t.float.1.0, "t × 0.8", "Encouraged #1: exits about 20% faster than entrances.", When::Spec, Measure::None),
        rule("motion", "indicator spring", t.bar.0.0, "ζ = 1, t = 0.3 s", "Material medium 300 ms: the body (label) moves first, the indicator settles a beat later (Overlap).", When::Spec, Measure::None),
        rule("motion", "error spring", t.error.0.0, "ζ = 1, t = 0.2 s", "The error colour and the helper's text slide are one spring; the text travels one grid unit, along a straight line (no arc: it moves 2 px).", When::Spec, Measure::None),
        rule("motion", "icon spring", t.icon.0.0, "ζ = 1, t = 0.2 s", "Magnifier and × are one skeleton of strokes moved by this spring.", When::Spec, Measure::None),
    ]);
    rows
}

/// What the field is asked to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FieldTarget {
    /// The editor has keyboard focus.
    pub focused: bool,
    /// The editor holds text.
    pub filled: bool,
    /// An error message shows.
    pub error: bool,
    /// Counts changes of the shown value (a select's choice): each starts a crossfade in place.
    pub value_id: u32,
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldInput {
    /// The field now shows `target`.
    Show(FieldTarget),
}

/// The field's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldModel {
    /// The feel.
    pub tuning: FieldTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// What it moves toward.
    pub target: FieldTarget,
    /// Label float, 0 resting, `UNIT` floated.
    pub float: SpringState,
    /// Focus indicator extent, 0 none, `UNIT` full.
    pub bar: SpringState,
    /// Error colour and message, 0 helper, `UNIT` error.
    pub error: SpringState,
    /// Leading icon, 0 magnifier, `UNIT` clear ×.
    pub icon: SpringState,
    /// The value text: 0 the old text, `UNIT` the new one (changing text crossfades in place at one x and baseline).
    pub value: SpringState,
}

impl FieldModel {
    /// At rest showing `target`, at time `t`.
    pub fn new(target: FieldTarget, t: f64) -> Self {
        let at = |on: bool| SpringState {
            x: if on { UNIT } else { 0. },
            v: 0.,
        };
        Self {
            tuning: FieldTuning::calm(),
            time: t,
            target,
            float: at(target.focused || target.filled),
            bar: at(target.focused || target.error),
            error: at(target.error),
            icon: at(target.filled),
            value: at(true),
        }
    }

    /// Label float 0..1.
    pub fn floated(&self) -> f32 {
        self.float.x / UNIT
    }

    /// Indicator extent 0..1.
    pub fn bar_extent(&self) -> f32 {
        self.bar.x / UNIT
    }

    /// Error weight 0..1.
    pub fn error_weight(&self) -> f32 {
        self.error.x / UNIT
    }

    /// Value crossfade 0 (old text) to 1 (new text).
    pub fn value_fade(&self) -> f32 {
        self.value.x / UNIT
    }

    /// Icon morph 0..1.
    pub fn icon_morph(&self) -> f32 {
        self.icon.x / UNIT
    }

    fn goals(&self) -> [(SpringState, f32); 5] {
        let on = |b: bool| if b { UNIT } else { 0. };
        let t = self.target;
        [
            (self.float, on(t.focused || t.filled)),
            (self.bar, on(t.focused || t.error)),
            (self.error, on(t.error)),
            (self.icon, on(t.filled)),
            (self.value, UNIT),
        ]
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        self.goals().iter().any(|(s, to)| s.v != 0. || s.x != *to)
    }

    /// Steps the springs up to `t` (whole steps; the rest waits for the next call).
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input: the springs retarget from where they are.
    pub fn apply(&mut self, timed: Timed<FieldInput>) {
        self.advance_to(timed.t);
        match timed.input {
            FieldInput::Show(target) => {
                // A new value starts its crossfade from the old text (fully shown), never from nothing.
                if target.value_id != self.target.value_id {
                    self.value = SpringState { x: 0., v: 0. };
                }
                self.target = target;
            }
        }
    }

    fn step(&mut self, dt: f32) {
        let tuning = self.tuning;
        let [(_, float), (_, bar), (_, error), (_, icon), (_, value)] = self.goals();
        follow(&mut self.float, float, tuning.float, dt);
        follow(&mut self.bar, bar, tuning.bar, dt);
        follow(&mut self.error, error, tuning.error, dt);
        follow(&mut self.icon, icon, tuning.icon, dt);
        follow(&mut self.value, value, tuning.float, dt);
    }
}

/// One spring step toward `to`, with the entrance's spring going up and the exit's coming down.
pub(crate) fn follow(s: &mut SpringState, to: f32, (enter, exit): InOut, dt: f32) {
    let (k, c) = if to >= s.x { enter } else { exit };
    spring_step(s, to, k, c, dt);
}

/// What [`field_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The field's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The field's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// How it is composed.
    pub config: Config,
    /// The label, empty for none.
    pub label: &'a str,
    /// The label's width at the value's size, logical px.
    pub label_width: f32,
    /// The visible helper or error text's width, logical px.
    pub helper_width: f32,
    /// Sizes.
    pub metrics: FieldMetrics,
}

/// The field's parts for `model`, in drawing order, device px: every edge a whole pixel and every centred part an
/// even size about a whole-pixel centre, so GPUI's edge snapping draws exactly these rectangles.
pub fn field_parts(model: &FieldModel, f: &Frame) -> Vec<Part> {
    let (s, m, cfg) = (f.scale, f.metrics, f.config);
    let (ox, oy) = (
        dev(f32::from(f.origin.x) * s),
        dev(f32::from(f.origin.y) * s),
    );
    let (w, h) = (even(f.width * s), even(m.height * s));
    let pad = dev(m.pad_x * s);
    let icon = even(m.icon * s);
    let cy = oy + h / 2.;
    let vrow = even(m.value_row * s);
    let vleft = ox + dev(m.value_left(cfg.lead) * s);
    let vright = ox + w - dev(m.value_right(cfg.trail) * s);
    let vtop = oy + dev(m.value_top(cfg.labelled) * s);
    let p = model.floated();
    // The label: its size, row and top run from the resting values to the floated ones; the left edge never moves.
    let lerp = |a: f32, b: f32| a + (b - a) * p;
    let lsize = lerp(m.font, m.small);
    let lrow = even(lerp(m.value_row, m.label_row) * s);
    let ltop = oy + dev(lerp(m.label_rest_top(), m.label_float_top()) * s);
    let bar_max = w - 2. * dev(m.radius * s);
    let bar = even(bar_max * model.bar_extent());
    let ind = dev(m.indicator_h * s);
    let mut parts = vec![
        Part {
            name: "field",
            bounds: rect(ox, oy, w, h),
            opacity: 1.,
        },
        Part {
            name: "indicator",
            bounds: rect(ox + (w - bar) / 2., oy + h - ind, bar, ind),
            opacity: if bar > 0. { 1. } else { 0. },
        },
        Part {
            name: "value",
            bounds: rect(vleft, vtop, vright - vleft, vrow),
            opacity: 1.,
        },
        Part {
            name: "label",
            bounds: rect(
                ox + pad,
                ltop,
                dev(f.label_width * lsize / m.font * s),
                lrow,
            ),
            opacity: if cfg.labelled && !f.label.is_empty() {
                1.
            } else {
                0.
            },
        },
        Part {
            name: "icon",
            bounds: rect(ox + pad, cy - icon / 2., icon, icon),
            opacity: if cfg.lead == Lead::None { 0. } else { 1. },
        },
        Part {
            name: "chevron",
            bounds: rect(ox + w - pad - icon, cy - icon / 2., icon, icon),
            opacity: if cfg.trail == Trail::None { 0. } else { 1. },
        },
    ];
    parts.push(Part {
        name: "helper",
        bounds: rect(
            ox + pad,
            oy + h + dev(m.helper_gap * s),
            dev(f.helper_width * s),
            even(m.helper_row * s),
        ),
        opacity: if cfg.helper { 1. } else { 0. },
    });
    parts
}

/// Whether `rule` holds for `model` now. Rest at min: label resting; at max: label floated.
pub fn applies(rule: &Rule, model: &FieldModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && model.float.x == 0.,
        When::RestAtMax => rest && model.float.x == UNIT,
        When::Shown | When::Spec => false,
    }
}

/// The colour that is first in `candidates` to reach `min` contrast on `on`, else `last`.
pub(crate) fn pick(candidates: &[Hsla], on: Hsla, min: f32, last: Hsla) -> Hsla {
    candidates
        .iter()
        .copied()
        .find(|c| contrast(*c, on) >= min)
        .unwrap_or(last)
}

/// The first named role in `candidates` that `ok` accepts, else the fallback (named so a report says it kicked in).
fn choose(
    candidates: &[(&'static str, Hsla)],
    ok: impl Fn(Hsla) -> bool,
    last: Hsla,
) -> (&'static str, Hsla) {
    candidates
        .iter()
        .copied()
        .find(|(_, c)| ok(*c))
        .unwrap_or(("foreground (FALLBACK: no preferred role passes)", last))
}

/// `c` with its alpha scaled by `a` (a fade; never used for emphasis).
pub(crate) fn fade(c: Hsla, a: f32) -> Hsla {
    Hsla { a: c.a * a, ..c }
}

/// The field's colours from the theme's roles (the `contrast` row of [`geometry`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The filled surface.
    pub fill: Hsla,
    /// Value and option text.
    pub text: Hsla,
    /// The resting label, helper text and icons.
    pub quiet: Hsla,
    /// The floated label while focused.
    pub active: Hsla,
    /// The focus indicator.
    pub indicator: Hsla,
    /// The error colour: text and indicator.
    pub error: Hsla,
}

impl Paints {
    /// From the theme, enabled or disabled.
    pub fn of(cx: &App, disabled: bool, base: &FieldBase) -> Self {
        Self::from_colors(&cx.theme().colors, disabled, base).0
    }

    /// From any palette: the paints and the role each coloured part took (the contrast rows print them).
    pub fn from_colors(
        c: &ColorTokens,
        disabled: bool,
        base: &FieldBase,
    ) -> (Self, [&'static str; 5]) {
        let fill = c.muted;
        let text_ok = |x: Hsla| contrast(x, fill) >= base.text_contrast;
        // The bar must read against the field and against the surface behind it (WCAG 1.4.11 on both).
        let bar_ok = |x: Hsla| {
            contrast(x, fill) >= base.ui_contrast && contrast(x, c.surface) >= base.ui_contrast
        };
        match disabled {
            false => {
                let text = choose(
                    &[
                        ("foreground", c.foreground),
                        ("muted_foreground", c.muted_foreground),
                    ],
                    text_ok,
                    c.foreground,
                );
                let quiet = choose(
                    &[
                        ("muted_foreground", c.muted_foreground),
                        ("foreground", c.foreground),
                    ],
                    text_ok,
                    c.foreground,
                );
                let active = choose(
                    &[
                        ("primary", c.primary),
                        ("ring", c.ring),
                        ("foreground", c.foreground),
                    ],
                    text_ok,
                    c.foreground,
                );
                let indicator = choose(
                    &[
                        ("ring", c.ring),
                        ("primary", c.primary),
                        ("foreground", c.foreground),
                    ],
                    bar_ok,
                    c.foreground,
                );
                let error = choose(
                    &[("danger", c.danger), ("foreground", c.foreground)],
                    text_ok,
                    c.foreground,
                );
                (
                    Self {
                        fill,
                        text: text.1,
                        quiet: quiet.1,
                        active: active.1,
                        indicator: indicator.1,
                        error: error.1,
                    },
                    [text.0, quiet.0, active.0, indicator.0, error.0],
                )
            }
            true => (
                Self {
                    fill,
                    text: c.muted_foreground,
                    quiet: c.muted_foreground,
                    active: c.muted_foreground,
                    indicator: c.muted_foreground,
                    error: c.muted_foreground,
                },
                ["muted_foreground"; 5],
            ),
        }
    }
}

macro_rules! names {
    ($p:literal) => {
        [
            concat!("value text on fill (", $p, ")"),
            concat!("resting label and helper on fill (", $p, ")"),
            concat!("floated label on fill (", $p, ")"),
            concat!("indicator on fill (", $p, ")"),
            concat!("indicator on surface (", $p, ")"),
            concat!("error text on fill (", $p, ")"),
            concat!("placeholder on fill (", $p, ")"),
        ]
    };
}

/// Contrast rows for the light and dark neutral palettes and the live theme: each row's value is the measured ratio
/// and its formula the role chosen (or the fallback). Spec rows: they are numbers of the palette, not of the screen.
pub fn contrast_rows(live: &ColorTokens, base: &FieldBase) -> Vec<Rule> {
    const NAMES: [[&str; 7]; 3] = [names!("light"), names!("dark"), names!("theme")];
    let mut rows = Vec::new();
    for (i, c) in [ColorTokens::NEUTRAL_LIGHT, ColorTokens::NEUTRAL_DARK, *live]
        .iter()
        .enumerate()
    {
        let (p, roles) = Paints::from_colors(c, false, base);
        let on_fill = |x: Hsla| contrast(x, p.fill);
        let values = [
            (on_fill(p.text), roles[0], base.text_contrast),
            (on_fill(p.quiet), roles[1], base.text_contrast),
            (on_fill(p.active), roles[2], base.text_contrast),
            (on_fill(p.indicator), roles[3], base.ui_contrast),
            (contrast(p.indicator, c.surface), roles[3], base.ui_contrast),
            (on_fill(p.error), roles[4], base.text_contrast),
            (
                on_fill(c.muted_foreground),
                "muted_foreground (the editor's own placeholder colour)",
                base.text_contrast,
            ),
        ];
        for (name, (value, role, _)) in NAMES[i].iter().zip(values) {
            rows.push(rule(
                "colour",
                name,
                value,
                role,
                "WCAG 1.4.3 (text 4.5:1) and 1.4.11 (indicator 3:1 on the field and on the surface), computed from the palette's own roles; the first role that passes is used, else the named fallback. Keyboard focus shows the bar even when the field is filled.",
                When::Spec,
                Measure::None,
            ));
        }
    }
    rows
}

/// Shapes `text` at `size` in `font` and paints it with its line box at `origin` (device-px aligned by the caller).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text(
    window: &mut Window,
    cx: &mut App,
    text: &SharedString,
    font: &Font,
    size: f32,
    color: Hsla,
    origin: Point<Pixels>,
    row: Pixels,
) {
    if text.is_empty() || color.a <= 0. {
        return;
    }
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.clone(), px(size), &[run], None);
    if let Err(error) = line.paint(origin, row, TextAlign::Left, None, window, cx) {
        log::warn!("elastic field: {error}");
    }
}

/// How far the value row moves so an unlabelled field's text sits on the shared first baseline
/// ([`first_baseline`]): its caps centred as the button's label, where the row centres its line box. Whole device
/// pixels; 0 with a floating label (two rows, not a one-line control).
pub(crate) fn value_shift(window: &Window, font: &Font, m: &FieldMetrics, labelled: bool) -> f32 {
    if labelled {
        return 0.;
    }
    let scale = window.scale_factor();
    let ts = window.text_system();
    let id = ts.resolve_font(font);
    let size = px(m.font);
    let (ascent, descent, cap) = (
        f32::from(ts.ascent(id, size)),
        f32::from(ts.descent(id, size)),
        f32::from(ts.cap_height(id, size)),
    );
    let top = (m.label_rest_top() * scale).round() / scale;
    // Where the row puts the baseline: GPUI centres ascent + descent in the line height.
    let line_baseline = top + (m.value_row - ascent - descent.abs()) / 2. + ascent;
    let shift = first_baseline(0., m.height, cap, scale) - line_baseline;
    (shift * scale).round() / scale
}

/// The width of `text` at `size`, logical px.
pub(crate) fn text_width(window: &Window, text: &SharedString, font: &Font, size: f32) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text.clone(), px(size), &[run], None)
            .width,
    )
}

/// A device-pixel rectangle as logical bounds.
pub(crate) fn logical(b: &Bounds<f32>, scale: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(px(b.origin.x / scale), px(b.origin.y / scale)),
        size(px(b.size.width / scale), px(b.size.height / scale)),
    )
}

/// The elastic field's state: the editor, the motion model, its clock and the texts around the value.
pub struct ElasticFieldState {
    /// The existing editor (text, selection, IME, keys).
    pub field: Entity<TextField>,
    /// The motion.
    pub model: FieldModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<FieldInput>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    /// The helper line.
    pub helper: Option<SharedString>,
    /// The error message: it takes the helper's place, sliding in.
    pub error: Option<SharedString>,
    /// The last error shown, kept so it can slide out after the error clears.
    last_error: SharedString,
    /// Whether the editor was last told it is disabled.
    editing: Editing,
}

impl ElasticFieldState {
    /// A field over `field`, on the live clock. Give the editor its placeholder (and accessible name) when you make it.
    pub fn new(field: Entity<TextField>, _cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        Self {
            field,
            model: FieldModel::new(FieldTarget::default(), clock.now()),
            clock,
            journal: None,
            disabled: false,
            helper: None,
            error: None,
            last_error: SharedString::default(),
            editing: Editing::Editable,
        }
    }

    /// Sets the helper line.
    pub fn set_helper(&mut self, helper: Option<SharedString>, cx: &mut Context<Self>) {
        self.helper = helper;
        cx.notify();
    }

    /// Sets the error message (`None` clears it).
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if let Some(text) = &error {
            self.last_error = text.clone();
        }
        self.error = error;
        cx.notify();
    }

    /// Moves the model to show `target` at the clock's now.
    pub fn show(&mut self, target: FieldTarget) {
        if self.model.target != target {
            let timed = Timed {
                t: self.clock.now(),
                input: FieldInput::Show(target),
            };
            if let Some(journal) = &mut self.journal {
                journal.push(timed);
            }
            self.model.apply(timed);
        }
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// A callback for a press on the trailing icon.
type TrailHook = Rc<dyn Fn(&mut Window, &mut App)>;

/// The elastic field element: a filled field around the editor, with its label, indicator and helper text.
#[derive(IntoElement)]
pub struct ElasticField {
    state: Entity<ElasticFieldState>,
    label: SharedString,
    width: Width,
    max_w: Option<f32>,
    config: Config,
    trail_turn: f32,
    on_trail: Option<TrailHook>,
    metrics: Option<FieldMetrics>,
    tuning: Option<FieldTuning>,
    on_parts: Option<PartsHook>,
    tier: crate::surface::SurfaceTier,
    /// Shows the invalid look with no message (`invalid`).
    invalid: bool,
    /// Over `metrics.reserve_helper` (`reserve_helper`).
    reserve_helper: Option<bool>,
    /// The form row this field sits in (`FormControl`).
    form_link: Option<crate::layout::FormLink>,
}

impl ElasticField {
    /// A field over `state`, filling its column, no label.
    pub fn new(state: &Entity<ElasticFieldState>) -> Self {
        Self {
            state: state.clone(),
            label: SharedString::default(),
            width: Width::Fill,
            max_w: None,
            config: Config::default(),
            trail_turn: 0.,
            on_trail: None,
            metrics: None,
            tuning: None,
            on_parts: None,
            tier: crate::surface::SurfaceTier::Ground,
            invalid: false,
            reserve_helper: None,
            form_link: None,
        }
    }

    /// The tier the field sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); its
    /// fill, track and text resolve against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// The floating label; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self.config.labelled = !self.label.is_empty();
        self
    }

    /// The field's width, logical px: fixed, over filling the column.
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

    /// The leading icon.
    pub fn lead(mut self, lead: Lead) -> Self {
        self.config.lead = lead;
        self
    }

    /// The trailing chevron, turned `turn` (0 down, 1 up), calling `on_press` when pressed.
    pub fn trail(mut self, turn: f32, on_press: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.config.trail = Trail::Chevron;
        self.trail_turn = turn;
        self.on_trail = Some(Rc::new(on_press));
        self
    }

    /// Keeps room under the field for helper or error text.
    pub fn helper_slot(mut self, slot: bool) -> Self {
        self.config.helper = slot;
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: FieldMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// Invalid with no message of its own: the error look (indicator and label in the danger colour, the helper
    /// line fades as for an error) while `true`, and reported invalid. For a field whose message shows elsewhere (a
    /// form row's error line).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Whether the helper row's room is kept while no helper or error shows, over `metrics.reserve_helper`: off
    /// where the message shows elsewhere (a form row), so no empty row sits under the field.
    pub fn reserve_helper(mut self, reserve: bool) -> Self {
        self.reserve_helper = Some(reserve);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: FieldTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// In a form row: the row's message shows under the row, so no helper room; its error gives the invalid look; the
/// row's label, message and state go on the editor's node.
impl crate::layout::FormControl for ElasticField {
    fn form_link(mut self, link: crate::layout::FormLink) -> Self {
        self = self.reserve_helper(false).invalid(link.invalid);
        self.form_link = Some(link);
        self
    }
}

impl RenderOnce for ElasticField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_field;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let (state, config, label) = (self.state.clone(), self.config, self.label.clone());
        let disabled = state.read(cx).disabled;
        let field = state.read(cx).field.clone();
        let (helper, error) = {
            let s = state.read(cx);
            (s.helper.clone(), s.error.clone())
        };
        let reserve_helper = self.reserve_helper.unwrap_or(metrics.reserve_helper);
        let config = Config {
            helper: config.helper || reserve_helper || helper.is_some() || error.is_some(),
            ..config
        };
        let colors = cx.theme().colors_on(self.tier);
        let paints = Paints::from_colors(&colors, disabled, &metrics.base).0;
        let text_size = px(metrics.font);
        let row = px(metrics.value_row);
        // The editor, borderless and unfilled, on the value row: the field draws the surface, the label, the
        // indicator and the helper text itself.
        let host = crate::StyleSheet::default().part(super::TextFieldPart::Field, |s| {
            s.border_0()
                .bg(transparent_black())
                .px(px(0.))
                .min_h(px(0.))
                .text_size(text_size)
                .line_height(row)
        });
        let editing = match disabled {
            true => Editing::Disabled,
            false => Editing::Editable,
        };
        let invalid = self.invalid || error.is_some();
        let described = (label.clone(), helper.clone(), error.clone(), self.form_link);
        field.update(cx, |f, cx| {
            f.set_host_parts(host);
            f.set_a11y_override(Some(Rc::new(move |node| {
                let (label, helper, error, form_link) = described.clone();
                let node = match label.is_empty() {
                    true => node,
                    false => node.aria_label(label),
                };
                let node = match error.or(helper) {
                    Some(text) => node.aria_description(text),
                    None => node,
                };
                let node = node.aria_invalid(invalid);
                match form_link {
                    Some(link) => link.apply(node),
                    None => node,
                }
            })));
            let _ = cx;
        });
        let changed = state.read(cx).editing != editing;
        if changed {
            state.update(cx, |s, _| s.editing = editing);
            field.update(cx, |f, cx| f.set_editing(editing, window, cx));
        }
        let focus = {
            use gpui::Focusable as _;
            field.focus_handle(cx)
        };
        let focused = focus.is_focused(window) && !disabled;
        let filled = !field.read(cx).text().is_empty();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.show(FieldTarget {
                focused,
                filled,
                error: invalid,
                value_id: 0,
            });
        });
        // The editor's box, on whole pixels; it fades in as the label leaves its place (empty field).
        let scale = window.scale_factor();
        let floated = state.read(cx).model.floated();
        let editor_alpha = match (config.labelled, filled) {
            (true, false) => floated * floated * (3. - 2. * floated),
            (true, true) | (false, _) => 1.,
        };
        let vleft = (metrics.value_left(config.lead) * scale).round() / scale;
        let vright = (metrics.value_right(config.trail) * scale).round() / scale;
        let font = elastic_font(window, cx);
        let vtop = (metrics.value_top(config.labelled) * scale).round() / scale
            + value_shift(window, &font, &metrics, config.labelled);
        let total = metrics.height
            + match config.helper {
                true => metrics.helper_gap + metrics.helper_row,
                false => 0.,
            };
        let paint_state = state.clone();
        let press_state = state.clone();
        let on_trail = self.on_trail;
        let on_parts = self.on_parts;
        let trail_turn = self.trail_turn;
        // Invalid with no message: the last error must not fade back in under the field.
        let messageless = self.invalid;
        let press_field = field.clone();
        let lead = config.lead;
        let trail = config.trail;
        let root = div().id(("elastic-field", state.entity_id())).relative();
        // Hugging (by choice): the least width; a field has no content width of its own.
        let min = metrics.min_width();
        self.width
            .apply(root, min, min, self.max_w)
            .h(px(total))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if press_state.read(cx).disabled {
                    return;
                }
                press_field.update(cx, |f, cx| f.focus(window, cx));
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let width = f32::from(bounds.size.width);
                        let (model, helper, error, last_error) = {
                            let st = paint_state.read(cx);
                            (
                                st.model.clone(),
                                st.helper.clone().unwrap_or_default(),
                                st.error.clone().unwrap_or_default(),
                                st.last_error.clone(),
                            )
                        };
                        let error_text = match (error.is_empty(), messageless) {
                            (true, false) => last_error,
                            (true, true) | (false, _) => error,
                        };
                        let label_w = text_width(window, &label, &font, metrics.font);
                        let helper_w = text_width(window, &helper, &font, metrics.small)
                            .max(text_width(window, &error_text, &font, metrics.small));
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            config,
                            label: &label,
                            label_width: label_w,
                            helper_width: helper_w,
                            metrics,
                        };
                        let parts = field_parts(&model, &frame);
                        let part = |name: &str| parts.iter().find(|p| p.name == name);
                        if let Some(p) = part("field") {
                            window.paint_quad(
                                gpui::fill(logical(&p.bounds, s), paints.fill)
                                    .corner_radii(gpui::Corners::all(px(metrics.radius))),
                            );
                        }
                        let err = model.error_weight();
                        if let Some(p) = part("indicator").filter(|p| p.opacity > 0.) {
                            window.paint_quad(gpui::fill(
                                logical(&p.bounds, s),
                                mix(paints.indicator, paints.error, err),
                            ));
                        }
                        let icon_stroke = px(metrics.base.u);
                        if let Some(p) = part("icon").filter(|p| p.opacity > 0.) {
                            let colour = mix(paints.quiet, paints.text, model.icon_morph());
                            for line in crate::icons::text::magnifier_to_clear(model.icon_morph()) {
                                stroke_polyline(
                                    window,
                                    logical(&p.bounds, s),
                                    &line,
                                    false,
                                    icon_stroke,
                                    colour,
                                );
                            }
                        }
                        if let Some(p) = part("chevron").filter(|p| p.opacity > 0.) {
                            paint_chevron(
                                window,
                                logical(&p.bounds, s),
                                trail_turn,
                                paints.quiet,
                                metrics.base.u,
                            );
                        }
                        if let Some(p) = part("label").filter(|p| p.opacity > 0.) {
                            let b = logical(&p.bounds, s);
                            let size =
                                metrics.font + (metrics.small - metrics.font) * model.floated();
                            let colour = mix(
                                mix(paints.quiet, paints.active, model.bar_extent()),
                                paints.error,
                                err,
                            );
                            paint_text(
                                window,
                                cx,
                                &label,
                                &font,
                                size,
                                colour,
                                b.origin,
                                b.size.height,
                            );
                        }
                        if let Some(p) = part("helper").filter(|p| p.opacity > 0.) {
                            let b = logical(&p.bounds, s);
                            // The hint and the error trade places along one line, one grid unit apart.
                            let slide = metrics.base.u;
                            let at = |dy: f32| point(b.origin.x, b.origin.y + px(dy));
                            paint_text(
                                window,
                                cx,
                                &helper,
                                &font,
                                metrics.small,
                                fade(paints.quiet, 1. - err),
                                at(-slide * err),
                                b.size.height,
                            );
                            paint_text(
                                window,
                                cx,
                                &error_text,
                                &font,
                                metrics.small,
                                fade(paints.error, err),
                                at(slide * (1. - err)),
                                b.size.height,
                            );
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        // Presses on the leading or trailing icon column.
                        let (hit, target) = (hitbox, metrics.base.target);
                        let (field, lead_state) =
                            (press_field_of(&paint_state, cx), paint_state.clone());
                        let trail_press = on_trail.clone();
                        window.on_mouse_event(
                            move |event: &gpui::MouseDownEvent, phase, window, cx| {
                                if !phase.bubble()
                                    || event.button != MouseButton::Left
                                    || !hit.is_hovered(window)
                                {
                                    return;
                                }
                                let along = f32::from(event.position.x - bounds.origin.x);
                                if lead == Lead::Search && along < target {
                                    let filled = !field.read(cx).text().is_empty();
                                    field.update(cx, |f, cx| {
                                        // The person cleared it: a change, as typing it away would be.
                                        if filled {
                                            f.set_text("", window, cx);
                                            cx.emit(super::TextFieldEvent::Change);
                                        }
                                        f.focus(window, cx);
                                    });
                                    lead_state.update(cx, |_, cx| cx.notify());
                                } else if trail == Trail::Chevron
                                    && along > width - target
                                    && let Some(press) = &trail_press
                                {
                                    press(window, cx);
                                }
                            },
                        );
                    },
                )
                .size_full()
                .absolute()
                .top(px(0.))
                .left(px(0.)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(vleft))
                    .top(px(vtop))
                    .right(px(vright))
                    .h(row)
                    .overflow_hidden()
                    .opacity(editor_alpha)
                    .child(field),
            )
    }
}

fn press_field_of(state: &Entity<ElasticFieldState>, cx: &App) -> Entity<TextField> {
    state.read(cx).field.clone()
}

/// The chevron turning from down to up on parallax-icons' own morph pair, in the 20 px slot centred on `bounds`.
pub(crate) fn paint_chevron(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    t: f32,
    color: Hsla,
    u: f32,
) {
    let pair = parallax_icons::MORPHS
        .iter()
        .find(|p| p.a == "chevron-down" && p.b == "chevron-up");
    if let Some(Ok(paths)) = pair.map(|p| p.at(t)) {
        let size = f32::from(bounds.size.width);
        let style = parallax_icons::IconStyle {
            size: px(size),
            stroke: u * 24. / size,
            ..Default::default()
        };
        parallax_icons::paint_paths(&paths, bounds, &style, color, window);
    }
}

/// parallax-icons' check, in the slot centred on `bounds`.
pub(crate) fn paint_check(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla, u: f32) {
    let paths: Vec<Vec<parallax_icons::Seg>> = parallax_icons::ICONS
        .iter()
        .find(|i| i.name == "check")
        .map(|i| {
            i.paths
                .iter()
                .filter_map(|d| parallax_icons::parse_path(d).ok())
                .collect()
        })
        .unwrap_or_default();
    let size = f32::from(bounds.size.width);
    let style = parallax_icons::IconStyle {
        size: px(size),
        stroke: u * 24. / size,
        ..Default::default()
    };
    parallax_icons::paint_paths(&paths, bounds, &style, color, window);
}
