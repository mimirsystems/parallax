// Ported from the owner's design: overlays.css `.ur-o-surface` menu items (40 px rows, 12 px side padding, a 9 px item
// radius, a highlight under hover or focus) and overlays.tsx `Cards` (one ring glides between the cards, a shared
// element). Changed ("calmer", owner, 2026-12-04): the closed field becomes its own list (one surface grows
// downwards, the label and value stay put), rows arrive 30 ms apart and rise two pixels, the highlight and the check
// are single shared elements that travel between rows, filtered rows shrink away and the rest slide up; every number
// is a derived, cited field ([`list_geometry`]). Behaviour (keys, type-ahead, the open/close table) is the existing
// [`SelectState`]'s through its `ListOwner::apply`.

//! The elastic select list and select: a list model ([`ListModel`]) whose rows, highlight, check and scroll are
//! springs, the pure parts function ([`list_parts`]), and the select that morphs its closed field into that list.

use gpui::{
    App, AppContext as _, Bounds, ContentMask, Context, Entity, EventEmitter, FocusHandle, Font,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, Pixels, Point, RenderOnce, ScrollDelta, ScrollEvent,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, canvas,
    deferred, div, point, px, size,
};
use std::rc::Rc;

use parallax_motion::touch_physics::{SpringState, spring_step};

use super::SelectState;
use crate::ActiveTheme as _;
use crate::adaptive::OverlayPresentation;
use crate::fluid::{Width, fitted_line};
use crate::select_list::{ListInput, ListOwner as _, SheetBody, SheetLook, Target, typed_text};
use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, dev, elastic_font, even, rect, rule,
    spring_for,
};
use crate::switch::elastic::{contrast, mix};
use crate::text_field::elastic::{
    Config, FieldBase, FieldInput, FieldMetrics, FieldModel, FieldTarget, FieldTuning, InOut, Lead,
    Paints, Trail, fade, field_parts, follow, logical, paint_text, pick, text_width,
};
use crate::theme_tokens::ColorTokens;

const UNIT: f32 = 100.;

/// The list's base numbers; every default in [`ListMetrics`] and [`ListTuning`] derives from these and the field's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListBase {
    /// The field's base (grid unit, target, font, …).
    pub field: FieldBase,
    /// Most rows shown before the list scrolls (Hick's law: 7 ± 2; 6).
    pub max_rows: f32,
    /// Opening time, s (Material medium 300 ms).
    pub open_time: f32,
    /// A row's grow or shrink, the highlight's and check's slide and the scroll, s (Material short 200 ms).
    pub row_time: f32,
    /// Stagger between rows as the list opens, s (the owner's 30 ms).
    pub row_delay: f32,
}

impl ListBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        field: FieldBase::DEFAULT,
        max_rows: 6.,
        open_time: 0.3,
        row_time: 0.2,
        row_delay: 0.03,
    };
}

impl Default for ListBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// List sizes, logical px; each default is a row of [`list_geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListMetrics {
    /// The base numbers these were derived from.
    pub base: ListBase,
    /// The field's sizes (the list's left edge, radius and padding are the field's).
    pub field: FieldMetrics,
    /// Row height: T − 2u = 40 (the owner's 40).
    pub row_h: f32,
    /// Space between the panel's edge and the highlight, and above and below the rows: 2u = 4.
    pub inset: f32,
    /// The highlight's radius: panel radius − inset (concentric) = 8.
    pub row_r: f32,
    /// Rows shown at most.
    pub max_rows: f32,
    /// Check mark box: the field's icon box = 20.
    pub check: f32,
    /// Gap between a combobox's field and its list: 2u = 4.
    pub gap: f32,
}

impl ListMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ListBase) -> Self {
        let field = FieldMetrics::derive(b.field);
        Self {
            base: b,
            field,
            row_h: b.field.target - 2. * b.field.u,
            inset: 2. * b.field.u,
            row_r: field.radius - 2. * b.field.u,
            max_rows: b.max_rows,
            check: field.icon,
            gap: 2. * b.field.u,
        }
    }

    /// The owner's design, derived from [`ListBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ListBase::DEFAULT);
}

impl Default for ListMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The list's feel, derived from the base ([`ListTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListTuning {
    /// The list opening and closing.
    pub open: InOut,
    /// A row growing or shrinking, the highlight and check sliding, the scroll.
    pub row: InOut,
    /// Rows' stagger as a fraction of the opening.
    pub delay: f32,
}

impl ListTuning {
    /// The feel from `b`: ζ = 1 (no bounce), exits `exit`× the time (Encouraged #1).
    pub fn derive(b: &ListBase) -> Self {
        let pair = |t: f32| (spring_for(1., t), spring_for(1., t * b.field.exit));
        Self {
            open: pair(b.open_time),
            row: pair(b.row_time),
            delay: b.row_delay / b.open_time,
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&ListBase::DEFAULT)
    }
}

impl Default for ListTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The select family's defaults in the theme (`theme.parts.elastic_select`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSelectTokens {
    /// Sizes.
    pub metrics: ListMetrics,
    /// The feel.
    pub tuning: ListTuning,
}

/// Which of up to 64 items' rows are shown, one bit each (a combobox's filter); `Copy`, so an input stays `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Shown {
    /// How many items there are.
    pub count: usize,
    bits: u64,
}

impl Shown {
    /// Items `0..count`, each shown when `f` says so.
    pub fn from_fn(count: usize, f: impl Fn(usize) -> bool) -> Self {
        let count = count.min(64);
        Self {
            count,
            bits: (0..count).filter(|i| f(*i)).fold(0, |b, i| b | 1 << i),
        }
    }

    /// Whether item `i`'s row is shown.
    pub fn get(&self, i: usize) -> bool {
        i < self.count && self.bits >> i & 1 == 1
    }

    /// The shown flags in order.
    pub fn flags(&self) -> impl Iterator<Item = bool> + '_ {
        (0..self.count).map(|i| self.get(i))
    }

    /// The row's place among the shown rows (the open table's index), when item `i` is shown.
    pub fn row_of(&self, i: usize) -> Option<usize> {
        self.get(i).then(|| (0..i).filter(|j| self.get(*j)).count())
    }
}

/// What the list is asked to show. Item indices are into all items; `shown` says which stay (a combobox's filter).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ListTarget {
    /// The list is open.
    pub open: bool,
    /// The active (highlighted) item.
    pub active: Option<usize>,
    /// The chosen item (it carries the check).
    pub selected: Option<usize>,
    /// One flag per item: whether its row is shown.
    pub shown: Shown,
}

/// One input to the list model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListIn {
    /// The list now shows `target`.
    Show(ListTarget),
    /// The wheel moved the list by this many px.
    Wheel(f32),
}

/// The list's motion: springs advanced in fixed steps up to a clock time.
#[derive(Clone, Debug, PartialEq)]
pub struct ListModel {
    /// Sizes it lays out with.
    pub metrics: ListMetrics,
    /// The feel.
    pub tuning: ListTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// What it moves toward.
    pub target: ListTarget,
    /// Open progress, 0 closed to `UNIT` open.
    pub open: SpringState,
    /// Each row's height factor, 0 hidden to `UNIT` whole.
    pub rows: Vec<SpringState>,
    /// The highlight's top among the rows, px, and its presence.
    pub hl: SpringState,
    /// 0..`UNIT`.
    pub hl_on: SpringState,
    /// The check's top among the rows, px, and its presence.
    pub check: SpringState,
    /// 0..`UNIT`.
    pub check_on: SpringState,
    /// The scroll, px.
    pub scroll: SpringState,
    /// Where the scroll is going, px.
    pub goal: f32,
}

