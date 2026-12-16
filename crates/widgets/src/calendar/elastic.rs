// The generic calendar: the month grid of `calendar.rs` (its dates, bounds and month arithmetic) drawn as one pure
// model advanced by an explicit clock. The owner's baseline (docs/widget-harness.md): the selection indicator travels
// between days as a shared element (Encouraged #20), months slide with Overlap (the grid first, the title a beat
// later), nothing jumps, every part on whole device pixels, every size derived ([`geometry`]).

//! The elastic calendar: a month grid whose selection indicator travels from day to day and whose months slide.

use gpui::Role as AccessRole;
use jiff::civil;
use parallax_motion::touch_physics::SpringState;

use super::DateBounds;
use crate::pickers::{
    Colour, Draw, Frame, Look, Node, PickerBase, PickerTokens, Ptr, Role, Subject, go, rests,
};
use crate::slider::elastic::{
    Measure, Rule, STEP, Side, Timed, When, dev, even, even_const, rect, rule, spring_for,
};

/// The month the lanes count from: December 2026 (month index = year·12 + month − 1).
const ZERO: i32 = 2026 * 12 + 11;

/// Month names, January first. Replace for another language.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Weekday initials, Monday first (ISO 8601 week).
const WEEKDAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// Sizes, logical px. Every default derives from [`PickerBase`] ([`CalendarMetrics::derive`]); the formula and reason
/// of each is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarMetrics {
    /// The base numbers these were derived from.
    pub base: PickerBase,
    /// A day's cell, a square: T = 44 (the touch target).
    pub cell: f32,
    /// The header row (month buttons and title): T.
    pub header_h: f32,
    /// The weekday row: even(T/φ) = 28.
    pub weekday_h: f32,
    /// The indicator's inset from its cell: 2u = 4.
    pub inset: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the indicator and the ring: u = 2.
    pub ring_gap: f32,
    /// Day and weekday font size, px: base font = 14.
    pub font: f32,
    /// Title font size, px: font + u = 16.
    pub title_font: f32,
    /// A text box's height: even(font·√2) = 20.
    pub row: f32,
    /// The chevron's stroke width: u = 2.
    pub stroke: f32,
}

impl CalendarMetrics {
    /// Every size from `b`.
    pub const fn derive(b: PickerBase) -> Self {
        Self {
            base: b,
            cell: b.target,
            header_h: b.target,
            weekday_h: even_const(b.target / b.phi),
            inset: 2. * b.u,
            ring_w: b.u,
            ring_gap: b.u,
            font: b.font,
            title_font: b.font + b.u,
            row: even_const(b.font * b.line),
            stroke: b.u,
        }
    }

    /// The owner's design, derived from [`PickerBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(PickerBase::DEFAULT);

    /// The indicator's diameter: cell − 2·inset = 36 (structural: equal inset on every side).
    pub fn indicator_d(&self) -> f32 {
        self.cell - 2. * self.inset
    }

    /// The cell for a width: T, or wider when the width allows (cells ≥ T where space allows).
    pub fn cell_for(&self, width: f32) -> f32 {
        even((width / 7.).floor()).max(self.cell)
    }
}

impl Default for CalendarMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel, derived from the metrics and their base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarTuning {
    /// The indicator and the month slide: (ω², 2ζω) from settle ζ and time.
    pub settle: (f32, f32),
    /// The details (title, day colours) follow the body a beat later: ζ = 1, ω = 2/lag (Overlap).
    pub detail: (f32, f32),
    /// The indicator's entrance: ζ = 1 over the short time (ease-out entrance, Encouraged #1).
    pub pop: (f32, f32),
}

impl CalendarTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &CalendarMetrics) -> Self {
        let b = m.base;
        Self {
            settle: spring_for(b.settle_zeta, b.settle_time),
            detail: spring_for(1., b.detail_lag_time * 5.83 / 2.),
            pop: spring_for(1., b.stretch_time),
        }
    }
}

impl Default for CalendarTuning {
    fn default() -> Self {
        Self::derive(&CalendarMetrics::DESIGN)
    }
}

/// The calendar's defaults in the theme (`theme.parts.pickers.calendar`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CalendarTokens {
    /// Sizes.
    pub metrics: CalendarMetrics,
    /// The feel.
    pub tuning: CalendarTuning,
}

