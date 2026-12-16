// Ported from longbridge/gpui-kit crates/base/src/calendar.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the `item` slot, the public `CalendarItem` element and `CalendarItemState`'s builder (the theme draws
// every item), the test-support observation. Added: the look from the theme (day tones, touch-target hit area per
// day, header and picker items as `Button`s), the day keys as one table mirrored for right to left, grid / row /
// column header / grid cell semantics (selected, today, disabled, the month heading as the grid's name, the keyboard
// day as the active descendant), English default labels, `CalendarItemKind::Today`.

//! A calendar: month grids with day, month and year views, single or range selection, disabled dates, and the
//! WAI-ARIA date picker grid keys. See docs/widgets-calendar.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Refineable as _, Render, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, transparent_black,
};
use jiff::{
    civil::{self, Weekday},
    fmt::strtime::BrokenDownTime,
};
use parallax_motion::{Motion, Transition};

use crate::i18n;
use crate::part_draw::ring_style;
use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, ColorTokens, ControlSize, Customize,
    LayoutDirection, MotionTokens, State, StateStyle, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _, theme_text::Typeset as _,
};

/// A picked value: one, or a range's two ends, each unset until picked. A calendar picks [`Date`]s, a date picker
/// [`DateTime`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked<T> {
    /// One value, `None` until picked.
    Single(Option<T>),
    /// A range's start and end, each `None` until picked.
    Range(Option<T>, Option<T>),
}

/// A controlled calendar value.
pub type Date = Picked<civil::Date>;

/// The value of a [`DatePicker`](crate::DatePicker): the picked date or dates with their times of day (gpui-kit's
/// `DateTime`). Without a time granularity every time is the picker's default time, `00:00` unless set.
pub type DateTime = Picked<civil::DateTime>;

impl<T: std::fmt::Display> std::fmt::Display for Picked<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Single(Some(v)) => write!(f, "{v}"),
            Self::Single(None) | Self::Range(None, None) => write!(f, "nil"),
            Self::Range(Some(start), Some(end)) => write!(f, "{start} - {end}"),
            Self::Range(Some(start), None) => write!(f, "{start} - nil"),
            Self::Range(None, Some(end)) => write!(f, "nil - {end}"),
        }
    }
}

impl<T> From<T> for Picked<T> {
    fn from(value: T) -> Self {
        Self::Single(Some(value))
    }
}

impl<T> From<(T, T)> for Picked<T> {
    fn from((start, end): (T, T)) -> Self {
        Self::Range(Some(start), Some(end))
    }
}

impl<T: Copy + PartialOrd> Picked<T> {
    /// Whether anything is picked: the value, or a range's start.
    pub fn is_some(&self) -> bool {
        self.start().is_some()
    }
    /// Whether the value is picked, or both of a range's ends.
    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Single(Some(_)) | Self::Range(Some(_), Some(_)))
    }
    /// The single value, or a range's start.
    pub fn start(&self) -> Option<T> {
        match self {
            Self::Single(v) | Self::Range(v, _) => *v,
        }
    }
    /// A range's end; `None` for a single value.
    pub fn end(&self) -> Option<T> {
        match self {
            Self::Range(_, v) => *v,
            Self::Single(_) => None,
        }
    }
    /// Whether `value` is the picked value or one of a range's ends.
    pub fn is_active(&self, value: &T) -> bool {
        match self {
            Self::Single(v) => *v == Some(*value),
            Self::Range(a, b) => *a == Some(*value) || *b == Some(*value),
        }
    }
    /// Whether this picks one value rather than a range.
    pub fn is_single(&self) -> bool {
        matches!(self, Self::Single(_))
    }
    /// Whether `value` lies inside a complete range, ends included.
    pub fn is_in_range(&self, value: &T) -> bool {
        matches!(self, Self::Range(Some(a), Some(b)) if value >= a && value <= b)
    }
    /// Each picked value through `f`, the shape kept.
    pub fn map<U>(self, f: impl Fn(T) -> U) -> Picked<U> {
        match self {
            Self::Single(v) => Picked::Single(v.map(&f)),
            Self::Range(a, b) => Picked::Range(a.map(&f), b.map(&f)),
        }
    }
    /// The value in `format` (jiff's `strftime`), a range joined with ` - `; `None` until it is complete or when
    /// `format` doesn't fit the value.
    pub fn format(&self, format: &str) -> Option<SharedString>
    where
        T: Into<BrokenDownTime>,
    {
        let text = |v: T| Into::<BrokenDownTime>::into(v).to_string(format).ok();
        match *self {
            Self::Single(Some(v)) => text(v).map(Into::into),
            Self::Range(Some(a), Some(b)) => Some(format!("{} - {}", text(a)?, text(b)?).into()),
            Self::Single(None) | Self::Range(..) => None,
        }
    }
}

impl DateTime {
    /// The date part.
    pub fn date(&self) -> Date {
        self.map(|v| v.date())
    }
}

/// The dates before one day or after another, for [`Matcher::Interval`]; build with [`Matcher::interval`].
pub struct IntervalMatcher {
    before: Option<civil::Date>,
    after: Option<civil::Date>,
}
/// The dates from one day to another, for [`Matcher::Range`]; build with [`Matcher::range`].
pub struct RangeMatcher {
    from: Option<civil::Date>,
    to: Option<civil::Date>,
}
/// Which dates are disabled. A minimum and maximum date is `Matcher::interval(Some(min), Some(max))`.
pub enum Matcher {
    /// Weekdays, Sunday = 0.
    DayOfWeek(Vec<u32>),
    /// Before `before` or after `after`.
    Interval(IntervalMatcher),
    /// From `from` to `to`, inclusive.
    Range(RangeMatcher),
    /// The dates the function returns `true` for.
    Custom(Box<dyn Fn(&civil::Date) -> bool + Send + Sync>),
}
impl From<Vec<u32>> for Matcher {
    fn from(v: Vec<u32>) -> Self {
        Self::DayOfWeek(v)
    }
}
impl<F: Fn(&civil::Date) -> bool + Send + Sync + 'static> From<F> for Matcher {
    fn from(v: F) -> Self {
        Self::Custom(Box::new(v))
    }
}
impl Matcher {
    /// Matches dates before `before` or after `after`; `None` leaves that side open.
    pub fn interval(before: Option<civil::Date>, after: Option<civil::Date>) -> Self {
        Self::Interval(IntervalMatcher { before, after })
    }
    /// Matches dates from `from` to `to`, inclusive; `None` leaves that end open.
    pub fn range(from: Option<civil::Date>, to: Option<civil::Date>) -> Self {
        Self::Range(RangeMatcher { from, to })
    }
    /// Matches the dates `f` returns `true` for.
    pub fn custom<F: Fn(&civil::Date) -> bool + Send + Sync + 'static>(f: F) -> Self {
        Self::Custom(Box::new(f))
    }
    /// Whether the value holds a matched date: a range spans none (React Aria's `allowsNonContiguousRanges`
    /// default, false: a range across an unavailable day is invalid).
    pub fn is_match(&self, date: &Date) -> bool {
        match *date {
            Date::Single(Some(v)) => self.matched(&v),
            Date::Range(Some(a), Some(b)) => a
                .min(b)
                .series(jiff::Span::new().days(1))
                .take_while(|d| *d <= a.max(b))
                .any(|d| self.matched(&d)),
            Date::Single(None) | Date::Range(..) => false,
        }
    }
    /// Whether `date` is matched (disabled).
    pub fn matched(&self, date: &civil::Date) -> bool {
        match self {
            Self::DayOfWeek(days) => {
                days.contains(&(date.weekday().to_sunday_zero_offset() as u32))
            }
            Self::Interval(v) => {
                v.before.is_some_and(|x| date < &x) || v.after.is_some_and(|x| date > &x)
            }
            Self::Range(v) => {
                !v.from.is_some_and(|x| date < &x) && !v.to.is_some_and(|x| date > &x)
            }
            Self::Custom(f) => f(date),
        }
    }
}