/// Row tops (px among the rows, unscrolled) and the total height for height factors `rows`.
pub fn tops(rows: &[SpringState], row_h: f32) -> (Vec<f32>, f32) {
    let mut y = 0.;
    let ys = rows
        .iter()
        .map(|r| {
            let top = y;
            y += r.x / UNIT * row_h;
            top
        })
        .collect();
    (ys, y)
}

impl ListModel {
    /// At rest showing `target`, at time `t`.
    pub fn new(metrics: ListMetrics, target: ListTarget, t: f64) -> Self {
        let at = |on: bool| SpringState {
            x: if on { UNIT } else { 0. },
            v: 0.,
        };
        let rows: Vec<SpringState> = target.shown.flags().map(at).collect();
        let (ys, _) = tops(&rows, metrics.row_h);
        let y = |i: Option<usize>| SpringState {
            x: i.and_then(|i| ys.get(i).copied()).unwrap_or(0.),
            v: 0.,
        };
        Self {
            metrics,
            tuning: ListTuning::calm(),
            time: t,
            open: at(target.open),
            hl: y(target.active),
            hl_on: at(target.active.is_some()),
            check: y(target.selected),
            check_on: at(target.selected.is_some()),
            scroll: SpringState { x: 0., v: 0. },
            goal: 0.,
            rows,
            target,
        }
    }

    /// Open progress 0..1.
    pub fn opened(&self) -> f32 {
        self.open.x / UNIT
    }

    /// The rows' height factors' total and the visible height, px.
    pub fn extent(&self) -> (f32, f32) {
        let (_, total) = tops(&self.rows, self.metrics.row_h);
        (total, total.min(self.metrics.max_rows * self.metrics.row_h))
    }

    fn goals(&self) -> Vec<(SpringState, f32)> {
        let on = |b: bool| if b { UNIT } else { 0. };
        let (ys, _) = tops(&self.rows, self.metrics.row_h);
        let at =
            |i: Option<usize>, s: &SpringState| i.and_then(|i| ys.get(i).copied()).unwrap_or(s.x);
        let mut goals = vec![
            (self.open, on(self.target.open)),
            (self.hl, at(self.target.active, &self.hl)),
            (self.hl_on, on(self.target.active.is_some())),
            (self.check, at(self.target.selected, &self.check)),
            (self.check_on, on(self.target.selected.is_some())),
            (self.scroll, self.goal),
        ];
        goals.extend(
            self.rows
                .iter()
                .zip(self.target.shown.flags())
                .map(|(r, s)| (*r, on(s))),
        );
        goals
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        self.goals().iter().any(|(s, to)| s.v != 0. || s.x != *to)
    }

    /// Steps the springs up to `t`.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    /// Advances to `timed.t`, then applies its input; every spring retargets from where it is.
    pub fn apply(&mut self, timed: Timed<ListIn>) {
        self.advance_to(timed.t);
        match timed.input {
            ListIn::Show(target) => {
                let was = self.rows.len();
                // New rows start at their target: a row never grows from nothing unless it comes back.
                self.rows
                    .resize(target.shown.count, SpringState { x: UNIT, v: 0. });
                for (r, shown) in self.rows.iter_mut().zip(target.shown.flags()).skip(was) {
                    r.x = if shown { UNIT } else { 0. };
                }
                self.target = target;
            }
            ListIn::Wheel(dy) => self.goal += dy,
        }
    }

    fn step(&mut self, dt: f32) {
        let (row_h, view_max) = (
            self.metrics.row_h,
            self.metrics.max_rows * self.metrics.row_h,
        );
        let t = self.tuning;
        let on = |b: bool| if b { UNIT } else { 0. };
        for (r, shown) in self.rows.iter_mut().zip(self.target.shown.flags()) {
            follow(r, on(shown), t.row, dt);
        }
        follow(&mut self.open, on(self.target.open), t.open, dt);
        let (ys, total) = tops(&self.rows, row_h);
        let view = total.min(view_max);
        // Keep the active row in view, then follow.
        if let Some(y) = self.target.active.and_then(|i| ys.get(i).copied()) {
            if y < self.goal {
                self.goal = y;
            } else if y + row_h > self.goal + view {
                self.goal = y + row_h - view;
            }
        }
        self.goal = self.goal.clamp(0., (total - view).max(0.));
        follow(&mut self.scroll, self.goal, t.row, dt);
        // A shared element appears in place (fading in), then travels between rows.
        for (s, on_s, at) in [
            (&mut self.hl, &mut self.hl_on, self.target.active),
            (&mut self.check, &mut self.check_on, self.target.selected),
        ] {
            let y = at.and_then(|i| ys.get(i).copied());
            if let Some(y) = y {
                if on_s.x == 0. {
                    *s = SpringState { x: y, v: 0. };
                }
                follow(s, y, t.row, dt);
            }
            follow(on_s, on(y.is_some()), t.row, dt);
        }
    }
}

/// What [`list_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct ListFrame {
    /// The panel's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The panel's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The closed field's height inside the panel (a select's 44; 0 for a list or a combobox's own panel).
    pub head: f32,
}

/// Device-px geometry of the rows: each row's top and its reveal 0..1 as the list opens.
pub fn row_layout(model: &ListModel, f: &ListFrame) -> Vec<(f32, f32)> {
    let (s, m) = (f.scale, model.metrics);
    let oy = dev(f32::from(f.origin.y) * s);
    let top = oy + even(f.head * s) + dev(m.inset * s);
    let (ys, _) = tops(&model.rows, m.row_h);
    let o = model.opened();
    ys.iter()
        .enumerate()
        .map(|(i, y)| {
            let n = (i as f32).min(m.max_rows - 1.);
            let reveal = ((o - n * model.tuning.delay)
                / (1. - (m.max_rows - 1.) * model.tuning.delay))
                .clamp(0., 1.);
            (top + dev((y - model.scroll.x) * s), reveal)
        })
        .collect()
}