/// The calendar's geometry table: every size, position, gap, radius and timing, derived. Add a row per new dimension;
/// the harness checks every measured row in every recorded frame.
pub fn geometry(m: &CalendarMetrics, t: &CalendarTuning) -> Vec<Rule> {
    let b = &m.base;
    let _ = t;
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
            "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "frame",
            "size constant across phases (width)",
            7. * m.cell,
            "7 · cell",
            "Owner rule (the Button): a widget never changes size when its state or phase changes; the box is sized once, six rows for any month.",
            When::Always,
            Measure::Width("frame"),
        ),
        rule(
            "frame",
            "size constant across phases (height)",
            m.header_h + m.weekday_h + 6. * m.cell,
            "header + weekday + 6 · cell",
            "As the width: months of four, five or six weeks all sit in the same six rows.",
            When::Always,
            Measure::Height("frame"),
        ),
        rule(
            "colour",
            "weekday letters",
            b.text_contrast,
            "mix(muted, foreground, t) at the least t where contrast on the surface ≥ 4.5",
            "WCAG 1.4.3 text 4.5:1 in light and dark: the muted role mixed toward the foreground just until it reads on the calendar's own surface (the page, or the date picker's card), per theme; quieter than a day number, never black.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "day numbers",
            b.text_contrast,
            "foreground on the surface; today: primary; the selected: on-primary on primary",
            "WCAG 1.4.3 text 4.5:1 through the theme's paired roles (the foreground measures 18:1 light and 14:1 dark); days outside the bounds use the muted role (WCAG exempts inactive).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "grids",
            "the days leave with their grid",
            0.,
            "the weekday row, title and numbers fade on the zoom spring; a leaving grid is gone at 80% of it",
            "Nothing of the day view remains over the month or year grid: the weekday letters go with the days and return when zooming in; exits about 20% faster than entrances (Encouraged #1).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "grids",
            "month and year cells",
            0.,
            "4 columns of floor_even(7·cell / 4) = 76, centred (2 px margin each side); month rows 2·cell = 88, year rows cell = 44",
            "Tapping the title zooms out, as Material, iOS and React Aria do: days to months to a page of 24 years. Every cell is a full 44 px target in height and ≥ 76 in width; the grids fill the same 264 px body, so the box never changes size (owner rule, the Button).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "grids",
            "zoom morph",
            0.,
            "lvl is a spring (0 days, 1 months, 2 years); each grid fades by its weight max(0, 1 − |lvl − l|); the indicator's centre and size are the weighted mean of its place in each grid",
            "Encouraged #20 and morph over teleport: the day disc travels and grows into the month capsule (cell width − 2·inset by 36) and then the year capsule; the grids share no geometry, so they crossfade (#18) while it travels. The capsule is the disc stretched: the real shape of a wide cell's selection.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "grids",
            "keys",
            0.,
            "Page Up/Down: month / year / 24 years; with Shift: year / ten years / 24 years; arrows move the cursor; M and Y zoom out, Enter or Escape zoom in",
            "React Aria's calendar (Page = month, Shift+Page = year); keyboard works on every grid.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "icon",
            "icon slot centre constant, x (previous)",
            m.header_h / 2.,
            "prev_cx − frame_left = T/2",
            "Owner rule (the Button): the chevron lives in one fixed T × T slot, drawn on the 24 keyline box centred in it (parallax-icons chevron-left); the slot never moves with the month.",
            When::Always,
            Measure::Distance(("frame", Side::Left), ("prev", Side::CentreX)),
        ),
        rule(
            "icon",
            "icon slot centre constant, y (previous)",
            m.header_h / 2.,
            "prev_cy − frame_top = T/2",
            "As x.",
            When::Always,
            Measure::Distance(("frame", Side::Top), ("prev", Side::CentreY)),
        ),
        rule(
            "icon",
            "icon slot centre constant, x (next)",
            m.header_h / 2.,
            "frame_right − next_cx = T/2",
            "As the previous button, mirrored.",
            When::Always,
            Measure::Distance(("next", Side::CentreX), ("frame", Side::Right)),
        ),
        rule(
            "day",
            "cell width",
            m.cell,
            "cell = T",
            "Seven columns of one target each, so every day is a full touch target: 7 × 44 = 308. Wider space grows the cell on an even size.",
            When::Always,
            Measure::Width("day"),
        ),
        rule(
            "day",
            "cell height",
            m.cell,
            "cell = T",
            "A square cell: the same target in both directions; six rows hold any month.",
            When::Always,
            Measure::Height("day"),
        ),
        rule(
            "indicator",
            "indicator diameter",
            m.indicator_d(),
            "d = cell − 2·inset (structural)",
            "Equal inset on every side of the cell; a real circle (owner's Avoid #1/#16 allow it: a selection disc, not a pill).",
            When::Rest,
            Measure::Width("indicator"),
        ),
        rule(
            "indicator",
            "indicator height",
            m.indicator_d(),
            "h = d",
            "A circle: width and height equal at rest.",
            When::Rest,
            Measure::Height("indicator"),
        ),
        rule(
            "indicator",
            "indicator radius",
            m.indicator_d() / 2.,
            "r = d / 2",
            "A circle; concentric with the ring outside it.",
            When::Rest,
            Measure::Radius("indicator"),
        ),
        rule(
            "indicator",
            "inset",
            m.inset,
            "inset = 2u",
            "Equal on all four sides of the selected day; two grid units keep the disc off the neighbours' discs by 8 px (4 + 4).",
            When::Rest,
            Measure::Distance(("day-selected", Side::Left), ("indicator", Side::Left)),
        ),
        rule(
            "indicator",
            "centred in its day, x",
            0.,
            "indicator_cx − day_cx = 0",
            "The indicator rests exactly on its cell: whole-pixel centre, both sizes even.",
            When::Rest,
            Measure::Distance(
                ("day-selected", Side::CentreX),
                ("indicator", Side::CentreX),
            ),
        ),
        rule(
            "indicator",
            "centred in its day, y",
            0.,
            "indicator_cy − day_cy = 0",
            "As x.",
            When::Rest,
            Measure::Distance(
                ("day-selected", Side::CentreY),
                ("indicator", Side::CentreY),
            ),
        ),
        rule(
            "ring",
            "ring offset",
            m.ring_gap + m.ring_w,
            "indicator_left − ring_left = gap + width = 2u",
            "Owner's design (outline 2 px); the ring's outer edge is the cell's edge (d + 2·(gap + width) = cell), so it never clips.",
            When::Rest,
            Measure::Distance(("ring", Side::Left), ("indicator", Side::Left)),
        ),
        rule(
            "ring",
            "ring radius",
            m.indicator_d() / 2. + m.ring_gap + m.ring_w,
            "ring_r = indicator_r + gap + width",
            "Concentric radii: the ring runs parallel to the indicator.",
            When::Rest,
            Measure::Radius("ring"),
        ),
        rule(
            "header",
            "month button width",
            b.target,
            "T",
            "Fitts: the previous and next buttons are full targets.",
            When::Always,
            Measure::Width("prev"),
        ),
        rule(
            "header",
            "month button height",
            m.header_h,
            "header = T",
            "The header row is one target tall.",
            When::Always,
            Measure::Height("prev"),
        ),
        rule(
            "header",
            "title row",
            m.row,
            "even(title font · √2)",
            "Inside the 1.3–1.5 UI line-height band, on an even pixel so it centres on the header's whole-pixel middle.",
            When::Always,
            Measure::Height("title"),
        ),
        rule(
            "header",
            "title centred",
            0.,
            "title_cy − header_cy = 0",
            "One centre line for the header (both even).",
            When::Always,
            Measure::Distance(("prev", Side::CentreY), ("title", Side::CentreY)),
        ),
        rule(
            "weekday",
            "weekday row",
            m.weekday_h,
            "even(T / φ) = even(27.19)",
            "Golden ratio under the target: a quieter row than the days, still above WCAG 2.5.8's 24 px.",
            When::Always,
            Measure::Height("weekday"),
        ),
        rule(
            "weekday",
            "weekday width",
            m.cell,
            "cell",
            "Each weekday label sits over its column.",
            When::Always,
            Measure::Width("weekday"),
        ),
        rule(
            "font",
            "day font",
            m.font,
            "font = 14",
            "Owner's body size. Digits are tabular (owner's Avoid #17), so a day's number never shifts its cell.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "font",
            "title font",
            m.title_font,
            "font + u = 16",
            "One grid unit over the body: a heading, no negative kerning (Avoid #4), sentence case and no period (Avoid #18/#20).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            b.contrast,
            "day text: foreground on background; selected: on-primary on primary",
            "WCAG 1.4.3 text 4.5:1 through the theme's paired roles; the selection is a solid role, never opacity (Avoid #7); days outside the bounds use the muted role (WCAG exempts inactive).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "a11y",
            "spoken names",
            0.,
            "weekday: full day name; day: full date",
            "WCAG 1.3.1 / 4.1.2: the visible single letters stay, the accessible names are 'Monday' and 'Friday, 4 December 2026'; the selected day is marked selected.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "indicator travels",
            0.,
            "ix, iy are springs toward the selected cell",
            "Encouraged #20: one indicator travels between days and across a month change; it appears by growing from its cell (ease-out entrance, #1), never by cutting in.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "months slide",
            0.,
            "view is a spring toward the shown month",
            "Morph over teleport: the grid slides by one page, the title follows a beat later (Overlap); no bounce (Encouraged #13); an interruption retargets from the current page.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ζ",
            b.settle_zeta,
            "ζ = 1",
            "Critically damped: calm, no overshoot.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle time",
            b.settle_time,
            "300 ms",
            "Material medium duration; the owner's track fade .3 s.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "detail lag",
            b.detail_lag_time,
            "100 ms",
            "Overlap: the owner's 70–120 ms stagger.",
            When::Spec,
            Measure::None,
        ),
    ]
}