/// What a calendar shows below its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarView {
    /// The month grids of days.
    Day,
    /// The twelve months of the shown year, to pick one.
    Month,
    /// A page of years, to pick one.
    Year,
}
impl CalendarView {
    /// Whether this is the day view.
    pub fn is_day(self) -> bool {
        self == Self::Day
    }
    /// Whether this is the month view.
    pub fn is_month(self) -> bool {
        self == Self::Month
    }
    /// Whether this is the year view.
    pub fn is_year(self) -> bool {
        self == Self::Year
    }
}

/// View → columns of its picker grid (the day view is month grids, not a picker). The gap is the theme's.
fn picker_grid_layout(view: CalendarView) -> Option<u16> {
    match view {
        CalendarView::Day => None,
        CalendarView::Month => Some(3),
        CalendarView::Year => Some(5),
    }
}

/// The first and last day a calendar shows, moves to and picks (Flutter's `firstDate` / `lastDate`, React Aria's
/// `minValue` / `maxValue`); either end may be open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateBounds {
    /// The first day; `None` for no first day.
    pub min: Option<civil::Date>,
    /// The last day; `None` for no last day.
    pub max: Option<civil::Date>,
}

impl DateBounds {
    /// Bounds from `min` to `max`, inclusive; `None` leaves that end open.
    pub fn new(min: Option<civil::Date>, max: Option<civil::Date>) -> Self {
        Self { min, max }
    }
    /// Whether `date` is inside the bounds, ends included.
    pub fn contains(&self, date: &civil::Date) -> bool {
        !self.min.is_some_and(|min| *date < min) && !self.max.is_some_and(|max| *date > max)
    }
    /// The nearest day inside the bounds.
    pub fn clamp(&self, date: civil::Date) -> civil::Date {
        match (self.min, self.max) {
            (Some(min), _) if date < min => min,
            (_, Some(max)) if date > max => max,
            _ => date,
        }
    }
}

/// Events emitted by [`CalendarState`].
#[non_exhaustive]
pub enum CalendarEvent {
    /// A complete value was picked: a day, or a range's second end.
    Selected(Date),
}

/// A calendar's value, shown month, view, bounds and disabled dates, and its keyboard day.
pub struct CalendarState {
    /// The calendar's single tab stop: arrows move inside it.
    pub focus_handle: FocusHandle,
    view: CalendarView,
    date: Date,
    current_year: i32,
    current_month: u8,
    /// The years the year view offers, end exclusive (gpui-base's `year_range`), before the bounds narrow them.
    year_range: (i32, i32),
    years: Vec<Vec<i32>>,
    year_page: i32,
    number_of_months: usize,
    disabled_matcher: Option<Rc<Matcher>>,
    bounds: DateBounds,
    /// Day the keyboard cursor sits on (single tab stop, ARIA grid style).
    focused_day: Option<civil::Date>,
    /// The month or year the keyboard sits on in the month and year views (the shown one until moved).
    picker_cursor: Option<i32>,
}