/// The list's parts for `model`, device px: the panel (head and rows), the highlight, the check and the first row's
/// text slot. Every edge is a whole pixel.
pub fn list_parts(model: &ListModel, f: &ListFrame) -> Vec<Part> {
    let (s, m) = (f.scale, model.metrics);
    let (ox, oy) = (
        dev(f32::from(f.origin.x) * s),
        dev(f32::from(f.origin.y) * s),
    );
    let w = even(f.width * s);
    let head = even(f.head * s);
    let (_, view) = model.extent();
    let block = even(model.opened() * (2. * m.inset + view) * s);
    let inset = dev(m.inset * s);
    let row = even(m.row_h * s);
    let list_top = oy + head + inset;
    let rows = row_layout(model, f);
    let open = model.opened() > 0.;
    let trow = even(m.field.value_row * s);
    let check = even(m.check * s);
    let text0 = rows.first().map_or(list_top, |r| r.0) + (row - trow) / 2.;
    vec![
        Part {
            name: "panel",
            bounds: rect(ox, oy, w, head + block),
            opacity: if head + block > 0. { 1. } else { 0. },
        },
        Part {
            name: "highlight",
            bounds: rect(
                ox + inset,
                list_top + dev((model.hl.x - model.scroll.x) * s),
                w - 2. * inset,
                row,
            ),
            opacity: if open && model.hl_on.x > 0. { 1. } else { 0. },
        },
        Part {
            name: "selected",
            bounds: rect(
                ox + inset,
                list_top + dev((model.check.x - model.scroll.x) * s),
                w - 2. * inset,
                row,
            ),
            opacity: if open && model.check_on.x > 0. {
                1.
            } else {
                0.
            },
        },
        Part {
            name: "check",
            bounds: rect(
                ox + w - dev(m.field.pad_x * s) - check,
                list_top + dev((model.check.x - model.scroll.x) * s) + (row - check) / 2.,
                check,
                check,
            ),
            opacity: if open && model.check_on.x > 0. {
                1.
            } else {
                0.
            },
        },
        Part {
            name: "text0",
            bounds: rect(ox + dev(m.field.pad_x * s), text0, w / 2., trow),
            opacity: if open && !rows.is_empty() { 1. } else { 0. },
        },
    ]
}

/// The list's geometry table: every size, gap, radius and timing, derived. Add a row per new dimension.
pub fn list_geometry(m: &ListMetrics, t: &ListTuning) -> Vec<Rule> {
    let b = &m.base;
    vec![
        rule(
            "row",
            "row height",
            m.row_h,
            "T − 2u = 40",
            "The owner's 40 px menu row; above WCAG 2.5.8's 24 px, under HIG's 44 because a row is also a target on its full width (a wide target is easier by Fitts's law).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "row",
            "rows shown",
            b.max_rows,
            "6",
            "Hick's law: 7 ± 2 choices read at a glance; more scroll.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "panel",
            "inset",
            m.inset,
            "2u = 4",
            "Equal above the first row, below the last and beside the highlight; the highlight stays inside the panel's silhouette.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "panel",
            "panel radius",
            m.field.radius,
            "= field radius = 6u",
            "The closed field and the list are one surface: one radius.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "highlight",
            "hover box radius",
            m.row_r,
            "panel radius − inset = 8",
            "Concentric radii: the highlight's curve runs parallel to the panel's (the owner's item radius 9, on the grid).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "selected",
            "chosen box radius",
            m.row_r,
            "panel radius − inset = 8",
            "Same concentric curve as the hover box: both boxes sit inset from the panel, so their corners run parallel to its.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "selected",
            "chosen box left inset",
            m.inset,
            "inset",
            "Equal to the hover box's and the panel's other insets.",
            When::Always,
            Measure::Distance(("panel", Side::Left), ("selected", Side::Left)),
        ),
        rule(
            "selected",
            "chosen box right inset",
            m.inset,
            "inset",
            "Mirrors the left.",
            When::Always,
            Measure::Distance(("selected", Side::Right), ("panel", Side::Right)),
        ),
        rule(
            "selected",
            "size constant across phases (chosen box height)",
            m.row_h,
            "row",
            "One row, one shared element that travels (Encouraged #20).",
            When::Always,
            Measure::Height("selected"),
        ),
        rule(
            "highlight",
            "highlight left inset",
            m.inset,
            "inset",
            "Equal on both sides; no border (Avoid #8): a solid role carries the state (Avoid #7).",
            When::Always,
            Measure::Distance(("panel", Side::Left), ("highlight", Side::Left)),
        ),
        rule(
            "highlight",
            "highlight right inset",
            m.inset,
            "inset",
            "Mirrors the left.",
            When::Always,
            Measure::Distance(("highlight", Side::Right), ("panel", Side::Right)),
        ),
        rule(
            "highlight",
            "size constant across phases (highlight height)",
            m.row_h,
            "row",
            "The highlight is exactly one row; it travels between rows as one shared element (Encouraged #20).",
            When::Always,
            Measure::Height("highlight"),
        ),
        rule(
            "text",
            "text left edge",
            m.field.pad_x,
            "pad = 6u",
            "Option text starts at the field's left edge: label, value and options share one.",
            When::Always,
            Measure::Distance(("panel", Side::Left), ("text0", Side::Left)),
        ),
        rule(
            "text",
            "text row",
            m.field.value_row,
            "even(font·√2) = 20",
            "Centred in its 40 px row, 10 px above and below, both whole pixels.",
            When::Always,
            Measure::Height("text0"),
        ),
        rule(
            "check",
            "check size",
            m.check,
            "= icon = 20",
            "One icon size across the family.",
            When::Always,
            Measure::Width("check"),
        ),
        rule(
            "check",
            "check right inset",
            m.field.pad_x,
            "pad = 6u",
            "Mirrors the text's left edge.",
            When::Always,
            Measure::Distance(("check", Side::Right), ("panel", Side::Right)),
        ),
        rule(
            "motion",
            "open spring",
            t.open.0.0,
            "ζ = 1, t = 0.3 s",
            "Material medium 300 ms, critically damped (Encouraged #13); closing runs 20% faster (#1).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "row spring",
            t.row.0.0,
            "ζ = 1, t = 0.2 s",
            "Rows leaving and returning, the highlight, the check and the scroll: Material short 200 ms.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "row stagger",
            b.row_delay,
            "30 ms per row",
            "The owner's staggers are 30–120 ms: the body (surface) moves first, the rows (details) settle a beat later. Each rises 2 px as it arrives.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph, never teleport",
            0.,
            "surface, rows, highlight, check, scroll are springs",
            "The closed field grows into the list; filtered rows shrink and the rest slide up; the highlight appears in place and then travels.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// The two row boxes' colours: the hover box is a SOLID mix of primary into the panel fill (never opacity, Avoid #7)
/// and the chosen box is primary itself; each carries the text colour that reads on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListPaints {
    /// The faded primary box under the pointer or keyboard highlight.
    pub hover: Hsla,
    /// Text on the hover box (the field's own text colour, checked).
    pub hover_text: Hsla,
    /// The primary box on the chosen row.
    pub selected: Hsla,
    /// Text and check on the chosen box.
    pub selected_text: Hsla,
}

/// How far primary is mixed into the fill for the hover box, strongest first; the first that keeps text at the
/// contrast minimum wins (add a step to extend).
const HOVER_MIX: [f32; 5] = [0.16, 0.12, 0.08, 0.04, 0.];

impl ListPaints {
    /// From any palette and the field's paints (the contrast rows print the results).
    pub fn from_colors(c: &ColorTokens, p: &Paints) -> Self {
        let min = 4.5;
        let hover = HOVER_MIX
            .iter()
            .map(|t| mix(p.fill, c.primary, *t))
            .find(|b| contrast(p.text, *b) >= min)
            .unwrap_or(p.fill);
        Self {
            hover,
            hover_text: p.text,
            selected: c.primary,
            selected_text: pick(
                &[c.primary_foreground, c.foreground, c.surface],
                c.primary,
                min,
                c.primary_foreground,
            ),
        }
    }
}

/// Contrast rows for the row boxes on the light and dark neutral palettes and the live theme (WCAG 1.4.3, 4.5:1).
pub fn list_contrast_rows(live: &ColorTokens, base: &FieldBase) -> Vec<Rule> {
    // One name pair per palette, in the order of the palettes below; add a pair to add a palette.
    const NAMES: [[&str; 2]; 3] = [
        [
            "hover text on hover box (light)",
            "chosen text on primary box (light)",
        ],
        [
            "hover text on hover box (dark)",
            "chosen text on primary box (dark)",
        ],
        [
            "hover text on hover box (theme)",
            "chosen text on primary box (theme)",
        ],
    ];
    let mut rows = Vec::new();
    for (names, c) in
        NAMES
            .iter()
            .zip([ColorTokens::NEUTRAL_LIGHT, ColorTokens::NEUTRAL_DARK, *live])
    {
        let l = ListPaints::from_colors(&c, &Paints::from_colors(&c, false, base).0);
        for (name, a, b) in [
            (names[0], l.hover_text, l.hover),
            (names[1], l.selected_text, l.selected),
        ] {
            rows.push(rule(
                "colour",
                name,
                contrast(a, b),
                "≥ 4.5",
                "WCAG 1.4.3: the hover box is a solid mix of primary into the surface, mixed only as far as text keeps 4.5:1; the chosen box is primary with its foreground role.",
                When::Spec,
                Measure::None,
            ));
        }
    }
    rows
}

/// What a list needs to draw its rows: each item's label and whether it is disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The text.
    pub label: SharedString,
    /// Drawn muted and not choosable.
    pub disabled: bool,
}

/// Paints the list's highlight, check and rows into `parts`' panel, clipped to the rows' area.
pub(crate) fn paint_list(
    window: &mut Window,
    cx: &mut App,
    model: &ListModel,
    frame: &ListFrame,
    rows: &[Row],
    paints: &Paints,
    font: &Font,
) {
    let s = frame.scale;
    let m = model.metrics;
    let parts = list_parts(model, frame);
    let part = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
    let Some(panel) = parts.iter().find(|p| p.name == "panel").map(|p| p.bounds) else {
        return;
    };
    let head = even(frame.head * s);
    let area = rect(
        panel.origin.x,
        panel.origin.y + head,
        panel.size.width,
        panel.size.height - head,
    );
    if area.size.height <= 0. {
        return;
    }
    let colors = cx.theme().colors;
    let boxes = ListPaints::from_colors(&colors, paints);
    let tracks = row_layout(model, frame);
    let row_h = even(m.row_h * s);
    let pad = dev(m.field.pad_x * s);
    let trow = even(m.field.value_row * s);
    window.with_content_mask(
        Some(ContentMask {
            bounds: logical(&area, s),
        }),
        |window| {
            // Hover first, the chosen box over it; both are shared travelling boxes (Encouraged #20).
            for (name, colour) in [("highlight", boxes.hover), ("selected", boxes.selected)] {
                if let Some(p) = part(name) {
                    window.paint_quad(
                        gpui::fill(logical(&p.bounds, s), colour)
                            .corner_radii(gpui::Corners::all(px(m.row_r))),
                    );
                }
            }
            let selected_top = part("selected").map(|p| p.bounds.origin.y);
            for (i, (row, (top, reveal))) in rows.iter().zip(&tracks).enumerate() {
                let alpha = reveal * model.rows.get(i).map_or(1., |r| r.x / UNIT);
                if alpha <= 0. {
                    continue;
                }
                let rise = (1. - reveal) * m.base.field.u * s;
                let at = point(
                    px((panel.origin.x + pad) / s),
                    px((top + (row_h - trow) / 2. + rise) / s),
                );
                // The text turns on-primary as the chosen box slides under its row (a fraction of the row covered).
                let covered =
                    selected_top.map_or(0., |y| (1. - (y - top).abs() / row_h).clamp(0., 1.));
                let colour = match row.disabled {
                    true => paints.quiet,
                    false => mix(paints.text, boxes.selected_text, covered),
                };
                paint_text(
                    window,
                    cx,
                    &row.label,
                    font,
                    m.field.font,
                    fade(colour, alpha),
                    at,
                    px(trow / s),
                );
            }
            if let Some(p) = part("check") {
                crate::text_field::elastic::paint_check(
                    window,
                    logical(&p.bounds, s),
                    fade(boxes.selected_text, model.check_on.x / UNIT),
                    m.base.field.u,
                );
            }
        },
    );
}

/// The select's model: the field's (label, indicator, chevron) and the list's, one clock.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectModel {
    /// The closed field.
    pub field: FieldModel,
    /// The list.
    pub list: ListModel,
}