/// Which grid the body shows: days of a month, months of a year, or a page of years (Material, iOS and React Aria all
/// zoom out from the title this way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// The days of the shown month.
    Days,
    /// The twelve months of the shown year.
    Months,
    /// A page of 24 years.
    Years,
}

impl Level {
    fn index(self) -> usize {
        match self {
            Level::Days => 0,
            Level::Months => 1,
            Level::Years => 2,
        }
    }

    /// The level above (zoomed out), if any.
    fn out(self) -> Option<Level> {
        match self {
            Level::Days => Some(Level::Months),
            Level::Months => Some(Level::Years),
            Level::Years => None,
        }
    }

    /// The level below (zoomed in), if any.
    fn into(self) -> Option<Level> {
        match self {
            Level::Years => Some(Level::Months),
            Level::Months => Some(Level::Days),
            Level::Days => None,
        }
    }

    /// Level → (columns, rows, months a chevron or Page key moves): days 7 × 6 and a month; months 4 × 3 and a year;
    /// years 4 × 6 and a page of 24 years. Add a level with a row.
    fn grid(self) -> (i32, i32, i32) {
        match self {
            Level::Days => (7, 6, 1),
            Level::Months => (4, 3, 12),
            Level::Years => (4, 6, 288),
        }
    }
}

/// Month names, short, for the month grid.
const SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The first year of year page 0, and how many years a page holds (4 columns × 6 rows).
const YEAR_ZERO: i32 = 2000;
const PAGE_YEARS: i32 = 24;

impl CalendarMetrics {
    /// The month and year cells' width: a quarter of the grid, rounded down to even (76 for 308), centred with the
    /// remainder as margin (2 + 2).
    pub fn cell_w(&self, width: f32) -> f32 {
        ((7. * self.cell_for(width) / 4.) / 2.).floor() * 2.
    }
}

/// One input to the calendar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CalendarInput {
    /// Pick a day (ignored when outside the bounds).
    Select(civil::Date),
    /// Show another month, by this many months (the selection stays); a chevron moves a month, a year or 24 years.
    Month(i32),
    /// Move the selection by this many days (keys).
    Step(i32),
    /// Show a grid.
    Show(Level),
    /// Show this month (year·12 + month − 1) and go to a grid.
    Jump(i32, Level),
}