impl CalendarState {
    /// A single-date calendar with nothing picked, on today's month, offering years 50 either side of today's.
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = today();
        Self {
            // One tab stop for the whole grid (WAI-ARIA): Tab reaches it, arrows move inside.
            focus_handle: cx.focus_handle().tab_stop(true),
            view: CalendarView::Day,
            date: Date::Single(None),
            current_year: today.year().into(),
            current_month: today.month() as u8,
            year_range: (0, 0),
            years: vec![],
            year_page: 0,
            number_of_months: 1,
            disabled_matcher: None,
            bounds: DateBounds::default(),
            focused_day: None,
            picker_cursor: None,
        }
        .year_range((i32::from(today.year()) - 50, i32::from(today.year()) + 50))
    }
    /// Disables the dates `matcher` matches: they cannot be picked.
    pub fn disabled_matcher(mut self, matcher: impl Into<Matcher>) -> Self {
        self.disabled_matcher = Some(Rc::new(matcher.into()));
        self
    }
    /// Changes which dates are disabled.
    pub fn set_disabled_matcher(
        &mut self,
        matcher: impl Into<Matcher>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.disabled_matcher = Some(Rc::new(matcher.into()));
        cx.notify();
    }
    /// Disables the dates a shared `matcher` matches (`None`: none), without a redraw.
    pub fn set_disabled_matcher_shared(&mut self, matcher: Option<Rc<Matcher>>) {
        self.disabled_matcher = matcher;
    }
    /// The matcher of disabled dates, if any.
    pub fn disabled_matcher_ref(&self) -> Option<&Matcher> {
        self.disabled_matcher.as_deref()
    }
    /// Limits the calendar to `bounds`: days outside are disabled, the keyboard day stays inside, the previous and
    /// next buttons stop at the ends and the year view offers only the years inside.
    pub fn bounds(mut self, bounds: DateBounds) -> Self {
        self.apply_bounds(bounds);
        self
    }
    /// Changes the bounds, as [`bounds`](Self::bounds) sets them.
    pub fn set_bounds(&mut self, bounds: DateBounds, cx: &mut Context<Self>) {
        self.apply_bounds(bounds);
        cx.notify();
    }
    /// The first and last day the calendar allows.
    pub fn date_bounds(&self) -> DateBounds {
        self.bounds
    }
    fn apply_bounds(&mut self, bounds: DateBounds) {
        self.bounds = bounds;
        self.apply_year_range(self.year_range);
    }
    /// Whether `date` can be picked: inside the bounds and not matched by the disabled matcher.
    pub fn is_selectable(&self, date: &civil::Date) -> bool {
        !self.is_disabled(date)
    }
    fn is_disabled(&self, date: &civil::Date) -> bool {
        !self.bounds.contains(date)
            || self
                .disabled_matcher
                .as_ref()
                .is_some_and(|m| m.matched(date))
    }
    /// Sets the value and shows its month, unless it is out of bounds or disabled; does not emit an event.
    pub fn set_date(&mut self, date: impl Into<Date>, _: &mut Window, cx: &mut Context<Self>) {
        if self.apply_date(date.into()) {
            cx.notify();
        }
    }
    /// Sets the value and shows its month, unless the matcher disables it. Returns whether it was set.
    pub fn apply_date(&mut self, date: Date) -> bool {
        let out_of_bounds = [date.start(), date.end()]
            .into_iter()
            .flatten()
            .any(|d| !self.bounds.contains(&d));
        if out_of_bounds
            || self
                .disabled_matcher
                .as_ref()
                .is_some_and(|m| m.is_match(&date))
        {
            return false;
        }
        self.date = date;
        if let Some(v) = date.start() {
            self.current_month = v.month() as u8;
            self.current_year = v.year().into();
        }
        true
    }
    /// Picks `value`: the value for a single date, the next end for a range. Returns whether the value is complete.
    pub fn select_date(&mut self, value: civil::Date) -> bool {
        if self.is_disabled(&value) {
            return false;
        }
        let next = match self.date {
            Date::Single(_) => Date::Single(Some(value)),
            Date::Range(None, None) | Date::Range(None, Some(_)) => Date::Range(Some(value), None),
            Date::Range(Some(start), None) if value >= start => {
                Date::Range(Some(start), Some(value))
            }
            Date::Range(Some(_), None) | Date::Range(Some(_), Some(_)) => {
                Date::Range(Some(value), None)
            }
        };
        self.apply_date(next);
        self.date.is_complete()
    }
    /// Activates a day item and emits [`CalendarEvent::Selected`] once the
    /// controlled value is complete. This is the single pointer/keyboard
    /// activation path used by the calendar root.
    pub fn activate_date(&mut self, value: civil::Date, cx: &mut Context<Self>) -> bool {
        let complete = self.select_date(value);
        if complete {
            cx.emit(CalendarEvent::Selected(self.date()));
        }
        cx.notify();
        complete
    }
    /// The value: the picked day, or a range's ends.
    pub fn date(&self) -> Date {
        self.date
    }
    /// Shows `n` months side by side.
    pub fn set_number_of_months(&mut self, n: usize, _: &mut Window, cx: &mut Context<Self>) {
        if self.number_of_months != n {
            self.number_of_months = n;
            cx.notify();
        }
    }
    /// How many months show side by side.
    pub fn number_of_months(&self) -> usize {
        self.number_of_months
    }
    /// The years the year view offers, end exclusive (default: 50 either side of today's), narrowed by the bounds.
    pub fn year_range(mut self, range: (i32, i32)) -> Self {
        self.apply_year_range(range);
        self
    }
    /// Changes the years the year view offers, end exclusive.
    pub fn set_year_range(&mut self, range: (i32, i32), cx: &mut Context<Self>) {
        self.apply_year_range(range);
        cx.notify();
    }
    fn apply_year_range(&mut self, range: (i32, i32)) {
        self.year_range = range;
        let start = self
            .bounds
            .min
            .map_or(range.0, |min| range.0.max(min.year().into()));
        let end = self
            .bounds
            .max
            .map_or(range.1, |max| range.1.min(i32::from(max.year()) + 1));
        self.years = (start..end)
            .collect::<Vec<_>>()
            .chunks(20)
            .map(<[_]>::to_vec)
            .collect();
        self.show_year_page();
    }
    /// Pages the year view to the shown year, so it opens on it (Flutter's `_YearPicker` scrolls to it).
    fn show_year_page(&mut self) {
        self.year_page = self
            .years
            .iter()
            .position(|v| v.contains(&self.current_year))
            .unwrap_or(0) as i32;
    }
    /// The year and month (1 to 12) `offset` months after the first shown one.
    pub fn offset_year_month(&self, offset: usize) -> (i32, u32) {
        let n = self.current_month as i64 - 1 + offset as i64;
        (
            self.current_year + n.div_euclid(12) as i32,
            n.rem_euclid(12) as u32 + 1,
        )
    }
    /// The shown weeks, each starting on `first_day` (the [`Calendar::first_day_of_week`] it is drawn with).
    pub fn days(&self, first_day: Weekday) -> Vec<Vec<civil::Date>> {
        self.month_days(first_day).into_iter().flatten().collect()
    }
    /// Calendar weeks grouped by visible month, each starting on `first_day`. This preserves six-week
    /// months and is the preferred rendering API.
    pub fn month_days(&self, first_day: Weekday) -> Vec<Vec<Vec<civil::Date>>> {
        (0..self.number_of_months)
            .map(|n| {
                days_in_month(
                    self.current_year,
                    self.current_month as u32 + n as u32,
                    first_day,
                )
            })
            .collect()
    }
    /// The first day of the first shown month and the last day of the last one.
    fn shown_span(&self) -> Option<(civil::Date, civil::Date)> {
        let first = month_start(self.current_year, self.current_month as u32)?;
        let after = month_start(
            self.current_year,
            self.current_month as u32 + self.number_of_months.max(1) as u32,
        )?;
        Some((first, after.yesterday().ok()?))
    }
    /// Whether the previous month holds a day inside the bounds (Flutter's `_isDisplayingFirstMonth`).
    pub fn has_prev_month(&self) -> bool {
        match (self.bounds.min, self.shown_span()) {
            (Some(min), Some((first, _))) => min < first,
            _ => true,
        }
    }
    /// Whether the next month holds a day inside the bounds (Flutter's `_isDisplayingLastMonth`).
    pub fn has_next_month(&self) -> bool {
        match (self.bounds.max, self.shown_span()) {
            (Some(max), Some((_, last))) => max > last,
            _ => true,
        }
    }
    /// Whether the year view has an earlier page of years.
    pub fn has_prev_year_page(&self) -> bool {
        self.year_page > 0
    }
    /// Whether the year view has a later page of years.
    pub fn has_next_year_page(&self) -> bool {
        self.year_page < self.years.len() as i32 - 1
    }
    /// Shows the earlier page of years; returns `false` (and stays) on the first page.
    pub fn prev_year_page(&mut self) -> bool {
        if !self.has_prev_year_page() {
            false
        } else {
            self.year_page -= 1;
            true
        }
    }
    /// Shows the later page of years; returns `false` (and stays) on the last page.
    pub fn next_year_page(&mut self) -> bool {
        if !self.has_next_year_page() {
            false
        } else {
            self.year_page += 1;
            true
        }
    }
    /// Shows the previous month; returns `false` (and stays) when the bounds end there.
    pub fn prev_month(&mut self) -> bool {
        if !self.has_prev_month() {
            return false;
        }
        if self.current_month == 1 {
            self.current_year -= 1;
            self.current_month = 12;
        } else {
            self.current_month -= 1;
        }
        true
    }
    /// Shows the next month; returns `false` (and stays) when the bounds end there.
    pub fn next_month(&mut self) -> bool {
        if !self.has_next_month() {
            return false;
        }
        if self.current_month == 12 {
            self.current_year += 1;
            self.current_month = 1;
        } else {
            self.current_month += 1;
        }
        true
    }
    /// The view shown: days, months or years.
    pub fn view(&self) -> CalendarView {
        self.view
    }
    /// Switches the view; the year view opens on the page holding the shown year.
    pub fn set_view(&mut self, view: CalendarView) {
        if view.is_year() {
            self.show_year_page();
        }
        self.picker_cursor = None;
        self.view = view;
    }
    /// The month (1 to 12) or year the keyboard sits on in the month or year view.
    pub fn picker_cursor(&self) -> i32 {
        self.picker_cursor.unwrap_or(match self.view {
            CalendarView::Year => self.current_year,
            CalendarView::Month | CalendarView::Day => self.current_month.into(),
        })
    }
    /// The year of the first shown month.
    pub fn current_year(&self) -> i32 {
        self.current_year
    }
    /// The first shown month, 1 to 12.
    pub fn current_month(&self) -> u8 {
        self.current_month
    }
    /// Today's date on the system clock, read on each call so that a
    /// state kept open across midnight marks the new day.
    pub fn today(&self) -> civil::Date {
        today()
    }
    /// The years on the year view's current page (up to 20).
    pub fn years_on_page(&self) -> &[i32] {
        self.years
            .get(self.year_page as usize)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    /// Whether month `month` of the shown year holds a day inside the bounds (the month view disables the others).
    pub fn is_month_selectable(&self, month: u8) -> bool {
        self.is_month_selectable_in(self.current_year, month)
    }

    /// Whether month `month` of `year` holds a day inside the bounds.
    fn is_month_selectable_in(&self, year: i32, month: u8) -> bool {
        let first = month_start(year, month as u32);
        let last = month_start(year, month as u32 + 1).and_then(|d| d.yesterday().ok());
        match (first, last) {
            (Some(first), Some(last)) => {
                !self.bounds.min.is_some_and(|min| last < min)
                    && !self.bounds.max.is_some_and(|max| first > max)
            }
            _ => false,
        }
    }
    /// Shows `month` (1 to 12) of the shown year and goes back to the day view, the keyboard day kept on its day
    /// of the month.
    pub fn select_month(&mut self, month: u8) {
        let day = self.keyboard_day();
        self.current_month = month;
        self.keep_keyboard_day(day);
    }
    /// Shows the shown month of `year` and goes back to the day view, the keyboard day kept on its day of the
    /// month.
    pub fn select_year(&mut self, year: i32) {
        let day = self.keyboard_day();
        self.current_year = year;
        self.keep_keyboard_day(day);
    }
    /// Back to the day view on the shown month, the keyboard day on `day`'s day of the month there (clamped to the
    /// month's last day and the bounds), as a PageUp/PageDown move keeps it.
    fn keep_keyboard_day(&mut self, day: civil::Date) {
        self.view = CalendarView::Day;
        self.focused_day = month_start(self.current_year, self.current_month as u32)
            .map(|first| {
                let last = first.days_in_month();
                first
                    .with()
                    .day(day.day().min(last))
                    .build()
                    .unwrap_or(first)
            })
            .map(|d| self.bounds.clamp(d));
    }
    /// Puts `date` back as the value without checks: a date picker's committed value, which passed them already.
    pub(crate) fn set_draft(&mut self, date: Date) {
        self.date = date;
    }
    /// Back to the day view at the value's month, the keyboard day on the value: what a date picker does on opening.
    pub(crate) fn reset_cursor(&mut self) {
        self.view = CalendarView::Day;
        self.focused_day = None;
        let shown = self
            .date
            .start()
            .unwrap_or_else(|| self.bounds.clamp(today()));
        self.current_month = shown.month() as u8;
        self.current_year = shown.year().into();
    }
}