/// One input to the select.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectInput {
    /// The field's.
    Field(FieldInput),
    /// The list's.
    List(ListIn),
}

impl SelectModel {
    /// At rest showing the targets, at time `t`.
    pub fn new(field: FieldTarget, list: ListTarget, t: f64) -> Self {
        Self {
            field: FieldModel::new(field, t),
            list: ListModel::new(ListMetrics::DESIGN, list, t),
        }
    }

    /// The clock time.
    pub fn time(&self) -> f64 {
        self.list.time
    }

    /// Sets the time (going live again).
    pub fn set_time(&mut self, t: f64) {
        self.list.time = t;
        self.field.time = t;
    }

    /// Steps both to `t`.
    pub fn advance_to(&mut self, t: f64) {
        self.field.advance_to(t);
        self.list.advance_to(t);
    }

    /// Applies one input.
    pub fn apply(&mut self, timed: Timed<SelectInput>) {
        match timed.input {
            SelectInput::Field(input) => {
                self.list.advance_to(timed.t);
                self.field.apply(Timed { t: timed.t, input });
            }
            SelectInput::List(input) => {
                self.field.advance_to(timed.t);
                self.list.apply(Timed { t: timed.t, input });
            }
        }
    }

    /// Whether anything moves.
    pub fn moving(&self) -> bool {
        self.field.moving() || self.list.moving()
    }

    /// Whether `rule` holds now (the field's rows by the field, the list's by open or closed).
    pub fn applies(&self, rule: &Rule) -> bool {
        let rest = !self.moving();
        match rule.when {
            When::Always => true,
            When::Rest => rest,
            When::RestAtMin => rest && self.field.float.x == 0.,
            When::RestAtMax => rest && self.field.float.x == UNIT,
            When::Shown | When::Spec => false,
        }
    }
}

/// The select's parts: the field's, with the panel, highlight, check and text slot from the list, and the indicator on
/// the panel's bottom edge.
pub fn select_parts(model: &SelectModel, frame: &crate::text_field::elastic::Frame) -> Vec<Part> {
    let lf = ListFrame {
        origin: frame.origin,
        width: frame.width,
        scale: frame.scale,
        head: frame.metrics.height,
    };
    let mut parts = field_parts(&model.field, frame);
    let panel = list_parts(&model.list, &lf);
    let bottom = panel
        .iter()
        .find(|p| p.name == "panel")
        .map(|p| p.bounds.origin.y + p.bounds.size.height);
    // The indicator rides the panel's bottom edge as the panel grows (one shared element).
    if let (Some(bottom), Some(ind)) = (bottom, parts.iter_mut().find(|p| p.name == "indicator")) {
        let h = ind.bounds.size.height;
        ind.bounds.origin.y = bottom - h;
    }
    parts.extend(panel);
    parts
}