/// The calendar's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarModel {
    /// The feel.
    pub tuning: CalendarTuning,
    /// The clock time reached, s.
    pub time: f64,
    /// The day the app calls today.
    pub today: civil::Date,
    /// The selectable days.
    pub bounds: DateBounds,
    /// The picked day.
    pub selected: Option<civil::Date>,
    /// The shown month: year·12 + month − 1.
    pub shown: i32,
    /// The grid shown (its target).
    pub level: Level,
    /// The surface the calendar sits on (the date picker's card is a field).
    pub ground: Role,
    /// How zoomed out the body is: 0 days, 1 months, 2 years.
    pub lvl: SpringState,
    /// The view along the months, in pages from `ZERO` (days).
    pub view: SpringState,
    /// The view along the years, in years from 2026 (months).
    pub vm: SpringState,
    /// The view along the year pages (years).
    pub vy: SpringState,
    /// The title's view, a beat behind.
    pub title: SpringState,
    /// The indicator's column, in cells along the months laid end to end (7 per month).
    pub ix: SpringState,
    /// The indicator's row.
    pub iy: SpringState,
    /// The day colours' follower of the indicator, column.
    pub fx: SpringState,
    /// The day colours' follower of the indicator, row.
    pub fy: SpringState,
    /// The month cursor's column and row (the shown month), along the years laid end to end (4 per year).
    pub mx: SpringState,
    /// See `mx`.
    pub my: SpringState,
    /// The year cursor's column and row, along the year pages (4 per page).
    pub yx: SpringState,
    /// See `yx`.
    pub yy: SpringState,
    /// The indicator's size, 0 to 1.
    pub pop: SpringState,
}

fn month_of(d: civil::Date) -> i32 {
    i32::from(d.year()) * 12 + i32::from(d.month()) - 1
}

/// (column, row) of `d` in its month's grid, Monday first.
fn cell_of(d: civil::Date) -> (i32, i32) {
    let first = d.first_of_month();
    let k = i32::from(first.weekday().to_monday_zero_offset()) + i32::from(d.day()) - 1;
    (k % 7, k / 7)
}

fn date_at(month: i32, day: i32) -> Option<civil::Date> {
    let (y, m) = (month.div_euclid(12), month.rem_euclid(12) + 1);
    civil::Date::new(
        i16::try_from(y).ok()?,
        i8::try_from(m).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()
}

/// The year page a year is on, and its index in the page.
fn page_of(year: i32) -> (i32, i32) {
    (
        (year - YEAR_ZERO).div_euclid(PAGE_YEARS),
        (year - YEAR_ZERO).rem_euclid(PAGE_YEARS),
    )
}

fn rest(s: f32) -> SpringState {
    SpringState { x: s, v: 0. }
}

impl CalendarModel {
    /// At rest on December 2026 with 4 December selected, days shown, at time `t` (the harness's fixed "today").
    pub fn new(tuning: CalendarTuning, t: f64) -> Self {
        Self::on(tuning, t, civil::date(2026, 12, 4))
    }

    /// As [`CalendarModel::new`], with `today` the day the app calls today: selected, shown and highlighted.
    pub fn on(tuning: CalendarTuning, t: f64, today: civil::Date) -> Self {
        let mut m = Self {
            tuning,
            time: t,
            today,
            bounds: DateBounds::default(),
            selected: Some(today),
            shown: month_of(today),
            level: Level::Days,
            ground: Role::Background,
            lvl: rest(0.),
            view: rest(0.),
            vm: rest(0.),
            vy: rest(0.),
            title: rest(0.),
            ix: rest(0.),
            iy: rest(0.),
            fx: rest(0.),
            fy: rest(0.),
            mx: rest(0.),
            my: rest(0.),
            yx: rest(0.),
            yy: rest(0.),
            pop: rest(1.),
        };
        let (x, y) = m.target();
        (m.ix.x, m.iy.x, m.fx.x, m.fy.x) = (x, y, x, y);
        let c = m.cursors();
        (m.vm.x, m.vy.x, m.mx.x, m.my.x, m.yx.x, m.yy.x) = (c[0], c[1], c[2], c[3], c[4], c[5]);
        m
    }

    /// The indicator's resting place on the days (world column, row).
    fn target(&self) -> (f32, f32) {
        match self.selected {
            Some(d) => {
                let (c, r) = cell_of(d);
                (((month_of(d) - ZERO) * 7 + c) as f32, r as f32)
            }
            None => (self.ix.x, self.iy.x),
        }
    }

    /// The upper grids' targets: [months view, years view, month cursor x, y, year cursor x, y].
    fn cursors(&self) -> [f32; 6] {
        let (year, month) = (self.shown.div_euclid(12), self.shown.rem_euclid(12));
        let (page, i) = page_of(year);
        [
            (year - 2026) as f32,
            page as f32,
            ((year - 2026) * 4 + month % 4) as f32,
            (month / 4) as f32,
            (page * 4 + i % 4) as f32,
            (i / 4) as f32,
        ]
    }

    fn view_target(&self) -> f32 {
        (self.shown - ZERO) as f32
    }

    fn pop_target(&self) -> f32 {
        f32::from(u8::from(
            self.selected.is_some() || self.level != Level::Days,
        ))
    }

    /// Whether `d` may be picked.
    pub fn selectable(&self, d: civil::Date) -> bool {
        self.bounds.contains(&d)
    }

    fn select(&mut self, d: civil::Date) {
        if !self.selectable(d) {
            return;
        }
        if self.selected.is_none() {
            // Nothing to travel from: the indicator appears on the day by growing (pop), not by cutting in.
            let (c, r) = cell_of(d);
            let x = ((month_of(d) - ZERO) * 7 + c) as f32;
            (self.ix, self.iy) = (rest(x), rest(r as f32));
            (self.fx, self.fy) = (self.ix, self.iy);
            self.pop = rest(0.);
        }
        self.selected = Some(d);
        self.shown = month_of(d);
    }

    /// The model at time `t`: whole steps only.
    pub fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            self.time += STEP;
        }
    }

    fn step(&mut self, dt: f32) {
        let tu = self.tuning;
        let (tx, ty) = self.target();
        let c = self.cursors();
        let lvl = self.level.index() as f32;
        let view = self.view_target();
        go(&mut self.view, view, tu.settle, dt);
        go(&mut self.ix, tx, tu.settle, dt);
        go(&mut self.iy, ty, tu.settle, dt);
        go(&mut self.lvl, lvl, tu.settle, dt);
        for (lane, to) in [
            (&mut self.vm, c[0]),
            (&mut self.vy, c[1]),
            (&mut self.mx, c[2]),
            (&mut self.my, c[3]),
            (&mut self.yx, c[4]),
            (&mut self.yy, c[5]),
        ] {
            go(lane, to, tu.settle, dt);
        }
        let (view_x, ix, iy) = (self.view.x, self.ix.x, self.iy.x);
        go(&mut self.title, view_x, tu.detail, dt);
        go(&mut self.fx, ix, tu.detail, dt);
        go(&mut self.fy, iy, tu.detail, dt);
        let pop = self.pop_target();
        go(&mut self.pop, pop, tu.pop, dt);
    }

    /// Whether anything still moves.
    pub fn moving(&self) -> bool {
        let (tx, ty) = self.target();
        let c = self.cursors();
        !(rests(&self.view, self.view_target())
            && rests(&self.ix, tx)
            && rests(&self.iy, ty)
            && rests(&self.lvl, self.level.index() as f32)
            && rests(&self.vm, c[0])
            && rests(&self.vy, c[1])
            && rests(&self.mx, c[2])
            && rests(&self.my, c[3])
            && rests(&self.yx, c[4])
            && rests(&self.yy, c[5])
            && rests(&self.title, self.view.x)
            && rests(&self.fx, self.ix.x)
            && rests(&self.fy, self.iy.x)
            && rests(&self.pop, self.pop_target()))
    }

    /// Advances to `timed.t`, then applies its input. Every input retargets the springs from where they are.
    pub fn apply(&mut self, timed: Timed<CalendarInput>) {
        self.advance_to(timed.t);
        match timed.input {
            CalendarInput::Select(d) => self.select(d),
            CalendarInput::Month(n) => self.shown += n,
            CalendarInput::Step(n) => {
                let from = self.selected.unwrap_or(self.today);
                if let Ok(d) = from.checked_add(jiff::Span::new().days(i64::from(n))) {
                    self.select(d);
                }
            }
            CalendarInput::Show(level) => self.level = level,
            CalendarInput::Jump(month, level) => {
                self.shown = month;
                self.level = level;
            }
        }
    }
}