/// Today in the system time zone (on the web, the browser's: jiff's `js` feature).
pub(crate) fn today() -> civil::Date {
    jiff::ZonedDateTime::now().date()
}

/// What a day-view key does to the keyboard day (WAI-ARIA APG date picker dialog, grid keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyMove {
    /// Along the week row in reading order (+1 = the next day): mirrored on screen for right to left.
    Across(i64),
    /// By days regardless of direction (a week up or down).
    Days(i64),
    /// To the first or last day of the keyboard day's week, by the calendar's first day of the week.
    WeekStart,
    WeekEnd,
    /// By months, keeping the day of the month (clamped to the target month's last day).
    Months(i32),
    /// Selects the keyboard day.
    Activate,
}

/// Day-view keys: (key, shift: `None` = either) → move. Add a key with a row.
const DAY_KEYS: [(&str, Option<bool>, KeyMove); 12] = [
    ("left", None, KeyMove::Across(-1)),
    ("right", None, KeyMove::Across(1)),
    ("up", None, KeyMove::Days(-7)),
    ("down", None, KeyMove::Days(7)),
    ("home", None, KeyMove::WeekStart),
    ("end", None, KeyMove::WeekEnd),
    ("pageup", Some(false), KeyMove::Months(-1)),
    ("pagedown", Some(false), KeyMove::Months(1)),
    ("pageup", Some(true), KeyMove::Months(-12)),
    ("pagedown", Some(true), KeyMove::Months(12)),
    ("enter", None, KeyMove::Activate),
    ("space", None, KeyMove::Activate),
];

fn key_move(key: &str, shift: bool) -> Option<KeyMove> {
    DAY_KEYS
        .iter()
        .find(|(k, s, _)| *k == key && s.is_none_or(|s| s == shift))
        .map(|(_, _, mv)| *mv)
}

/// The day `mv` moves `day` to, or `None` past the ends of jiff's range (and for `Activate`, which moves nothing).
fn moved_day(
    day: civil::Date,
    mv: KeyMove,
    first_day: Weekday,
    direction: LayoutDirection,
) -> Option<civil::Date> {
    let days = |n: i64| day.checked_add(jiff::Span::new().days(n)).ok();
    let into_week = (day.weekday().to_sunday_zero_offset() as i64
        - first_day.to_sunday_zero_offset() as i64)
        .rem_euclid(7);
    match mv {
        KeyMove::Across(n) if direction.is_rtl() => days(-n),
        KeyMove::Across(n) | KeyMove::Days(n) => days(n),
        KeyMove::WeekStart => days(-into_week),
        KeyMove::WeekEnd => days(6 - into_week),
        KeyMove::Months(n) => day.checked_add(jiff::Span::new().months(n)).ok(),
        KeyMove::Activate => None,
    }
}

impl CalendarState {
    /// The day the keyboard acts on: the moved-to day, else the selected
    /// day, else today, else the first of the visible month.
    pub(crate) fn keyboard_day(&self) -> civil::Date {
        let first = civil::Date::new(self.current_year as i16, self.current_month as i8, 1)
            .unwrap_or_else(|_| self.today());
        let day = self
            .focused_day
            .or(self.date.start())
            .or_else(|| Some(self.today()))
            .filter(|d| self.is_visible(d))
            .unwrap_or(first);
        // Inside the bounds when the shown months allow it (a month cut by `min` starts on `min`).
        Some(self.bounds.clamp(day))
            .filter(|d| self.is_visible(d))
            .unwrap_or(day)
    }

    /// Whether `day` falls in one of the shown months.
    fn is_visible(&self, day: &civil::Date) -> bool {
        let n = (day.year() as i32 - self.current_year) * 12 + day.month() as i32
            - self.current_month as i32;
        n >= 0 && (n as usize) < self.number_of_months.max(1)
    }

    /// Moves the keyboard day and pages the view so it stays visible.
    fn focus_day(&mut self, day: civil::Date) {
        self.focused_day = Some(day);
        if !self.is_visible(&day) {
            self.current_year = day.year().into();
            self.current_month = day.month() as u8;
        }
    }

    /// Handles the WAI-ARIA date picker keys: the grid keys in the day view, the same table as grid moves in the
    /// month and year views. Returns whether the key was consumed.
    fn handle_key(
        &mut self,
        key: &str,
        shift: bool,
        first_day: Weekday,
        direction: LayoutDirection,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(mv) = key_move(key, shift) else {
            return false;
        };
        if let Some(columns) = picker_grid_layout(self.view) {
            self.picker_key(mv, i32::from(columns), direction);
            cx.notify();
            return true;
        }
        let day = self.keyboard_day();
        if mv == KeyMove::Activate {
            self.focused_day = Some(day);
            self.activate_date(day, cx);
            return true;
        }
        // The keyboard day stays inside the bounds (React Aria constrains focus to `minValue` / `maxValue`).
        let Some(target) = moved_day(day, mv, first_day, direction).map(|d| self.bounds.clamp(d))
        else {
            return false;
        };
        self.focus_day(target);
        cx.notify();
        true
    }
}