/// The select's geometry table: the field's rows (with a chevron) and the list's.
pub fn select_geometry(m: &ListMetrics, t: &ListTuning, ft: &FieldTuning) -> Vec<Rule> {
    let mut rows = crate::text_field::elastic::geometry(&m.field, ft, SELECT_CONFIG);
    rows.extend(list_geometry(m, t));
    rows.push(rule(
        "panel",
        "panel flush with field",
        0.,
        "panel_left − field_left = 0",
        "The list is the field grown: same left edge, same width.",
        When::Always,
        Measure::Distance(("field", Side::Left), ("panel", Side::Left)),
    ));
    rows.push(rule(
        "panel",
        "panel top",
        0.,
        "panel_top − field_top = 0",
        "The panel starts where the field starts and grows downwards only.",
        When::Always,
        Measure::Distance(("field", Side::Top), ("panel", Side::Top)),
    ));
    rows
}

/// The select's composition: a floating label and a chevron.
pub const SELECT_CONFIG: Config = Config {
    lead: Lead::None,
    trail: Trail::Chevron,
    labelled: true,
    helper: true,
};

/// The select's key table: (open?, key) → input. Add a row to bind another key.
pub(crate) fn key_input(open: bool, key: &str) -> Option<ListInput> {
    use ListInput::{Cancel, Commit, Highlight, Open};
    match (open, key) {
        (false, "down" | "enter" | "space") => Some(Open(Target::Selected)),
        (false, "up" | "home") => Some(Open(Target::First)),
        (false, "end") => Some(Open(Target::Last)),
        (true, "down") => Some(Highlight(Target::Next)),
        (true, "up") => Some(Highlight(Target::Previous)),
        (true, "home") => Some(Highlight(Target::First)),
        (true, "end") => Some(Highlight(Target::Last)),
        (true, "pagedown") => Some(Highlight(Target::PageDown)),
        (true, "pageup") => Some(Highlight(Target::PageUp)),
        (true, "enter" | "space" | "tab") => Some(Commit),
        (true, "escape") => Some(Cancel),
        _ => None,
    }
}

/// The elastic select's state: the existing [`SelectState`] (items, choice, open table, keys), the motion model, its
/// clock and the texts around the field.
pub struct ElasticSelectState {
    /// The behaviour.
    pub select: Entity<SelectState>,
    /// The motion.
    pub model: SelectModel,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<SelectInput>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    /// The error message (the helper line's place, as the field's).
    pub error: Option<SharedString>,
    /// The helper line.
    pub helper: Option<SharedString>,
    /// The last error shown, kept so it can slide out.
    last_error: SharedString,
    /// The value text before the last change and the one now: they crossfade in place.
    value: (SharedString, SharedString),
    value_id: u32,
}

impl EventEmitter<super::SelectEvent> for ElasticSelectState {}

impl ElasticSelectState {
    /// Over `select`, on the live clock, its model at rest on the select's own state.
    pub fn new(select: Entity<SelectState>, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        let (field, list) = Self::targets(&select, false, false, cx);
        Self {
            select,
            model: SelectModel::new(field, list, clock.now()),
            clock,
            journal: None,
            disabled: false,
            error: None,
            helper: None,
            last_error: SharedString::default(),
            value: (SharedString::default(), SharedString::default()),
            value_id: 0,
        }
    }

    /// The items as rows.
    pub fn rows(select: &SelectState) -> Vec<Row> {
        select
            .items
            .iter()
            .map(|i| Row {
                label: i.label.clone(),
                disabled: i.disabled,
            })
            .collect()
    }

    fn targets(
        select: &Entity<SelectState>,
        focused: bool,
        error: bool,
        cx: &App,
    ) -> (FieldTarget, ListTarget) {
        let s = select.read(cx);
        // A list in a sheet or a native menu leaves the field closed.
        let open = s.surface().anchored();
        (
            FieldTarget {
                focused: focused || open,
                filled: s.selected.is_some(),
                error,
                value_id: 0,
            },
            ListTarget {
                open,
                active: s.active_index(),
                selected: s.selected,
                shown: Shown::from_fn(s.items.len(), |_| true),
            },
        )
    }

    /// Sets the error message.
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if let Some(text) = &error {
            self.last_error = text.clone();
        }
        self.error = error;
        cx.notify();
    }

    fn record(&mut self, input: SelectInput) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
    }
}

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic select element: a closed field that grows into its list.
#[derive(IntoElement)]
pub struct ElasticSelect {
    state: Entity<ElasticSelectState>,
    label: SharedString,
    placeholder: SharedString,
    width: Width,
    max_w: Option<f32>,
    metrics: Option<ListMetrics>,
    tuning: Option<ListTuning>,
    /// Over the field metrics' `reserve_helper` (`reserve_helper`).
    reserve_helper: Option<bool>,
    presentation: OverlayPresentation,
    on_parts: Option<PartsHook>,
    tier: crate::surface::SurfaceTier,
}

impl ElasticSelect {
    /// A select over `state`, filling its column.
    pub fn new(state: &Entity<ElasticSelectState>) -> Self {
        Self {
            state: state.clone(),
            label: SharedString::default(),
            placeholder: SharedString::default(),
            width: Width::Fill,
            max_w: None,
            metrics: None,
            tuning: None,
            reserve_helper: None,
            presentation: OverlayPresentation::Auto,
            on_parts: None,
            tier: crate::surface::SurfaceTier::Ground,
        }
    }