/// The page's days: (day, column, row) for the month `page`.
fn page_days(page: i32) -> Vec<(civil::Date, i32, i32)> {
    let Some(first) = date_at(page, 1) else {
        return Vec::new();
    };
    (1..=i32::from(first.days_in_month()))
        .filter_map(|day| {
            let d = date_at(page, day)?;
            let (c, r) = cell_of(d);
            Some((d, c, r))
        })
        .collect()
}

/// Smooth 0 to 1 as `dist` (cells) falls from `far` to `near`.
fn near(dist: f32, near: f32, far: f32) -> f32 {
    ((far - dist) / (far - near)).clamp(0., 1.)
}

/// The two pages of a view lane that are on screen.
fn pages(at: f32) -> [i32; 2] {
    let lo = at.floor() as i32;
    [lo, lo + 1]
}

impl Subject for CalendarModel {
    type Metrics = CalendarMetrics;
    type Tuning = CalendarTuning;
    type Input = CalendarInput;
    const ROLE: AccessRole = AccessRole::Grid;

    fn tokens(t: &PickerTokens) -> (CalendarMetrics, CalendarTuning) {
        (t.calendar.metrics, t.calendar.tuning)
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn advance_to(&mut self, t: f64) {
        CalendarModel::advance_to(self, t)
    }
    fn apply(&mut self, timed: Timed<CalendarInput>) {
        CalendarModel::apply(self, timed)
    }
    fn moving(&self) -> bool {
        CalendarModel::moving(self)
    }
    fn held(&self) -> bool {
        false
    }
    fn set_tuning(&mut self, t: CalendarTuning) {
        self.tuning = t;
    }
    fn released(self) -> Self {
        self
    }
    fn size(m: &CalendarMetrics, width: f32) -> (f32, f32) {
        let cell = m.cell_for(width);
        (7. * cell, m.header_h + m.weekday_h + 6. * cell)
    }

    fn draws(&self, m: &CalendarMetrics, f: &Frame) -> Vec<Draw> {
        let s = f.scale;
        let (ox, oy) = (
            dev(f32::from(f.origin.x) * s),
            dev(f32::from(f.origin.y) * s),
        );
        let cell = even(m.cell_for(f.width) * s);
        let grid_w = 7. * cell;
        let head = even(m.header_h * s);
        let wd_h = even(m.weekday_h * s);
        let row = even(m.row * s);
        let grid_top = oy + head + wd_h;
        let grid = rect(ox, grid_top, grid_w, 6. * cell);
        let title_rect = rect(ox + head, oy, grid_w - 2. * head, head);
        // The box is sized once, for every phase (owner rule, the Button, 2026-12-04): it never changes with the month
        // or the grid shown.
        let mut out = vec![Draw::new(
            "frame",
            rect(ox, oy, grid_w, head + wd_h + 6. * cell),
            0.,
            Look::Bare,
        )];
        let ink = Colour::Role(Role::Foreground);
        let ground = self.ground;
        // Text on the calendar's surface, fading with `shown` toward it.
        let slot = |rest: Role, near: f32, shown: f32| Colour::Slot {
            rest,
            ground,
            near,
            shown,
            placeholder: None,
        };
        let lv = self.lvl.x.clamp(0., 2.);
        let weight = |l: usize| (1. - (lv - l as f32).abs()).max(0.);
        // How visible a grid's text is: its weight while it arrives, and a fifth sooner while it leaves (exits about
        // 20% faster, Encouraged #1), so nothing of the days remains over the months or years.
        let visible = |l: usize| {
            let w = weight(l);
            if l == self.level.index() {
                w
            } else {
                ((w - 0.2) / 0.8).clamp(0., 1.)
            }
        };
        for (name, icon, x) in [
            ("prev", "chevron-left", ox),
            ("next", "chevron-right", ox + grid_w - head),
        ] {
            out.push(Draw::new(
                name,
                rect(x, oy, head, head),
                0.,
                Look::Icon(icon, ink),
            ));
        }
        // The title of each grid, sliding with that grid's view (the days' a beat behind), faded by its weight.
        let views = [self.view.x, self.vm.x, self.vy.x];
        let title_views = [self.title.x, self.vm.x, self.vy.x];
        for (l, &title_view) in title_views.iter().enumerate() {
            if visible(l) <= 0. {
                continue;
            }
            for page in pages(title_view) {
                if (page as f32 - title_view).abs() >= 1. {
                    continue;
                }
                let offset = dev((page as f32 - title_view) * title_rect.size.width);
                let text = match l {
                    0 => {
                        let month = page + ZERO;
                        format!(
                            "{} {}",
                            MONTHS[month.rem_euclid(12) as usize],
                            month.div_euclid(12)
                        )
                    }
                    1 => format!("{}", 2026 + page),
                    _ => format!(
                        "{} – {}",
                        YEAR_ZERO + page * PAGE_YEARS,
                        YEAR_ZERO + page * PAGE_YEARS + PAGE_YEARS - 1
                    ),
                };
                out.push(
                    Draw::new(
                        "title",
                        rect(
                            title_rect.origin.x + offset,
                            oy + (head - row) / 2.,
                            title_rect.size.width,
                            row,
                        ),
                        0.,
                        Look::Text {
                            text,
                            size: m.title_font,
                            colour: slot(Role::Foreground, 0., visible(l)),
                            centred: true,
                        },
                    )
                    .clipped(title_rect),
                );
            }
        }
        // The weekday letters belong to the days: they leave with the day grid. Quieter than the numbers: derived from
        // the muted role to 4.5:1 on the surface (WCAG 1.4.3), never plain black or a fixed grey.
        let weekday = Colour::Slot {
            rest: Role::Foreground,
            ground,
            near: 0.,
            shown: visible(0),
            placeholder: Some(m.base.text_contrast),
        };
        for (i, label) in WEEKDAYS.iter().enumerate().filter(|_| visible(0) > 0.) {
            out.push(Draw::new(
                "weekday",
                rect(ox + i as f32 * cell, oy + head, cell, wd_h),
                0.,
                Look::Text {
                    text: (*label).into(),
                    size: m.font,
                    colour: weekday,
                    centred: true,
                },
            ));
        }
        // The grids' cells. Level → (columns, cell width, cell height, left margin), in device px.
        let cw = ((grid_w / 4.) / 2.).floor() * 2.;
        let margin = (grid_w - 4. * cw) / 2.;
        let geom = [
            (7., cell, cell, 0.),
            (4., cw, 2. * cell, margin),
            (4., cw, cell, margin),
        ];
        let (fx, fy) = (self.fx.x, self.fy.x);
        let cursor = [(0., 0.), (self.mx.x, self.my.x), (self.yx.x, self.yy.x)];
        let (year, month0) = (self.shown.div_euclid(12), self.shown.rem_euclid(12));
        let mut first_cell = None;
        for l in 0..3 {
            let w = visible(l);
            if w <= 0. {
                continue;
            }
            let (cols, cwl, chl, left) = geom[l];
            for page in pages(views[l]) {
                if (page as f32 - views[l]).abs() >= 1. {
                    continue;
                }
                let offset = dev((page as f32 - views[l]) * grid_w);
                // (name, text, column, row, rest role, near)
                let cells: Vec<(&'static str, String, i32, i32, Role, f32)> = match l {
                    0 => page_days(page + ZERO)
                        .into_iter()
                        .map(|(d, c, r)| {
                            let dist = (((page * 7 + c) as f32 - fx).powi(2)
                                + (r as f32 - fy).powi(2))
                            .sqrt();
                            let k = if self.selected.is_some() {
                                near(dist, 0.2, 0.6)
                            } else {
                                0.
                            };
                            let role = if !self.selectable(d) {
                                Role::Quiet
                            } else if d == self.today {
                                Role::Primary
                            } else {
                                Role::Foreground
                            };
                            let name = if Some(d) == self.selected && self.pop.x > 0. {
                                "day-selected"
                            } else {
                                "day"
                            };
                            (name, d.day().to_string(), c, r, role, k)
                        })
                        .collect(),
                    1 => (0..12)
                        .map(|i| {
                            let (c, r) = (i % 4, i / 4);
                            let dist =
                                (((2026 + page) * 4 + c - 2026 * 4) as f32 - cursor[1].0).powi(2);
                            let k =
                                near((dist + (r as f32 - cursor[1].1).powi(2)).sqrt(), 0.2, 0.6);
                            let today = 2026 + page == i32::from(self.today.year())
                                && i == i32::from(self.today.month()) - 1;
                            (
                                "month",
                                SHORT[i as usize].to_string(),
                                c,
                                r,
                                if today {
                                    Role::Primary
                                } else {
                                    Role::Foreground
                                },
                                k,
                            )
                        })
                        .collect(),
                    _ => (0..PAGE_YEARS)
                        .map(|i| {
                            let (c, r) = (i % 4, i / 4);
                            let dist = ((page * 4 + c) as f32 - cursor[2].0).powi(2)
                                + (r as f32 - cursor[2].1).powi(2);
                            let k = near(dist.sqrt(), 0.2, 0.6);
                            let y = YEAR_ZERO + page * PAGE_YEARS + i;
                            let role = if y == i32::from(self.today.year()) {
                                Role::Primary
                            } else {
                                Role::Foreground
                            };
                            ("year", y.to_string(), c, r, role, k)
                        })
                        .collect(),
                };
                for (name, text, c, r, role, k) in cells {
                    let cell_rect = rect(
                        ox + offset + left + c as f32 * cwl,
                        grid_top + r as f32 * chl,
                        cwl,
                        chl,
                    );
                    let _ = cols;
                    // The text box is one line tall, centred in its cell.
                    let draw = Draw::new(
                        name,
                        cell_rect,
                        0.,
                        Look::Text {
                            text,
                            size: m.font,
                            colour: slot(role, k, w),
                            centred: true,
                        },
                    )
                    .clipped(grid);
                    first_cell.get_or_insert(out.len());
                    out.push(draw);
                }
            }
        }
        // The indicator: one shared element. Its centre and size are the weighted mean of where it sits in each
        // grid (the day's disc, the month's and year's capsule), so zooming makes it travel and morph, not cut.
        let show = self.pop.x > 0. && (self.selected.is_some() || lv > 0.001);
        if show {
            let d = even(m.indicator_d() * s);
            let inset = dev(m.inset * s);
            let v = |l: usize| (views[l], geom[l]);
            let mut sum = (0., 0., 0., 0., 0.);
            let places = [
                self.selected.map(|_| {
                    let (view, (_, cwl, chl, _)) = v(0);
                    (
                        dev((self.ix.x - view * 7.) * cwl) + cwl / 2.,
                        dev(self.iy.x * chl) + chl / 2.,
                        d,
                        d,
                    )
                }),
                Some({
                    let (view, (_, cwl, chl, left)) = v(1);
                    (
                        left + dev((cursor[1].0 - view * 4.) * cwl) + cwl / 2.,
                        dev(cursor[1].1 * chl) + chl / 2.,
                        cwl - 2. * inset,
                        d,
                    )
                }),
                Some({
                    let (view, (_, cwl, chl, left)) = v(2);
                    (
                        left + dev((cursor[2].0 - view * 4.) * cwl) + cwl / 2.,
                        dev(cursor[2].1 * chl) + chl / 2.,
                        cwl - 2. * inset,
                        d,
                    )
                }),
            ];
            for (l, place) in places.iter().enumerate() {
                if let Some((x, y, w, h)) = place {
                    let k = weight(l);
                    sum = (
                        sum.0 + k,
                        sum.1 + k * x,
                        sum.2 + k * y,
                        sum.3 + k * w,
                        sum.4 + k * h,
                    );
                }
            }
            if sum.0 > 0. {
                let (cx, cy) = (ox + dev(sum.1 / sum.0), grid_top + dev(sum.2 / sum.0));
                let pop = self.pop.x.min(1.);
                let (iw, ih) = (even(sum.3 / sum.0 * pop), even(sum.4 / sum.0 * pop));
                let disc = Draw::new(
                    "indicator",
                    rect(cx - iw / 2., cy - ih / 2., iw, ih),
                    iw.min(ih) / 2.,
                    Look::Fill(Colour::Role(Role::Primary)),
                )
                .clipped(grid);
                let ring = dev((m.ring_gap + m.ring_w) * s);
                let (ow, oh) = (iw + 2. * ring, ih + 2. * ring);
                let focus = Draw::new(
                    "ring",
                    rect(cx - ow / 2., cy - oh / 2., ow, oh),
                    ow.min(oh) / 2.,
                    Look::Ring(Colour::Role(Role::Ring), dev(m.ring_w * s)),
                )
                .clipped(grid)
                .when(f.ring);
                // The disc goes under the cell text: before the first cell.
                out.insert(first_cell.unwrap_or(out.len()), disc);
                out.push(focus);
            }
        }
        let _ = (year, month0);
        out
    }

    fn pointer(&self, m: &CalendarMetrics, f: &Frame, ptr: Ptr) -> Vec<CalendarInput> {
        let Ptr::Down(x, y) = ptr else {
            return Vec::new();
        };
        let cell = m.cell_for(f.width);
        let w = 7. * cell;
        let (_, _, step) = self.level.grid();
        if y < m.header_h {
            return match (x < m.header_h, x >= w - m.header_h) {
                (true, _) => vec![CalendarInput::Month(-step)],
                (_, true) => vec![CalendarInput::Month(step)],
                // The title zooms out: days to months to years.
                (false, false) => self
                    .level
                    .out()
                    .map(CalendarInput::Show)
                    .into_iter()
                    .collect(),
            };
        }
        let top = m.header_h + m.weekday_h;
        if y < top || x < 0. || x >= w {
            return Vec::new();
        }
        let (year, month0) = (self.shown.div_euclid(12), self.shown.rem_euclid(12));
        match self.level {
            Level::Days => {
                let k = ((y - top) / cell).floor() as i32 * 7 + (x / cell).floor() as i32;
                let Some(first) = date_at(self.shown, 1) else {
                    return Vec::new();
                };
                let day = k - i32::from(first.weekday().to_monday_zero_offset()) + 1;
                match date_at(self.shown, day) {
                    Some(d) if day >= 1 && d.month() == first.month() => {
                        vec![CalendarInput::Select(d)]
                    }
                    _ => Vec::new(),
                }
            }
            level @ (Level::Months | Level::Years) => {
                let cw = m.cell_w(f.width);
                let margin = (w - 4. * cw) / 2.;
                let ch = if level == Level::Months {
                    2. * cell
                } else {
                    cell
                };
                let (col, rowi) = (
                    ((x - margin) / cw).floor() as i32,
                    ((y - top) / ch).floor() as i32,
                );
                if !(0..4).contains(&col) {
                    return Vec::new();
                }
                let i = rowi * 4 + col;
                match level {
                    Level::Months if (0..12).contains(&i) => {
                        vec![CalendarInput::Jump(year * 12 + i, Level::Days)]
                    }
                    Level::Years if (0..PAGE_YEARS).contains(&i) => {
                        let (page, _) = page_of(year);
                        vec![CalendarInput::Jump(
                            (YEAR_ZERO + page * PAGE_YEARS + i) * 12 + month0,
                            Level::Months,
                        )]
                    }
                    _ => Vec::new(),
                }
            }
        }
    }

    fn key(&self, key: &str, shift: bool) -> Option<CalendarInput> {
        // Key → what it does, by grid. Page Up/Down moves a month (days), a year (months), 24 years (years); with
        // Shift a year (days), ten years (months), 24 years (years): React Aria's. Add a key with a row.
        let (_, _, step) = self.level.grid();
        let big = match self.level {
            Level::Days => 12,
            Level::Months => 120,
            Level::Years => 288,
        };
        Some(match (self.level, key, shift) {
            (Level::Days, "left", _) => CalendarInput::Step(-1),
            (Level::Days, "right", _) => CalendarInput::Step(1),
            (Level::Days, "up", _) => CalendarInput::Step(-7),
            (Level::Days, "down", _) => CalendarInput::Step(7),
            (Level::Months, "left", _) => CalendarInput::Month(-1),
            (Level::Months, "right", _) => CalendarInput::Month(1),
            (Level::Months, "up", _) => CalendarInput::Month(-4),
            (Level::Months, "down", _) => CalendarInput::Month(4),
            (Level::Years, "left", _) => CalendarInput::Month(-12),
            (Level::Years, "right", _) => CalendarInput::Month(12),
            (Level::Years, "up", _) => CalendarInput::Month(-48),
            (Level::Years, "down", _) => CalendarInput::Month(48),
            (_, "pageup", false) => CalendarInput::Month(-step),
            (_, "pagedown", false) => CalendarInput::Month(step),
            (_, "pageup", true) => CalendarInput::Month(-big),
            (_, "pagedown", true) => CalendarInput::Month(big),
            // Zoom out to the months or years; Enter zooms in on the cursor (Escape too).
            (_, "m", _) => CalendarInput::Show(Level::Months),
            (_, "y", _) => CalendarInput::Show(Level::Years),
            (level, "enter" | "escape", _) => CalendarInput::Show(level.into()?),
            _ => return None,
        })
    }

    fn resize(&self, _: &CalendarMetrics, _: f32) -> Option<CalendarInput> {
        None
    }

    fn rules(m: &CalendarMetrics, t: &CalendarTuning) -> Vec<Rule> {
        geometry(m, t).into_iter().map(|r| r.tol(0.5)).collect()
    }

    fn a11y(&self, m: &CalendarMetrics, width: f32) -> Vec<Node> {
        // Weekday letters stay visible; their spoken names are the full day names, a day's the full date.
        let cell = m.cell_for(width);
        let top = m.header_h + m.weekday_h;
        let node = |label: String, role, at, selected, disabled| Node {
            label,
            role,
            at,
            selected,
            disabled,
        };
        let mut nodes = vec![node(
            "Choose month and year".into(),
            AccessRole::Button,
            (m.header_h, 0., 7. * cell - 2. * m.header_h, m.header_h),
            false,
            false,
        )];
        let (year, month0) = (self.shown.div_euclid(12), self.shown.rem_euclid(12));
        match self.level {
            Level::Days => {
                nodes.extend(
                    [
                        "Monday",
                        "Tuesday",
                        "Wednesday",
                        "Thursday",
                        "Friday",
                        "Saturday",
                        "Sunday",
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        node(
                            (*name).into(),
                            AccessRole::ColumnHeader,
                            (i as f32 * cell, m.header_h, cell, m.weekday_h),
                            false,
                            false,
                        )
                    }),
                );
                nodes.extend(page_days(self.shown).into_iter().map(|(d, c, r)| {
                    node(
                        d.strftime("%A, %-d %B %Y").to_string(),
                        AccessRole::GridCell,
                        (c as f32 * cell, top + r as f32 * cell, cell, cell),
                        Some(d) == self.selected,
                        !self.selectable(d),
                    )
                }));
            }
            Level::Months => {
                let (cw, margin) = (m.cell_w(width), (7. * cell - 4. * m.cell_w(width)) / 2.);
                nodes.extend((0..12).map(|i| {
                    node(
                        format!("{} {year}", MONTHS[i as usize]),
                        AccessRole::GridCell,
                        (
                            margin + (i % 4) as f32 * cw,
                            top + (i / 4) as f32 * 2. * cell,
                            cw,
                            2. * cell,
                        ),
                        i == month0,
                        false,
                    )
                }));
            }
            Level::Years => {
                let (cw, margin) = (m.cell_w(width), (7. * cell - 4. * m.cell_w(width)) / 2.);
                let (page, _) = page_of(year);
                nodes.extend((0..PAGE_YEARS).map(|i| {
                    let y = YEAR_ZERO + page * PAGE_YEARS + i;
                    node(
                        y.to_string(),
                        AccessRole::GridCell,
                        (
                            margin + (i % 4) as f32 * cw,
                            top + (i / 4) as f32 * cell,
                            cw,
                            cell,
                        ),
                        y == year,
                        false,
                    )
                }));
            }
        }
        nodes
    }

    fn applies(&self, rule: &Rule) -> bool {
        // The indicator rows describe the day disc: they hold with the days shown and at rest.
        let on_days = self.level == Level::Days && self.lvl.x == 0.;
        match rule.when {
            When::Always => true,
            When::Rest | When::RestAtMin | When::RestAtMax => {
                !self.moving() && (on_days || !matches!(rule.part, "indicator" | "ring"))
            }
            When::Shown | When::Spec => false,
        }
    }

    fn value_text(&self) -> String {
        self.selected.map(|d| d.to_string()).unwrap_or_default()
    }
}