impl CalendarState {
    /// A key in the month or year view: arrows move the cursor across and down the grid (mirrored in right to
    /// left), Home/End to its row's ends, PageUp/PageDown by a year (month view) or a page of years, Enter or Space
    /// picks it. The cursor stays on a month inside the bounds and on the offered years, paging to follow.
    fn picker_key(&mut self, mv: KeyMove, columns: i32, direction: LayoutDirection) {
        let cursor = self.picker_cursor();
        let (first, last, page_first) = match self.view {
            CalendarView::Year => {
                let all = self.years.iter().flatten();
                let first = all.clone().next().copied().unwrap_or(cursor);
                let last = all.last().copied().unwrap_or(cursor);
                let page_first = self.years_on_page().first().copied().unwrap_or(first);
                (first, last, page_first)
            }
            CalendarView::Month | CalendarView::Day => (1, 12, 1),
        };
        let row_start = page_first + (cursor - page_first).div_euclid(columns) * columns;
        let target = match mv {
            KeyMove::Activate => {
                let cursor = cursor.clamp(first, last);
                match self.view {
                    CalendarView::Year => self.select_year(cursor),
                    CalendarView::Month | CalendarView::Day => {
                        if self.is_month_selectable(cursor as u8) {
                            self.select_month(cursor as u8)
                        }
                    }
                }
                return;
            }
            KeyMove::Across(n) if direction.is_rtl() => cursor - n as i32,
            KeyMove::Across(n) => cursor + n as i32,
            KeyMove::Days(n) => cursor + n.signum() as i32 * columns,
            KeyMove::WeekStart => row_start,
            KeyMove::WeekEnd => row_start + columns - 1,
            KeyMove::Months(n) if self.view.is_year() => cursor + n.signum() * 20,
            KeyMove::Months(n) => {
                // The month view shows one year: PageUp/PageDown show the previous or next offered year that has a
                // selectable month, never leaving the bounds (arrows clamp the same way).
                let next = if n > 0 {
                    self.years
                        .iter()
                        .flatten()
                        .copied()
                        .filter(|year| *year > self.current_year)
                        .min()
                } else if n < 0 {
                    self.years
                        .iter()
                        .flatten()
                        .copied()
                        .filter(|year| *year < self.current_year)
                        .max()
                } else {
                    None
                };
                if let Some(year) = next
                    && (1..=12).any(|month| self.is_month_selectable_in(year, month))
                {
                    self.current_year = year;
                }
                return;
            }
        }
        .clamp(first, last);
        if self.view.is_month() && !self.is_month_selectable(target as u8) {
            return;
        }
        self.picker_cursor = Some(target);
        if self.view.is_year() {
            self.year_page = self
                .years
                .iter()
                .position(|page| page.contains(&target))
                .unwrap_or(0) as i32;
        }
    }

    /// Escape in the month or year view goes back to the day view; in the day view it is the picker's (closing it).
    fn back(&mut self, _: &Back, _: &mut Window, cx: &mut Context<Self>) {
        if self.view.is_day() {
            cx.propagate();
        } else {
            self.set_view(CalendarView::Day);
            cx.notify();
        }
    }
}

gpui::actions!(
    calendar,
    [
        /// Escape: from the month or year view back to the day view; in the day view it goes on to the popover or
        /// sheet holding the calendar, which closes.
        Back
    ]
);

/// The calendar's bound keys: Escape steps back to the day view before a popover or sheet closes. A row per key.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([gpui::KeyBinding::new("escape", Back, Some("Calendar"))]);
}

impl Focusable for CalendarState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<CalendarEvent> for CalendarState {}
impl Render for CalendarState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

/// The semantic kind of a calendar control rendered by [`Calendar`]: what [`Calendar::label`] is asked to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarItemKind {
    /// The previous month (day view) or page of years: its accessible name.
    Previous,
    /// The month heading / month view toggle; value = month, 1 to 12.
    MonthToggle,
    /// The year view toggle; value = year.
    YearToggle,
    /// The next month or page of years: its accessible name.
    Next,
    /// A column header; value = weekday, Sunday = 0.
    Weekday,
    /// A day cell's text; value = day of the month.
    Day,
    /// A month in the month view; value = month, 1 to 12.
    Month,
    /// A year in the year view; value = year.
    Year,
    /// How screen readers describe today's cell; value unused.
    Today,
}

/// One item's state: which [`DayTone`] a day cell takes.
#[derive(Clone, Copy, Debug)]
struct CalendarItemState {
    active: bool,
    in_range: bool,
    /// Outside the shown month, or disabled.
    muted: bool,
    today: bool,
}

/// How a day cell looks, by priority: a picked end, inside a range, today, outside the month or disabled, plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DayTone {
    Active,
    InRange,
    Today,
    Muted,
    Plain,
}

impl CalendarItemState {
    fn tone(self) -> DayTone {
        match self {
            Self { active: true, .. } => DayTone::Active,
            Self { in_range: true, .. } => DayTone::InRange,
            Self { muted: true, .. } => DayTone::Muted,
            Self { today: true, .. } => DayTone::Today,
            Self { .. } => DayTone::Plain,
        }
    }
}

impl DayTone {
    /// Tone → (background, text) colour roles. Add a tone with a row.
    fn colors(self, c: &ColorTokens) -> (Hsla, Hsla) {
        match self {
            DayTone::Active => (c.primary, c.primary_foreground),
            DayTone::InRange => (c.accent, c.accent_foreground),
            DayTone::Today => (c.secondary, c.secondary_foreground),
            DayTone::Muted => (transparent_black(), c.muted_foreground),
            DayTone::Plain => (transparent_black(), c.foreground),
        }
    }
}

type Labeler = Rc<dyn Fn(CalendarItemKind, i32) -> SharedString>;
type DayNamer = Rc<dyn Fn(civil::Date) -> SharedString>;

/// English month names, January first: the default labels ([`Calendar::label`] replaces them).
const MONTH_NAMES: [&str; 12] = [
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

/// English weekday abbreviations, Sunday first.
const WEEKDAY_NAMES: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

/// English weekday names, Sunday first: the default day names.
const WEEKDAY_FULL_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// A day cell's default accessible name, in English: "Wednesday, 2 December 2026" (Flutter's `formatFullDate`,
/// React Aria's full date cell name). An app names days in another language with [`Calendar::day_name`].
fn english_day_name(date: civil::Date) -> SharedString {
    let weekday = WEEKDAY_FULL_NAMES[date.weekday().to_sunday_zero_offset() as usize];
    let month = MONTH_NAMES[date.month() as usize - 1];
    format!("{weekday}, {} {month} {}", date.day(), date.year()).into()
}

/// The default labels, in English. An app shows another language with [`Calendar::label`].
fn english_label(kind: CalendarItemKind, value: i32) -> SharedString {
    let name = |names: &[&'static str], index: i32| {
        usize::try_from(index)
            .ok()
            .and_then(|i| names.get(i))
            .map_or_else(|| value.to_string().into(), |name| (*name).into())
    };
    match kind {
        CalendarItemKind::Previous => "Previous".into(),
        CalendarItemKind::Next => "Next".into(),
        CalendarItemKind::Today => "Today".into(),
        CalendarItemKind::MonthToggle | CalendarItemKind::Month => name(&MONTH_NAMES, value - 1),
        CalendarItemKind::Weekday => name(&WEEKDAY_NAMES, value),
        CalendarItemKind::YearToggle | CalendarItemKind::Year | CalendarItemKind::Day => {
            value.to_string().into()
        }
    }
}

/// The default day cell name in the app's language: English's ([`english_day_name`]) or the language's own full date.
fn default_day_name(date: civil::Date) -> SharedString {
    if i18n::is_english() {
        english_day_name(date)
    } else {
        i18n::date(date, i18n::DateStyle::Full).into()
    }
}

/// The default labels in the app's language: English's ([`english_label`]), or the widgets' text and the language's
/// month and weekday names.
fn default_label(kind: CalendarItemKind, value: i32) -> SharedString {
    if i18n::is_english() {
        return english_label(kind, value);
    }
    let index = |value: i32, count: i32| {
        i8::try_from(value)
            .ok()
            .filter(|v| (0..count).contains(&i32::from(*v)))
    };
    match kind {
        CalendarItemKind::Previous => i18n::text(i18n::Text::Previous).into(),
        CalendarItemKind::Next => i18n::text(i18n::Text::Next).into(),
        CalendarItemKind::Today => i18n::text(i18n::Text::Today).into(),
        CalendarItemKind::MonthToggle | CalendarItemKind::Month => index(value - 1, 12)
            .map_or_else(
                || value.to_string(),
                |m| i18n::month_name(m + 1, i18n::Width::Long),
            )
            .into(),
        CalendarItemKind::Weekday => index(value, 7)
            .map_or_else(
                || value.to_string(),
                |d| i18n::weekday_name(d, i18n::Width::Short),
            )
            .into(),
        CalendarItemKind::YearToggle | CalendarItemKind::Year | CalendarItemKind::Day => {
            value.to_string().into()
        }
    }
}

/// The previous and next chevrons, by direction: in right to left the previous month sits on the right.
fn chevrons(direction: LayoutDirection) -> (&'static str, &'static str) {
    match direction {
        LayoutDirection::Ltr => ("‹", "›"),
        LayoutDirection::Rtl => ("›", "‹"),
    }
}

/// The group a day cell's visible box reads its hover from.
const DAY_GROUP: &str = "parallax-calendar-day";

/// A calendar's pieces, for [`Calendar::part`] and [`Calendar::part_state`] (docs/widgets-styling.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarPart {
    /// The header row: previous, the month and year toggles (or the shown months' names), next.
    Header,
    /// The previous and next buttons' visible box (a ghost `Button`'s surface; `Disabled` at the bounds).
    NavButton,
    /// The month and year toggles' visible box (`Selected` while their view shows).
    ViewToggle,
    /// A weekday column header.
    Weekday,
    /// One shown month's grid.
    Grid,
    /// Every day cell's visible box. States: `Selected` (a picked day or range end), `Hovered`, `FocusVisible` (the
    /// keyboard day while the calendar has focus), `Disabled` (outside the bounds or matched).
    Day,
    /// Today's box, over `Day`.
    Today,
    /// A day inside a picked range, over `Day`.
    RangeDay,
    /// A day of a neighbouring month shown to fill a week, over `Day`.
    OutsideDay,
    /// A month or year in the month and year views (`Selected`: the shown one; `Disabled`: outside the bounds).
    PickerItem,
}