    /// The tier the select sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); its
    /// fill, track and text resolve against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Where the open list shows: by the size class and the opening device ([`OverlayPresentation::Auto`], the
    /// default: the field grows into its list for a precise pointer or a wide window, a sheet holding the same list
    /// for touch on a compact one, the OS menu where `parallax-system` installs one), or the one the app forces.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// The floating label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// What shows beside the floated label while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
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

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ListMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The list's feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ListTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Whether the helper row's room is kept while no helper or error shows, over the field metrics'
    /// `reserve_helper`: off in a row, so the value sits centred with no empty row under the field.
    pub fn reserve_helper(mut self, reserve: bool) -> Self {
        self.reserve_helper = Some(reserve);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

fn act(state: &Entity<ElasticSelectState>, input: ListInput, window: &mut Window, cx: &mut App) {
    let select = state.read(cx).select.clone();
    select.update(cx, |s, cx| s.apply(input, window, cx));
}

impl RenderOnce for ElasticSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_select;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let list_tuning = self.tuning.unwrap_or(tokens.tuning);
        let field_tokens = cx.theme().parts.elastic_field;
        let state = self.state.clone();
        let (select, disabled) = {
            let s = state.read(cx);
            (s.select.clone(), s.disabled)
        };
        let (focus, list_focus) = {
            let s = select.read(cx);
            (s.focus_handle.clone(), s.list_focus.clone())
        };
        // Sync: the behaviour's open, active and chosen into the model, at the clock's now.
        let focused = focus.is_focused(window) || list_focus.is_focused(window);
        let has_error = state.read(cx).error.is_some();
        let (field_target, list_target) =
            ElasticSelectState::targets(&select, focused && !disabled, has_error, cx);
        let rows = ElasticSelectState::rows(select.read(cx));
        let selected_label = select
            .read(cx)
            .selected
            .and_then(|i| rows.get(i))
            .map(|r| r.label.clone());
        state.update(cx, |s, _| {
            let shown = selected_label.clone().unwrap_or_default();
            if s.value.1 != shown {
                s.value = (std::mem::take(&mut s.value.1), shown);
                s.value_id += 1;
            }
        });
        let label_text = self.label.clone();
        let weak = select.downgrade();
        select.update(cx, |s, _| {
            let first = sheet_target(s);
            s.surface_mut().set_generic(
                self.presentation,
                SheetLook::Generic {
                    label: (!label_text.is_empty()).then_some(label_text),
                    body: Rc::new(select_sheet(weak, first)),
                },
            )
        });
        let in_sheet = select.read(cx).surface().in_sheet();
        let value_id = state.read(cx).value_id;
        let field_target = FieldTarget {
            value_id,
            ..field_target
        };
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.list.metrics = metrics;
            s.model.list.tuning = list_tuning;
            s.model.field.tuning = field_tokens.tuning;
            if s.model.field.target != field_target {
                s.record(SelectInput::Field(FieldInput::Show(field_target)));
            }
            if s.model.list.target != list_target {
                s.record(SelectInput::List(ListIn::Show(list_target)));
            }
        });
        let fm = field_tokens.metrics;
        let colors = cx.theme().colors_on(self.tier);
        let paints = Paints::from_colors(&colors, disabled, &fm.base).0;
        let font = elastic_font(window, cx);
        let (label, placeholder) = (self.label.clone(), self.placeholder.clone());
        // With no label the value is the only row: centred on the shared first baseline, the placeholder always shown.
        let labelled = !label.is_empty();
        let value_dy = crate::text_field::elastic::value_shift(window, &font, &fm, labelled);
        let reserve_helper = self.reserve_helper.unwrap_or(fm.reserve_helper);
        let helper_room = reserve_helper || state.read(cx).helper.is_some() || has_error;
        let total = fm.height
            + match helper_room {
                true => fm.helper_gap + fm.helper_row,
                false => 0.,
            };
        let full = total + 2. * metrics.inset + metrics.max_rows * metrics.row_h;
        let open_now = select.read(cx).is_open();
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let paint_select = select.clone();
        let key_state = state.clone();
        let key_select = select.clone();
        let a11y_label = label.clone();
        let panel =
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let s = window.scale_factor();
                    let model = paint_state.read(cx).model.clone();
                    let (helper, error, last_error) = {
                        let st = paint_state.read(cx);
                        (
                            st.helper.clone().unwrap_or_default(),
                            st.error.clone().unwrap_or_default(),
                            st.last_error.clone(),
                        )
                    };
                    let error_text = if error.is_empty() { last_error } else { error };
                    let width = f32::from(bounds.size.width);
                    let frame =
                        crate::text_field::elastic::Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            config: Config {
                                helper: helper_room,
                                labelled,
                                ..SELECT_CONFIG
                            },
                            label: &label,
                            label_width: text_width(window, &label, &font, fm.font),
                            helper_width: text_width(window, &helper, &font, fm.small)
                                .max(text_width(window, &error_text, &font, fm.small)),
                            metrics: fm,
                        };
                    let parts = select_parts(&model, &frame);
                    let part = |name: &str| parts.iter().find(|p| p.name == name && p.opacity > 0.);
                    let lf = ListFrame {
                        origin: bounds.origin,
                        width: f32::from(bounds.size.width),
                        scale: s,
                        head: fm.height,
                    };
                    // The one surface: the field's own height, growing downwards.
                    if let Some(p) = part("panel") {
                        window.paint_quad(
                            gpui::fill(logical(&p.bounds, s), paints.fill)
                                .corner_radii(gpui::Corners::all(px(fm.radius))),
                        );
                    }
                    let err = model.field.error_weight();
                    if let Some(p) = part("indicator") {
                        window.paint_quad(gpui::fill(
                            logical(&p.bounds, s),
                            mix(paints.indicator, paints.error, err),
                        ));
                    }
                    let f = model.field.floated();
                    if let Some(p) = part("label") {
                        let b = logical(&p.bounds, s);
                        let size = fm.font + (fm.small - fm.font) * f;
                        let colour = mix(
                            mix(paints.quiet, paints.active, model.field.bar_extent()),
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
                    if let Some(p) = part("value") {
                        let b = logical(&p.bounds, s);
                        let origin = point(b.origin.x, b.origin.y + px(value_dy));
                        // Changing text crossfades in place: the old and the new at one x and baseline.
                        let (old, new) = paint_state.read(cx).value.clone();
                        let v = model.field.value_fade();
                        // A long value is cut with an ellipsis before the chevron.
                        let room = f32::from(b.size.width);
                        let hint = |t: &SharedString, window: &mut Window| {
                            let t = if t.is_empty() {
                                placeholder.clone()
                            } else {
                                t.clone()
                            };
                            fitted_line(window, &t, &font, fm.font, paints.text, room).text
                        };
                        let shown = if labelled { f } else { 1. };
                        let tone = |t: &SharedString| {
                            if t.is_empty() {
                                fade(paints.quiet, shown)
                            } else {
                                paints.text
                            }
                        };
                        let (old_text, new_text) = (hint(&old, window), hint(&new, window));
                        paint_text(
                            window,
                            cx,
                            &old_text,
                            &font,
                            fm.font,
                            fade(tone(&old), 1. - v),
                            origin,
                            b.size.height,
                        );
                        paint_text(
                            window,
                            cx,
                            &new_text,
                            &font,
                            fm.font,
                            fade(tone(&new), v),
                            origin,
                            b.size.height,
                        );
                    }
                    if let Some(p) = part("chevron") {
                        crate::text_field::elastic::paint_chevron(
                            window,
                            logical(&p.bounds, s),
                            model.list.opened(),
                            paints.quiet,
                            fm.base.u,
                        );
                    }
                    if let Some(p) = part("helper") {
                        let b = logical(&p.bounds, s);
                        let slide = fm.base.u;
                        let at = |dy: f32| point(b.origin.x, b.origin.y + px(dy));
                        paint_text(
                            window,
                            cx,
                            &helper,
                            &font,
                            fm.small,
                            fade(paints.quiet, 1. - err),
                            at(-slide * err),
                            b.size.height,
                        );
                        paint_text(
                            window,
                            cx,
                            &error_text,
                            &font,
                            fm.small,
                            fade(paints.error, err),
                            at(slide * (1. - err)),
                            b.size.height,
                        );
                    }
                    paint_list(window, cx, &model.list, &lf, &rows, &paints, &font);
                    if let Some(hook) = &on_parts {
                        hook(&parts, window, cx);
                    }
                    if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                        window.request_animation_frame();
                    }
                    // Pointer: the head toggles, a row picks or highlights, a press outside closes, the wheel scrolls.
                    let panel_bounds = parts
                        .iter()
                        .find(|p| p.name == "panel")
                        .map(|p| logical(&p.bounds, s))
                        .unwrap_or(bounds);
                    let open = model.list.target.open;
                    let head = fm.height;
                    let row_at = {
                        let tracks = row_layout(&model.list, &lf);
                        let row_h = model.list.metrics.row_h;
                        move |y: Pixels| {
                            let y = f32::from(y) * s;
                            tracks
                                .iter()
                                .position(|(top, _)| y >= *top && y < top + row_h * s)
                        }
                    };
                    let outside = {
                        let (state, select) = (paint_state.clone(), paint_select.clone());
                        move |event: &MouseDownEvent,
                              phase: gpui::DispatchPhase,
                              window: &mut Window,
                              cx: &mut App| {
                            if phase.bubble() && open && !panel_bounds.contains(&event.position) {
                                let _ = &select;
                                act(&state, ListInput::Cancel, window, cx);
                            }
                        }
                    };
                    window.on_mouse_event(outside);
                    let press = {
                        let (state, select) = (paint_state.clone(), paint_select.clone());
                        move |event: &MouseDownEvent,
                              phase: gpui::DispatchPhase,
                              window: &mut Window,
                              cx: &mut App| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !panel_bounds.contains(&event.position)
                                || state.read(cx).disabled
                            {
                                return;
                            }
                            let down = f32::from(event.position.y - bounds.origin.y);
                            if down < head {
                                let focus = select.read(cx).focus_handle.clone();
                                window.focus(&focus, cx);
                                let input = match open {
                                    true => ListInput::Cancel,
                                    false => ListInput::Open(Target::Selected),
                                };
                                act(&state, input, window, cx);
                            } else if let Some(i) = row_at(event.position.y) {
                                act(&state, ListInput::Pick(i), window, cx);
                            }
                        }
                    };
                    window.on_mouse_event(press);
                    if open {
                        let (state, row_at) = (paint_state.clone(), {
                            let tracks = row_layout(&model.list, &lf);
                            let row_h = model.list.metrics.row_h;
                            let active = model.list.target.active;
                            move |y: Pixels| {
                                let y = f32::from(y) * s;
                                tracks
                                    .iter()
                                    .position(|(top, _)| y >= *top && y < top + row_h * s)
                                    .filter(|i| Some(*i) != active)
                            }
                        });
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase.bubble()
                                && panel_bounds.contains(&event.position)
                                && let Some(i) = row_at(event.position.y)
                            {
                                act(&state, ListInput::Hover(i), window, cx);
                            }
                        });
                        let state = paint_state.clone();
                        window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                            if phase.bubble() && panel_bounds.contains(&event.position) {
                                let dy = match event.delta {
                                    ScrollDelta::Pixels(d) => -f32::from(d.y),
                                    ScrollDelta::Lines(d) => -d.y * 20.,
                                };
                                state.update(cx, |s, cx| {
                                    let t = s.clock.now();
                                    s.model.apply(Timed {
                                        t,
                                        input: SelectInput::List(ListIn::Wheel(dy)),
                                    });
                                    cx.notify();
                                });
                            }
                        });
                    }
                },
            )
            .size_full()
            .absolute();
        let list_focus_node = div().track_focus(&list_focus).size(px(0.));
        // The field paints in place, in its layer's order (inside a sheet, over the sheet's surface); while its list
        // shows it floats as a popup over every layer but toasts and tooltips. A deferred draw at the default
        // priority would paint before any dialog layer and vanish under a sheet that holds it.
        let lifted = {
            let list = &state.read(cx).model.list;
            list.target.open || list.opened() > 0.
        };
        let panel = div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h(px(full))
            .child(panel);
        let root = div().id(("elastic-select", state.entity_id())).relative();
        // Hugging (by choice): the field's least width; the trigger has no content width of its own.
        let min = fm.min_width();
        self.width
            .apply(root, min, min, self.max_w)
            .h(px(total))
            .track_focus(&focus)
            .role(gpui::Role::ComboBox)
            .aria_label(a11y_label)
            .aria_expanded(open_now)
            .aria_disabled(disabled)
            .when_some(selected_label.clone(), |this, value| this.aria_value(value))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if !key_state.read(cx).disabled && select_key(&key_select, event, window, cx) {
                    cx.stop_propagation();
                }
            })
            // In a sheet, the list's focus is there.
            .when(!in_sheet, |this| this.child(list_focus_node))
            .map(|this| match lifted {
                true => this.child(deferred(panel).with_priority(crate::popup::POPUP_PRIORITY)),
                false => this.child(panel),
            })
    }
}