/// The transitions a calendar runs; defaults from `theme.motion`. Change them with [`Calendar::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct CalendarMotion {
    /// A new page fading in: another month, page of years, or view (`theme.motion.open`).
    pub page: Transition,
}

impl CalendarMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            page: motion.open.clone(),
        }
    }

    /// A new page fading in.
    pub fn page(mut self, transition: impl Into<Transition>) -> Self {
        self.page = transition.into();
        self
    }
}

/// What a day cell shows, for [`Calendar::day`]'s slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DayCell {
    /// The day.
    pub date: civil::Date,
    /// A picked day, or a picked range's end.
    pub selected: bool,
    /// Inside a picked range.
    pub in_range: bool,
    /// Today's date.
    pub today: bool,
    /// In a neighbouring month, shown to fill a week.
    pub outside: bool,
    /// Outside the bounds or matched by the disabled matcher: it cannot be picked.
    pub disabled: bool,
    /// The keyboard day while the calendar has focus.
    pub keyboard: bool,
}

type DaySlot = Rc<dyn Fn(DayCell, &mut Window, &mut App) -> AnyElement>;

/// Which page a calendar shows: a change fades the new one in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Page {
    year: i32,
    month: u8,
    year_page: i32,
    view: CalendarView,
}

/// Per-calendar state kept across frames: the shown page and its fade.
struct PageFade {
    page: Page,
    opacity: Motion<f32>,
}

/// A calendar: header (previous, month and year toggles, next), then month grids, a month picker or a year picker.
///
/// The calendar is one tab stop. In the day view the WAI-ARIA date picker grid keys move the keyboard day
/// (arrows by day and week, Home/End to the week's ends, PageUp/PageDown by month, with Shift by year) and Enter or
/// Space select it. Clicks and taps select a day; every day's hit area is at least the theme's touch-target minimum.
/// Every look comes from the theme.
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    state: Entity<CalendarState>,
    number_of_months: usize,
    first_day_of_week: Weekday,
    style: StyleRefinement,
    label: Labeler,
    day_name: DayNamer,
    accessibility_id: Option<SharedString>,
    parts: StyleSheet<CalendarPart>,
    motion: Option<Customize<CalendarMotion>>,
    day: Option<DaySlot>,
}

impl Calendar {
    /// A calendar showing `state`, one month, weeks starting on Sunday, English labels; `id` keys its element.
    pub fn new(id: impl Into<ElementId>, state: &Entity<CalendarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            number_of_months: 1,
            first_day_of_week: Weekday::Sunday,
            style: StyleRefinement::default(),
            label: Rc::new(default_label),
            day_name: Rc::new(default_day_name),
            accessibility_id: None,
            parts: StyleSheet::default(),
            motion: None,
            day: None,
        }
    }
    /// Styles a part in every state (docs/widgets-styling.md).
    pub fn part(
        mut self,
        part: CalendarPart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }
    /// Styles a part while the calendar or the item is in `state`.
    pub fn part_state(
        mut self,
        part: CalendarPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }
    /// Changes the calendar's transitions.
    pub fn motion(mut self, build: impl Fn(CalendarMotion) -> CalendarMotion + 'static) -> Self {
        self.motion = Some(Rc::new(build));
        self
    }
    /// Draws each day cell's content (the day's number until set): a slot for marks, prices, events. The cell keeps
    /// its hit area, keys, name and tone; the slot fills its visible box.
    pub fn day(
        mut self,
        render: impl Fn(DayCell, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.day = Some(Rc::new(render));
        self
    }
    /// Draws the calendar with `count` months side by side (at least 1).
    pub fn number_of_months(mut self, count: usize) -> Self {
        self.number_of_months = count.max(1);
        self
    }
    /// The column the weeks start in (Sunday until set); Home and End follow it.
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }
    /// Names the calendar's accessibility nodes for tests and automation: the root `id`, then `id-prev`,
    /// `id-next`, `id-month`, `id-year`, `id-grid-<n>` (the n-th shown month), `id-<date>` (a day of a shown month),
    /// `id-month-<m>` and `id-year-<y>` (the pickers).
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
    /// Names each item (month and weekday names, the previous/next and today names): the calendar's locale.
    pub fn label(
        mut self,
        label: impl Fn(CalendarItemKind, i32) -> SharedString + 'static,
    ) -> Self {
        self.label = Rc::new(label);
        self
    }
    /// Names each day cell for screen readers, "Wednesday, 2 December 2026" in English until set: the calendar's
    /// locale for full dates. A day's name carries its weekday, month and year, so moving into another month by
    /// keyboard announces it.
    pub fn day_name(mut self, name: impl Fn(civil::Date) -> SharedString + 'static) -> Self {
        self.day_name = Rc::new(name);
        self
    }
}