/// Reads a list's model as it stands, and whether its clock is live.
type ReadList = Rc<dyn Fn(&App) -> (ListModel, bool)>;
/// Scrolls a list by px.
type WheelList = Rc<dyn Fn(f32, &mut App)>;
/// Hands a list input to the list's owner.
type ActOnList = Rc<dyn Fn(ListInput, &mut Window, &mut App)>;
/// Gets a list's drawn parts.
type ListParts = Rc<dyn Fn(&[Part], &mut Window, &mut App)>;

/// What a [`list_canvas`] needs from the list's owner each frame.
pub(crate) struct ListHost {
    /// The model as it stands, and whether its clock is live (the canvas then asks for frames while it moves).
    pub read: ReadList,
    /// The wheel moved the list by this many px.
    pub wheel: WheelList,
    /// A row pressed (`Pick`) or under the pointer (`Hover`), as the row the list shows (a combobox's filtered
    /// index); `Cancel` for a press outside.
    pub act: ActOnList,
    /// Debug hook: the list's drawn parts each paint, in device px (the harness).
    pub parts: Option<ListParts>,
}

/// A generic list on its own surface, the canvas's width, `top` px below the canvas's top: the panel and rows of
/// `host`'s model, a press on a row picks it, the pointer highlights, the wheel scrolls. `keep`: a band of that
/// height at the canvas's top (a combobox's field) that, with the panel, is inside while the list is open; a press
/// anywhere else cancels. `None` leaves presses outside to the surface around it (a sheet's scrim). The combobox's
/// list under its field, and every generic list in a sheet, draw here.
pub(crate) fn list_canvas(
    host: ListHost,
    rows: Vec<Row>,
    top: f32,
    keep: Option<f32>,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let s = window.scale_factor();
            let width = f32::from(bounds.size.width);
            let (model, live) = (host.read)(cx);
            let fm = cx.theme().parts.elastic_field.metrics;
            let paints = Paints::of(cx, false, &fm.base);
            let font = elastic_font(window, cx);
            let lf = ListFrame {
                origin: point(bounds.origin.x, bounds.origin.y + px(top)),
                width,
                scale: s,
                head: 0.,
            };
            let parts = list_parts(&model, &lf);
            let panel = parts.iter().find(|p| p.name == "panel" && p.opacity > 0.);
            if let Some(p) = panel {
                window.paint_quad(
                    gpui::fill(logical(&p.bounds, s), paints.fill)
                        .corner_radii(gpui::Corners::all(px(fm.radius))),
                );
            }
            paint_list(window, cx, &model, &lf, &rows, &paints, &font);
            if let Some(hook) = &host.parts {
                hook(&parts, window, cx);
            }
            if model.moving() && live {
                window.request_animation_frame();
            }
            let panel_rect = panel.map(|p| logical(&p.bounds, s));
            if let Some(head) = keep.filter(|_| model.target.open) {
                let head_rect = Bounds::new(bounds.origin, size(px(width), px(head)));
                let act = host.act.clone();
                window.on_mouse_event(
                    move |event: &MouseDownEvent, phase: gpui::DispatchPhase, window, cx| {
                        let inside = head_rect.contains(&event.position)
                            || panel_rect.is_some_and(|p| p.contains(&event.position));
                        if phase.bubble() && !inside {
                            act(ListInput::Cancel, window, cx);
                        }
                    },
                );
            }
            let Some(panel) = panel_rect else {
                return;
            };
            let tracks = row_layout(&model, &lf);
            let row_h = model.metrics.row_h * s;
            // The item under the pointer, as the row the list shows.
            let shown = model.target.shown;
            let row_at = move |y: Pixels| {
                let y = f32::from(y) * s;
                let item = tracks
                    .iter()
                    .position(|(top, _)| y >= *top && y < top + row_h)?;
                shown.row_of(item)
            };
            let (act, at) = (host.act.clone(), row_at.clone());
            window.on_mouse_event(
                move |event: &MouseDownEvent, phase: gpui::DispatchPhase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && panel.contains(&event.position)
                        && let Some(row) = at(event.position.y)
                    {
                        act(ListInput::Pick(row), window, cx);
                    }
                },
            );
            let act = host.act.clone();
            window.on_mouse_event(
                move |event: &MouseMoveEvent, phase: gpui::DispatchPhase, window, cx| {
                    if phase.bubble()
                        && panel.contains(&event.position)
                        && let Some(row) = row_at(event.position.y)
                    {
                        act(ListInput::Hover(row), window, cx);
                    }
                },
            );
            let wheel = host.wheel.clone();
            window.on_mouse_event(
                move |event: &gpui::ScrollEvent, phase: gpui::DispatchPhase, _, cx| {
                    if phase.bubble() && panel.contains(&event.position) {
                        let dy = match event.delta {
                            ScrollDelta::Pixels(d) => -f32::from(d.y),
                            ScrollDelta::Lines(d) => -d.y * 20.,
                        };
                        wheel(dy, cx);
                    }
                },
            );
        },
    )
    .size_full()
}