impl Styled for Calendar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Lays children out in a row in reading order.
fn row(direction: LayoutDirection) -> gpui::Div {
    match direction {
        LayoutDirection::Ltr => div().flex().flex_row(),
        LayoutDirection::Rtl => div().flex().flex_row_reverse(),
    }
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.number_of_months;
        self.state
            .update(cx, |s, cx| s.set_number_of_months(count, window, cx));
        let direction = LayoutDirection::global(cx);
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let ring_look = ring_style(theme, false);
        let metrics = size.control(ControlSize::Medium);
        let (body, label_text, scale) = (theme.text.body, theme.text.label, cx.text_scale_factor());
        let label = self.label.clone();
        let motion = CalendarMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let reduce_motion = theme.motion.reduce_motion;
        let parts = &theme.styles.calendar.then(&self.parts);
        let a11y_id = self.accessibility_id.clone();
        let sub_id = |suffix: &dyn std::fmt::Display| -> Option<SharedString> {
            a11y_id.as_ref().map(|id| format!("{id}-{suffix}").into())
        };
        let state = self.state.read(cx);
        let view = state.view();
        let page = Page {
            year: state.current_year(),
            month: state.current_month(),
            year_page: state.year_page,
            view,
        };
        let (prev_glyph, next_glyph) = chevrons(direction);

        let pager = |id: &'static str, kind, glyph: &'static str, disabled: bool| {
            let entity = self.state.clone();
            Button::new(id)
                .parts(parts.forward(CalendarPart::NavButton, ButtonPart::Surface))
                .debug_selector(move || id.to_string())
                .when_some(sub_id(&id.trim_start_matches("calendar-")), |this, id| {
                    this.accessibility_id(id)
                })
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(label(kind, 0))
                .disabled(disabled)
                .child(glyph)
                .on_click(move |_, _, cx| {
                    entity.update(cx, |s, cx| {
                        _ = match (s.view(), kind) {
                            (CalendarView::Day, CalendarItemKind::Previous) => s.prev_month(),
                            (CalendarView::Day, _) => s.next_month(),
                            (_, CalendarItemKind::Previous) => s.prev_year_page(),
                            (_, _) => s.next_year_page(),
                        };
                        cx.notify();
                    })
                })
        };
        let mut header = row(direction)
            .items_center()
            .justify_between()
            .gap(metrics.gap)
            .child(pager(
                "calendar-prev",
                CalendarItemKind::Previous,
                prev_glyph,
                match view {
                    CalendarView::Day => !state.has_prev_month(),
                    CalendarView::Month => true,
                    CalendarView::Year => !state.has_prev_year_page(),
                },
            ));
        if count == 1 {
            let (month, year) = (state.current_month() as i32, state.current_year());
            for (kind, value, toggles_to, suffix) in [
                (
                    CalendarItemKind::MonthToggle,
                    month,
                    CalendarView::Month,
                    "month",
                ),
                (
                    CalendarItemKind::YearToggle,
                    year,
                    CalendarView::Year,
                    "year",
                ),
            ] {
                let entity = self.state.clone();
                let focus = state.focus_handle.clone();
                header = header.child(
                    Button::new(ElementId::Name(format!("calendar-{kind:?}").into()))
                        .parts(parts.forward(CalendarPart::ViewToggle, ButtonPart::Surface))
                        .debug_selector(move || format!("calendar-{kind:?}"))
                        .when_some(sub_id(&suffix), |this, id| this.accessibility_id(id))
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .selected(view == toggles_to)
                        .accessibility_label(label(kind, value))
                        .child(label(kind, value))
                        .on_click(move |_, window, cx| {
                            entity.update(cx, |s, cx| {
                                let next = if s.view() == toggles_to {
                                    CalendarView::Day
                                } else {
                                    toggles_to
                                };
                                s.set_view(next);
                                cx.notify();
                            });
                            // Into the grid, so the arrow keys move in the view just opened (APG).
                            focus.focus(window, cx);
                        }),
                );
            }
        } else {
            for offset in 0..count {
                let (y, m) = state.offset_year_month(offset);
                header = header.child(div().typeset(body, scale).child(format!(
                    "{} {y}",
                    label(CalendarItemKind::MonthToggle, m as i32)
                )));
            }
        }
        let header = header
            .child(pager(
                "calendar-next",
                CalendarItemKind::Next,
                next_glyph,
                match view {
                    CalendarView::Day => !state.has_next_month(),
                    CalendarView::Month => true,
                    CalendarView::Year => !state.has_next_year_page(),
                },
            ))
            .refine_style(&parts.resolve(CalendarPart::Header, &[]));

        // The cursor claims the active descendant only while the calendar itself has focus: GPUI honours a claim
        // under any focused ancestor, so a group around this calendar and a time field would get two in one frame.
        let focused = self.state.read(cx).focus_handle.is_focused(window);
        let body = match picker_grid_layout(view) {
            None => {
                let calendar = self.state.clone();
                let today = calendar.read(cx).today();
                let cursor = calendar.read(cx).keyboard_day();
                let mut months = row(direction).justify_around().gap(size.overlay_padding);
                for offset in 0..count {
                    let (year, month) = calendar.read(cx).offset_year_month(offset);
                    let mut weekdays = row(direction).id("weekdays").role(Role::Row);
                    for column in 0..7 {
                        let weekday =
                            (column + self.first_day_of_week.to_sunday_zero_offset() as i32) % 7;
                        weekdays = weekdays.child(
                            div()
                                .id(column as usize)
                                .role(Role::ColumnHeader)
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(size.min_touch_target)
                                .min_w(px(0.))
                                .typeset(body, scale)
                                .text_color(colors.muted_foreground)
                                .child(label(CalendarItemKind::Weekday, weekday))
                                .refine_style(&parts.resolve(CalendarPart::Weekday, &[])),
                        );
                    }
                    let heading: SharedString = format!(
                        "{} {year}",
                        label(CalendarItemKind::MonthToggle, month as i32)
                    )
                    .into();
                    let mut grid = div()
                        .id(offset)
                        .when_some(sub_id(&format!("grid-{offset}")), |this, id| {
                            this.accessibility_id(id)
                        })
                        .role(Role::Grid)
                        .aria_label(heading)
                        .flex()
                        .flex_col()
                        // Columns share the grid's width (Flutter's `_DayPickerGridDelegate`, tile = width / 7): a
                        // touch target each where there is room, narrower in a tighter card. Never wider than its
                        // container, so a month fits a 320 px card.
                        .min_w(px(0.))
                        .child(weekdays)
                        .refine_style(&parts.resolve(CalendarPart::Grid, &[]));
                    for (week_index, week) in days_in_month(year, month, self.first_day_of_week)
                        .into_iter()
                        .enumerate()
                    {
                        let mut week_row = row(direction).id(week_index).role(Role::Row);
                        for date in week {
                            let disabled = calendar.read(cx).is_disabled(&date);
                            let item = CalendarItemState {
                                active: calendar.read(cx).date().is_active(&date),
                                in_range: calendar.read(cx).date().is_in_range(&date),
                                muted: date.month() as u32 != month || disabled,
                                today: date == today,
                            };
                            let is_cursor = date == cursor && date.month() as u32 == month;
                            let (bg, fg) = item.tone().colors(&colors);
                            let entity = self.state.clone();
                            let cell = DayCell {
                                date,
                                selected: item.active,
                                in_range: item.in_range,
                                today: item.today,
                                outside: date.month() as u32 != month,
                                disabled,
                                keyboard: is_cursor && focused,
                            };
                            let states: Vec<State> = [
                                cell.selected.then_some(State::Selected),
                                cell.keyboard.then_some(State::FocusVisible),
                                disabled.then_some(State::Disabled),
                            ]
                            .into_iter()
                            .flatten()
                            .collect();
                            // `Day`, then the parts a day is also: today, inside a range, outside the month.
                            let overlays = [
                                (true, CalendarPart::Day),
                                (cell.today, CalendarPart::Today),
                                (cell.in_range, CalendarPart::RangeDay),
                                (cell.outside, CalendarPart::OutsideDay),
                            ];
                            let hovered = parts.state_style(CalendarPart::Day, State::Hovered);
                            let content = match &self.day {
                                Some(slot) => slot(cell, window, cx),
                                None => label(CalendarItemKind::Day, date.day() as i32)
                                    .into_any_element(),
                            };
                            let visible = div()
                                .debug_selector(|| format!("calendar-day-box-{date}"))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(metrics.height)
                                // Its own size in a narrower column: never squeezed out of round.
                                .flex_none()
                                .rounded(radius.md)
                                .border(size.focus_ring_width)
                                .border_color(transparent_black())
                                .when(is_cursor && focused, |this| this.refine_style(&ring_look))
                                .bg(bg)
                                .text_color(fg)
                                .typeset(label_text, scale)
                                .when(!disabled, |this| {
                                    let plain = item.tone() == DayTone::Plain;
                                    this.group_hover(DAY_GROUP, move |style| {
                                        let mut style = if plain {
                                            style.bg(colors.accent)
                                        } else {
                                            style
                                        };
                                        style.refine(&hovered);
                                        style
                                    })
                                })
                                .child(content);
                            let visible = overlays.into_iter().filter(|(on, _)| *on).fold(
                                visible,
                                |visible, (_, part)| {
                                    visible.refine_style(&parts.resolve(part, &states))
                                },
                            );
                            week_row = week_row.child(
                                div()
                                    .id(ElementId::Name(format!("calendar-{date}").into()))
                                    .debug_selector(|| format!("calendar-day-{date}"))
                                    .when_some(
                                        sub_id(&date).filter(|_| date.month() as u32 == month),
                                        |this, id| this.accessibility_id(id),
                                    )
                                    .group(DAY_GROUP)
                                    .role(Role::GridCell)
                                    .aria_label((self.day_name)(date))
                                    .aria_selected(item.active || item.in_range)
                                    .when(item.today, |this| {
                                        this.aria_description(label(CalendarItemKind::Today, 0))
                                    })
                                    .when(is_cursor && focused, |this| {
                                        this.aria_active_descendant()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(size.min_touch_target)
                                    .min_w(px(0.))
                                    .min_h(size.min_touch_target)
                                    .child(visible)
                                    .when(!disabled, |this| {
                                        this.on_click(move |_, _, cx| {
                                            entity.update(cx, |s, cx| {
                                                s.focused_day = Some(date);
                                                s.activate_date(date, cx);
                                            })
                                        })
                                    })
                                    .a11y_disabled(disabled),
                            );
                        }
                        grid = grid.child(week_row);
                    }
                    months = months.child(grid);
                }
                months
            }
            Some(columns) => {
                let state = self.state.read(cx);
                // (kind, value, current, enabled, accessibility id part) per picker item.
                let items: Vec<(CalendarItemKind, i32, bool, bool, &str)> = match view {
                    CalendarView::Month => (1..=12)
                        .map(|m| {
                            let current = m == state.current_month() as i32;
                            let enabled = state.is_month_selectable(m as u8);
                            (CalendarItemKind::Month, m, current, enabled, "month")
                        })
                        .collect(),
                    CalendarView::Year | CalendarView::Day => state
                        .years_on_page()
                        .iter()
                        .map(|&y| {
                            let current = y == state.current_year();
                            (CalendarItemKind::Year, y, current, true, "year")
                        })
                        .collect(),
                };
                let focus = state.focus_handle.clone();
                let cursor = state.picker_cursor();
                // Rows of `columns` items in reading order, so right to left mirrors them as it does the day rows.
                let mut grid = div().flex().flex_col().gap(metrics.gap);
                let mut picker_row = row(direction).gap(metrics.gap);
                for (index, (kind, value, current, enabled, suffix)) in
                    items.into_iter().enumerate()
                {
                    if index > 0 && index % usize::from(columns) == 0 {
                        grid = grid.child(picker_row);
                        picker_row = row(direction).gap(metrics.gap);
                    }
                    let entity = self.state.clone();
                    let focus = focus.clone();
                    picker_row = picker_row.child(
                        Button::new(ElementId::Name(format!("calendar-{kind:?}-{value}").into()))
                            .parts(parts.forward(CalendarPart::PickerItem, ButtonPart::Surface))
                            .debug_selector(move || format!("calendar-{kind:?}-{value}"))
                            .when_some(sub_id(&format!("{suffix}-{value}")), |this, id| {
                                this.accessibility_id(id)
                            })
                            .variant(ButtonVariant::Ghost)
                            .flex_1()
                            // The calendar is one tab stop: the arrow keys move its cursor, the active descendant.
                            .tab_stop(false)
                            .when(value == cursor, |this| {
                                this.when(focused, |this| {
                                    this.aria_active_descendant().part(ButtonPart::Root, {
                                        let ring_look = ring_look.clone();
                                        move |mut s| {
                                            gpui::Refineable::refine(s.style(), &ring_look);
                                            s
                                        }
                                    })
                                })
                            })
                            .selected(current)
                            .disabled(!enabled)
                            .accessibility_label(label(kind, value))
                            .child(label(kind, value))
                            .on_click(move |_, window, cx| {
                                entity.update(cx, |s, cx| {
                                    match kind {
                                        CalendarItemKind::Month => s.select_month(value as u8),
                                        _ => s.select_year(value),
                                    }
                                    cx.notify();
                                });
                                // The pick swaps the picker for the day grid, dropping the focused button: the
                                // keyboard day takes focus, as the APG date picker dialog keeps it in the grid.
                                focus.focus(window, cx);
                            }),
                    );
                }
                grid.child(picker_row)
            }
        };

        // A new page (month, page of years, view) fades in by `motion.page`.
        let fade = window.use_keyed_state(self.id.clone(), cx, |_, _| PageFade {
            page,
            opacity: Motion::new(1.).with_reduce_motion(reduce_motion),
        });
        let opacity = fade.update(cx, |fade, cx| {
            if fade.page != page {
                fade.page = page;
                fade.opacity.set(0.);
                fade.opacity.to(1., motion.page.clone());
            }
            fade.opacity.sample(window, cx)
        });
        let body = body.opacity(opacity);

        let entity = self.state.clone();
        let first_day = self.first_day_of_week;
        div()
            .id(self.id)
            .debug_selector(|| "calendar".into())
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .role(Role::Group)
            .flex()
            .flex_col()
            .gap(metrics.gap)
            .text_color(colors.foreground)
            .track_focus(&self.state.read(cx).focus_handle)
            .key_context("Calendar")
            .on_action(window.listener_for(&self.state, CalendarState::back))
            .on_key_down(move |event, window, cx| {
                let modifiers = event.keystroke.modifiers;
                // No IME check: the calendar takes no text, so no composition runs while it has focus, and
                // `is_ime_in_progress` misreads gpui_web's Enter (no `key_char` there) as one, dropping the pick.
                if window.default_prevented()
                    || modifiers.control
                    || modifiers.alt
                    || modifiers.platform
                {
                    return;
                }
                let key = event.keystroke.key.clone();
                let direction = LayoutDirection::global(cx);
                let handled = entity.update(cx, |s, cx| {
                    s.handle_key(&key, modifiers.shift, first_day, direction, cx)
                });
                if handled {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(header)
            .child(body)
            .refine_style(&self.style)
    }
}

/// The first day of `month` of `year` (a month past 12 rolls into the next years); `None` past jiff's range.
fn month_start(year: i32, month: u32) -> Option<civil::Date> {
    let total = year as i64 * 12 + month as i64 - 1;
    let year = i16::try_from(total.div_euclid(12)).ok()?;
    civil::Date::new(year, total.rem_euclid(12) as i8 + 1, 1).ok()
}

/// The weeks shown for `month` of `year` (a month past 12 rolls into the next years), each starting on `first_day`;
/// empty past the ends of jiff's range.
fn days_in_month(year: i32, month: u32, first_day: Weekday) -> Vec<Vec<civil::Date>> {
    let Some(first) = month_start(year, month) else {
        return vec![];
    };
    let offset = first.weekday().since(first_day);
    let Ok(start) = first.checked_sub(jiff::Span::new().days(offset)) else {
        return vec![];
    };
    let count = (first.days_in_month() + offset) as usize;
    start
        .series(jiff::Span::new().days(1))
        .take(count.div_ceil(7) * 7)
        .collect::<Vec<_>>()
        .chunks(7)
        .map(<[_]>::to_vec)
        .collect()
}

pub mod elastic; // the generic calendar: a travelling indicator, sliding months
#[cfg(test)]
mod tests;