/// A generic list shown on its own in a sheet (a select's, a menu's): its motion on the live clock, made as the sheet
/// opens and dropped with it.
pub(crate) struct SheetList {
    model: ListModel,
    clock: Clock,
}

impl SheetList {
    /// At rest showing `target`, on the theme's numbers.
    pub(crate) fn new(target: ListTarget, cx: &App) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        let ElasticSelectTokens { metrics, tuning } = cx.theme().parts.elastic_select;
        let mut model = ListModel::new(metrics, target, clock.now());
        model.tuning = tuning;
        Self { model, clock }
    }

    /// What it moves toward.
    pub(crate) fn target(&self) -> ListTarget {
        self.model.target
    }

    /// Moves toward `target` from where it is, at the clock's now.
    pub(crate) fn show(&mut self, target: ListTarget) {
        let t = self.clock.now();
        self.model.advance_to(t);
        if self.model.target != target {
            self.model.apply(Timed {
                t,
                input: ListIn::Show(target),
            });
        }
    }

    /// The list in a sheet: `rows` at their full height (the sheet fits its content), drawn from this list's motion;
    /// it scrolls itself and hands its rows' inputs to `act`. A div, so the owner can add focus and keys.
    pub(crate) fn element(
        list: &Entity<SheetList>,
        rows: Vec<Row>,
        act: impl Fn(ListInput, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> gpui::Div {
        let height =
            super::elastic_list::list_height(&cx.theme().parts.elastic_select.metrics, rows.len());
        let (read, wheel) = (list.clone(), list.clone());
        let host = ListHost {
            read: Rc::new(move |cx| {
                let list = read.read(cx);
                let mut model = list.model.clone();
                model.advance_to(list.clock.now());
                (model, true)
            }),
            wheel: Rc::new(move |dy, cx| {
                wheel.update(cx, |list, cx| {
                    let t = list.clock.now();
                    list.model.apply(Timed {
                        t,
                        input: ListIn::Wheel(dy),
                    });
                    cx.notify();
                })
            }),
            act: Rc::new(act),
            parts: None,
        };
        div()
            .w_full()
            .h(px(height))
            .child(list_canvas(host, rows, 0., None))
    }
}

/// The select's keys on `select`, wherever its keyboard focus is (the trigger, its list in place or in a sheet):
/// whether the key was its.
fn select_key(
    select: &Entity<SelectState>,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let open = select.read(cx).is_open();
    if let Some(input) = key_input(open, &event.keystroke.key) {
        select.update(cx, |s, cx| s.apply(input, window, cx));
        true
    } else if let Some(text) = typed_text(&event.keystroke) {
        let text = text.to_owned();
        select.update(cx, |s, cx| s.type_letter(&text, window, cx));
        true
    } else {
        false
    }
}

/// What a select's sheet holds (a [`SheetLook::Generic`] body): its rows as a generic list with its own motion,
/// holding the select's list focus and keys. Weak, as the select keeps it. The sheet opens while the select is
/// mid-update, so its list starts at `first` (the select's last frame) and follows the select from its first frame.
fn select_sheet(
    select: WeakEntity<SelectState>,
    first: ListTarget,
) -> impl Fn(&mut Window, &mut App) -> SheetBody {
    move |_, cx| {
        let Some(select) = select.upgrade() else {
            return Box::new(|_, _| Vec::new());
        };
        let list = cx.new(|cx| SheetList::new(first, cx));
        Box::new(move |_, cx| {
            let target = sheet_target(select.read(cx));
            list.update(cx, |list, _| list.show(target));
            let (rows, focus) = {
                let s = select.read(cx);
                (ElasticSelectState::rows(s), s.list_focus.clone())
            };
            let (pick, keys) = (select.clone(), select.clone());
            let pick = move |input, window: &mut Window, cx: &mut App| {
                pick.update(cx, |s: &mut SelectState, cx| s.apply(input, window, cx))
            };
            vec![
                SheetList::element(&list, rows, pick, cx)
                    .track_focus(&focus)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if select_key(&keys, event, window, cx) {
                            cx.stop_propagation();
                        }
                    })
                    .into_any_element(),
            ]
        })
    }
}

/// What a select's list in a sheet shows: open, every row, its active and chosen options.
fn sheet_target(s: &SelectState) -> ListTarget {
    ListTarget {
        open: true,
        active: s.active_index(),
        selected: s.selected,
        shown: Shown::from_fn(s.items.len(), |_| true),
    }
}

use gpui::prelude::FluentBuilder as _;

/// Bounds of a part in logical px (for harness rules).
pub fn bounds_of(parts: &[Part], name: &str, scale: f32) -> Option<Bounds<Pixels>> {
    parts.iter().find(|p| p.name == name).map(|p| {
        Bounds::new(
            point(px(p.bounds.origin.x / scale), px(p.bounds.origin.y / scale)),
            size(
                px(p.bounds.size.width / scale),
                px(p.bounds.size.height / scale),
            ),
        )
    })
}

/// A colour used where a list item is hovered: the highlight's role. Exposed for the harness's justify panel.
pub fn highlight_role(cx: &App, fill: Hsla) -> Hsla {
    let c = cx.theme().colors;
    pick(&[c.accent, c.secondary, c.input], fill, 1.15, c.accent)
}

/// Whether a window's focus handle is on `handle` (used by the harness).
pub fn has_focus(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window)
}

#[allow(unused_imports)]
use spring_step as _;
