// Ported from longbridge/gpui-kit crates/base/src/time_field.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the unstyled segment slot (`TimeFieldSegment`, `TimeFieldSegmentState`, `render_segment`: the theme draws
// each segment), the test-support observation, and the `on_key_down` digit path (typed text arrives through the input
// handler below, from hardware and touch keyboards alike). Changed: the editing state lives in one entity
// (`Segments`) shared with `DateField`, so `TimeFieldState`'s builders take `cx`; `TimeSegment` is `Segment`.
// Added, after React Aria's date field (adobe/react-spectrum packages/react-stately/src/datepicker/useDateFieldState.ts
// and packages/react-aria/src/datepicker/useDateSegment.ts @ 0621b6d, Apache-2.0, see third_party/react-aria/LICENSE):
// date segments (year, month, day, empty until typed), PageUp/PageDown by `Segment::page_step`, Home/End to a
// segment's ends, an arrow on an empty segment filling in the placeholder date's value, spin button semantics per
// segment named "<segment>, <field label>", multi-digit typing (a year's four digits). Also added: a text input
// handler with a numeric keyboard (touch keyboards type digits), a second press on AM/PM toggling it, the look from
// the theme, localisable segment names and placeholders.

//! Segmented entry of a time of day ([`TimeField`]) and of a date ([`DateField`](crate::DateField)): one tab stop,
//! one selected segment, digits typed into it. See docs/widgets-time-field.md.

use std::{ops::Range, rc::Rc};

use gpui::{
    AccessibleAction, Action, AnyElement, App, AppContext as _, Bounds, Context, ElementId,
    ElementInputHandler, Empty, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, KeyboardType, MouseButton,
    ParentElement as _, Pixels, Point, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, TextInputAction,
    TextInputConfiguration, UTF16Selection, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use jiff::civil::{self, Time};

use crate::part_draw::{ring_overlay, ring_shadows, triangle};
use crate::part_style::{Pointer, PointerStyle, apply_part, bare};
use crate::{
    ActiveTheme as _, ControlSize, Placement, State, StateStyle, StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _, theme_text::Typeset as _,
};

const CONTEXT: &str = "SegmentedField";

/// The year an empty year segment counts days in: a leap year, so 29 February can be typed before the year.
const LEAP_YEAR: i16 = 2000;

/// What a key does to the selected segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SegmentKey {
    /// Up / Down: by one, wrapping within the segment.
    Step(i32),
    /// PageUp / PageDown: by the segment's page step (React Aria's `PAGE_STEP`).
    Page(i32),
    /// Home / End: the segment's first / last value.
    ToMin,
    ToMax,
    /// Left / Right: the neighbouring segment.
    Move(isize),
    /// Tab / Shift+Tab: the neighbouring segment, or out of the field from the last / first one.
    Tab(isize),
    /// Backspace / Delete: empties the segment (a date's) or resets it (a time's).
    Clear,
}

#[derive(Clone, PartialEq, Action)]
#[action(namespace = parallax_widgets, no_json)]
struct SegmentKeyPress {
    key: SegmentKey,
}

/// Keystroke → what it does in a focused segmented field. Add a key with a row.
const SEGMENT_KEYS: [(&str, SegmentKey); 12] = [
    ("up", SegmentKey::Step(1)),
    ("down", SegmentKey::Step(-1)),
    ("pageup", SegmentKey::Page(1)),
    ("pagedown", SegmentKey::Page(-1)),
    ("home", SegmentKey::ToMin),
    ("end", SegmentKey::ToMax),
    ("left", SegmentKey::Move(-1)),
    ("right", SegmentKey::Move(1)),
    ("tab", SegmentKey::Tab(1)),
    ("shift-tab", SegmentKey::Tab(-1)),
    ("backspace", SegmentKey::Clear),
    ("delete", SegmentKey::Clear),
];

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys(
        SEGMENT_KEYS
            .map(|(keys, key)| KeyBinding::new(keys, SegmentKeyPress { key }, Some(CONTEXT))),
    );
}

/// The smallest unit a [`TimeField`] edits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimePrecision {
    /// Hours only, e.g. `09:00` (React Aria's `granularity: "hour"`).
    Hour,
    /// Hours and minutes, e.g. `09:30`.
    #[default]
    Minute,
    /// Hours, minutes and seconds, e.g. `09:30:15`.
    Second,
}

impl TimePrecision {
    /// The `strftime` format that displays a time at this precision and cycle.
    pub fn format(self, hour_cycle: HourCycle) -> &'static str {
        match (self, hour_cycle) {
            (Self::Hour, HourCycle::H23) => "%H:00",
            (Self::Hour, HourCycle::H12) => "%I:00 %p",
            (Self::Minute, HourCycle::H23) => "%H:%M",
            (Self::Second, HourCycle::H23) => "%H:%M:%S",
            (Self::Minute, HourCycle::H12) => "%I:%M %p",
            (Self::Second, HourCycle::H12) => "%I:%M:%S %p",
        }
    }

    /// Drop the components finer than this precision.
    pub fn truncate(self, time: Time) -> Time {
        let (minute, second) = match self {
            Self::Hour => (0, 0),
            Self::Minute => (time.minute(), 0),
            Self::Second => (time.minute(), time.second()),
        };
        Time::new(time.hour(), minute, second, 0).unwrap_or(time)
    }
}

/// How a [`TimeField`] counts the hours of a day: the locale's choice, which the app passes.
///
/// The names follow the Unicode `hourCycle` values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HourCycle {
    /// A 24-hour clock from `00` to `23`.
    #[default]
    H23,
    /// A 12-hour clock from `12` to `11`, with an AM/PM segment.
    H12,
}

/// The hour as a 12-hour clock shows it: 12, 1, …, 11 (Flutter's `TimeOfDay.hourOfPeriod`, with its 12 for 0).
pub(crate) fn hour_of_period(time: Time) -> i32 {
    match time.hour() % 12 {
        0 => 12,
        hour => hour as i32,
    }
}

/// The order of a [`DateField`](crate::DateField)'s segments: the locale's choice, which the app passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DateOrder {
    /// Year, month, day (ISO 8601; `2026-12-02`).
    #[default]
    Ymd,
    /// Day, month, year (`02/12/2026`).
    Dmy,
    /// Month, day, year (`12/02/2026`).
    Mdy,
}

impl DateOrder {
    /// Order → (segments in reading order, default separator). Add an order with a row.
    fn layout(self) -> (&'static [Segment], &'static str) {
        use Segment::{Day, Month, Year};
        match self {
            Self::Ymd => (&[Year, Month, Day], "-"),
            Self::Dmy => (&[Day, Month, Year], "/"),
            Self::Mdy => (&[Month, Day, Year], "/"),
        }
    }
}

/// One editable component of a segmented field (React Aria's segment types).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Segment {
    /// The year.
    Year,
    /// The month, 1 to 12.
    Month,
    /// The day of the month.
    Day,
    /// The hour, 0 to 23 or 1 to 12.
    Hour,
    /// The minute.
    Minute,
    /// The second.
    Second,
    /// AM or PM, present with [`HourCycle::H12`].
    Period,
}

impl Segment {
    fn name(self) -> &'static str {
        match self {
            Self::Year => "year",
            Self::Month => "month",
            Self::Day => "day",
            Self::Hour => "hour",
            Self::Minute => "minute",
            Self::Second => "second",
            Self::Period => "period",
        }
    }

    /// PageUp / PageDown steps (React Aria's `PAGE_STEP`; AM/PM steps by one).
    pub(crate) fn page_step(self) -> i32 {
        match self {
            Self::Year => 5,
            Self::Month | Self::Hour => 2,
            Self::Day => 7,
            Self::Minute | Self::Second => 15,
            Self::Period => 1,
        }
    }
}

/// What a segmented field asks its labeler to name ([`TimeField::segment_label`]); English until set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentLabel {
    /// A segment's spin button name, before the field's label: "Hour".
    Name(Segment),
    /// What an empty segment shows: "yyyy", "mm", "dd".
    Placeholder(Segment),
    /// The period segment's text before noon: "AM".
    Am,
    /// The period segment's text from noon: "PM".
    Pm,
    /// How screen readers read an empty segment's value (React Aria's "Empty").
    Empty,
    /// The stepper's up button (`parts.stepper`): "Increment".
    Increment,
    /// The stepper's down button: "Decrement".
    Decrement,
}

type SegmentLabeler = Rc<dyn Fn(SegmentLabel) -> SharedString>;

/// The default labels, in English.
fn english_segment_label(label: SegmentLabel) -> SharedString {
    let text = match label {
        SegmentLabel::Name(Segment::Year) => "Year",
        SegmentLabel::Name(Segment::Month) => "Month",
        SegmentLabel::Name(Segment::Day) => "Day",
        SegmentLabel::Name(Segment::Hour) => "Hour",
        SegmentLabel::Name(Segment::Minute) => "Minute",
        SegmentLabel::Name(Segment::Second) => "Second",
        SegmentLabel::Name(Segment::Period) => "AM/PM",
        SegmentLabel::Placeholder(Segment::Year) => "yyyy",
        SegmentLabel::Placeholder(Segment::Month) => "mm",
        SegmentLabel::Placeholder(Segment::Day) => "dd",
        SegmentLabel::Placeholder(_) => "--",
        SegmentLabel::Am => "AM",
        SegmentLabel::Pm => "PM",
        SegmentLabel::Empty => "Empty",
        SegmentLabel::Increment => "Increment",
        SegmentLabel::Decrement => "Decrement",
    };
    text.into()
}

/// What a segmented field edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fields {
    /// A time of day: always complete (midnight until set), as gpui-base's field.
    Time {
        time: Time,
        precision: TimePrecision,
        hour_cycle: HourCycle,
    },
    /// A date whose parts stay empty until typed or stepped; `placeholder` is the date an arrow on an empty part
    /// starts from (React Aria's `placeholderValue`, today until set).
    Date {
        year: Option<i16>,
        month: Option<i8>,
        day: Option<i8>,
        order: DateOrder,
        placeholder: civil::Date,
    },
}

/// Digits typed into the selected segment so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Typed {
    value: u32,
    digits: u32,
}

/// The pure editing rules of a segmented field, kept apart from focus so they can be tested without a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SegmentEditor {
    fields: Fields,
    segment: Segment,
    /// The digits typed into the selected segment, awaiting more.
    pending: Option<Typed>,
}

/// How many digits `max` has: how many a segment takes before it is complete.
fn digits(max: u32) -> u32 {
    max.checked_ilog10().map_or(1, |n| n + 1)
}

impl SegmentEditor {
    fn new() -> Self {
        Self {
            fields: Fields::Time {
                time: Time::midnight(),
                precision: TimePrecision::default(),
                hour_cycle: HourCycle::default(),
            },
            segment: Segment::Hour,
            pending: None,
        }
    }

    fn for_date(order: DateOrder, placeholder: civil::Date) -> Self {
        Self {
            fields: Fields::Date {
                year: None,
                month: None,
                day: None,
                order,
                placeholder,
            },
            segment: order.layout().0[0],
            pending: None,
        }
    }

    /// The segments shown, in reading order.
    fn segments(&self) -> &'static [Segment] {
        use Segment::*;
        match self.fields {
            Fields::Time {
                precision,
                hour_cycle,
                ..
            } => match (precision, hour_cycle) {
                (TimePrecision::Hour, HourCycle::H23) => &[Hour],
                (TimePrecision::Hour, HourCycle::H12) => &[Hour, Period],
                (TimePrecision::Minute, HourCycle::H23) => &[Hour, Minute],
                (TimePrecision::Second, HourCycle::H23) => &[Hour, Minute, Second],
                (TimePrecision::Minute, HourCycle::H12) => &[Hour, Minute, Period],
                (TimePrecision::Second, HourCycle::H12) => &[Hour, Minute, Second, Period],
            },
            Fields::Date { order, .. } => order.layout().0,
        }
    }

    fn hour_cycle(&self) -> HourCycle {
        match self.fields {
            Fields::Time { hour_cycle, .. } => hour_cycle,
            Fields::Date { .. } => HourCycle::H23,
        }
    }

    /// The days in the month the date's parts name. An empty part allows the most days it could (31, or February's
    /// 29 while the year is empty), so a day typed before its month or year is kept.
    fn days_in_month(&self) -> u32 {
        match self.fields {
            Fields::Date {
                year,
                month: Some(month),
                ..
            } => civil::Date::new(year.unwrap_or(LEAP_YEAR), month, 1)
                .map_or(31, |first| first.days_in_month() as u32),
            Fields::Date { month: None, .. } | Fields::Time { .. } => 31,
        }
    }

    /// The inclusive range a segment's displayed value takes.
    fn bounds(&self, segment: Segment) -> (u32, u32) {
        match segment {
            Segment::Hour => match self.hour_cycle() {
                HourCycle::H23 => (0, 23),
                HourCycle::H12 => (1, 12),
            },
            Segment::Minute | Segment::Second => (0, 59),
            Segment::Period => (0, 1),
            Segment::Year => (1, 9999),
            Segment::Month => (1, 12),
            Segment::Day => (1, self.days_in_month()),
        }
    }

    /// The displayed value of a segment, `None` while empty: the hour follows the cycle, and the period is `0` for
    /// AM and `1` for PM.
    fn value(&self, segment: Segment) -> Option<u32> {
        match self.fields {
            Fields::Time {
                time, hour_cycle, ..
            } => {
                let hour = time.hour() as u32;
                match (segment, hour_cycle) {
                    (Segment::Hour, HourCycle::H23) => Some(hour),
                    (Segment::Hour, HourCycle::H12) => Some(hour_of_period(time) as u32),
                    (Segment::Minute, _) => Some(time.minute() as u32),
                    (Segment::Second, _) => Some(time.second() as u32),
                    (Segment::Period, _) => Some(hour / 12),
                    (Segment::Year | Segment::Month | Segment::Day, _) => None,
                }
            }
            Fields::Date {
                year, month, day, ..
            } => match segment {
                Segment::Year => year.map(|v| v as u32),
                Segment::Month => month.map(|v| v as u32),
                Segment::Day => day.map(|v| v as u32),
                Segment::Hour | Segment::Minute | Segment::Second | Segment::Period => None,
            },
        }
    }

    /// The value an arrow gives an empty segment: the placeholder date's.
    fn placeholder_value(&self, segment: Segment) -> u32 {
        match self.fields {
            Fields::Date { placeholder, .. } => match segment {
                Segment::Year => placeholder.year() as u32,
                Segment::Month => placeholder.month() as u32,
                Segment::Day => placeholder.day() as u32,
                _ => self.bounds(segment).0,
            },
            Fields::Time { .. } => self.bounds(segment).0,
        }
    }

    /// The segment's text: two digits (four for a year), AM/PM, or the placeholder while empty.
    fn label(
        &self,
        segment: Segment,
        labels: &dyn Fn(SegmentLabel) -> SharedString,
    ) -> SharedString {
        match (segment, self.value(segment)) {
            (_, None) => labels(SegmentLabel::Placeholder(segment)),
            (Segment::Period, Some(0)) => labels(SegmentLabel::Am),
            (Segment::Period, Some(_)) => labels(SegmentLabel::Pm),
            (Segment::Year, Some(v)) => format!("{v:04}").into(),
            (_, Some(v)) => format!("{v:02}").into(),
        }
    }

    fn with_value(&self, segment: Segment, value: u32) -> Fields {
        match self.fields {
            Fields::Time {
                time,
                precision,
                hour_cycle,
            } => {
                let hour = time.hour() as u32;
                let pm_offset = hour / 12 * 12;
                let (field, value) = match (segment, hour_cycle) {
                    (Segment::Hour, HourCycle::H23) => (Segment::Hour, value),
                    // 12 AM is midnight and 12 PM is noon.
                    (Segment::Hour, HourCycle::H12) => (Segment::Hour, value % 12 + pm_offset),
                    (Segment::Period, _) => (Segment::Hour, hour % 12 + value * 12),
                    (field, _) => (field, value),
                };
                let Ok(value) = i8::try_from(value) else {
                    return self.fields;
                };
                let with = time.with();
                let time = match field {
                    Segment::Hour | Segment::Period => with.hour(value),
                    Segment::Minute => with.minute(value),
                    Segment::Second => with.second(value),
                    Segment::Year | Segment::Month | Segment::Day => return self.fields,
                }
                .build()
                .unwrap_or(time);
                Fields::Time {
                    time,
                    precision,
                    hour_cycle,
                }
            }
            Fields::Date {
                mut year,
                mut month,
                mut day,
                order,
                placeholder,
            } => {
                match segment {
                    Segment::Year => year = i16::try_from(value).ok(),
                    Segment::Month => month = i8::try_from(value).ok(),
                    Segment::Day => day = i8::try_from(value).ok(),
                    Segment::Hour | Segment::Minute | Segment::Second | Segment::Period => {}
                }
                Fields::Date {
                    year,
                    month,
                    day,
                    order,
                    placeholder,
                }
            }
        }
    }

    /// The fields with the day kept inside its month (31 January → February: the 28th or 29th).
    fn constrained(&self) -> Fields {
        let mut fields = self.fields;
        if let (Fields::Date { day: Some(d), .. }, Ok(last)) =
            (&mut fields, i8::try_from(self.days_in_month()))
        {
            *d = (*d).min(last);
        }
        fields
    }

    /// Commit the selected segment: drop its half-typed digits and keep the day inside its month. Only a committed
    /// entry is constrained, never a half-typed one (React Aria constrains on commit), so typing `2024` over
    /// 29 February doesn't pass through year 2 and lose the 29th.
    fn settle(&mut self) {
        self.pending = None;
        self.fields = self.constrained();
    }

    /// The fields with `segment` emptied (a date's) or at its first value (a time's: zero, or 12 / AM).
    fn cleared(&self, segment: Segment) -> Fields {
        match self.fields {
            Fields::Time { .. } => self.with_value(segment, 0),
            Fields::Date {
                year,
                month,
                day,
                order,
                placeholder,
            } => Fields::Date {
                year: year.filter(|_| segment != Segment::Year),
                month: month.filter(|_| segment != Segment::Month),
                day: day.filter(|_| segment != Segment::Day),
                order,
                placeholder,
            },
        }
    }

    fn set_precision(&mut self, precision: TimePrecision) {
        if let Fields::Time {
            time, hour_cycle, ..
        } = self.fields
        {
            self.fields = Fields::Time {
                time: precision.truncate(time),
                precision,
                hour_cycle,
            };
        }
        self.reset_segment();
    }

    fn set_hour_cycle(&mut self, hour_cycle: HourCycle) {
        if let Fields::Time {
            time, precision, ..
        } = self.fields
        {
            self.fields = Fields::Time {
                time,
                precision,
                hour_cycle,
            };
        }
        self.reset_segment();
    }

    fn set_order(&mut self, order: DateOrder) {
        if let Fields::Date { order: o, .. } = &mut self.fields {
            *o = order;
        }
        self.reset_segment();
    }

    fn reset_segment(&mut self) {
        if !self.segments().contains(&self.segment) {
            self.segment = self.segments()[0];
        }
        self.settle();
    }

    fn time(&self) -> Time {
        match self.fields {
            Fields::Time { time, .. } => time,
            Fields::Date { .. } => Time::midnight(),
        }
    }

    /// The date once every part is set.
    pub(crate) fn date(&self) -> Option<civil::Date> {
        match self.fields {
            Fields::Date {
                year: Some(year),
                month: Some(month),
                day: Some(day),
                ..
            } => civil::Date::new(year, month, day).ok(),
            Fields::Date { .. } | Fields::Time { .. } => None,
        }
    }

    fn set_time(&mut self, time: Time) -> bool {
        let Fields::Time {
            time: current,
            precision,
            hour_cycle,
        } = self.fields
        else {
            return false;
        };
        let time = precision.truncate(time);
        if current == time {
            // Keep a half-typed segment when the owner echoes the same value back.
            return false;
        }
        self.fields = Fields::Time {
            time,
            precision,
            hour_cycle,
        };
        self.pending = None;
        true
    }

    pub(crate) fn set_date(&mut self, date: Option<civil::Date>) -> bool {
        let Fields::Date {
            order, placeholder, ..
        } = self.fields
        else {
            return false;
        };
        if self.date() == date && date.is_some() {
            return false;
        }
        self.fields = Fields::Date {
            year: date.map(|d| d.year()),
            month: date.map(|d| d.month()),
            day: date.map(|d| d.day()),
            order,
            placeholder,
        };
        self.pending = None;
        true
    }

    fn set_placeholder(&mut self, date: civil::Date) {
        if let Fields::Date { placeholder, .. } = &mut self.fields {
            *placeholder = date;
        }
    }

    fn select_segment(&mut self, segment: Segment) -> bool {
        if !self.segments().contains(&segment) {
            return false;
        }
        self.settle();
        self.segment = segment;
        true
    }

    /// Move the selected segment by `offset`; returns `false` at either end, where the segment is still committed
    /// (Tab out of the field).
    fn move_segment(&mut self, offset: isize) -> bool {
        self.settle();
        let segments = self.segments();
        let ix = segments
            .iter()
            .position(|segment| *segment == self.segment)
            .unwrap_or(0);
        let Some(next) = ix
            .checked_add_signed(offset)
            .and_then(|ix| segments.get(ix))
        else {
            return false;
        };
        self.select_segment(*next)
    }

    /// Step the selected segment by `delta`, wrapping within the segment. An empty segment takes the placeholder's
    /// value first (React Aria's `adjustSegment`).
    fn step(&mut self, delta: i32) -> bool {
        self.pending = None;
        let Some(current) = self.value(self.segment) else {
            return self.replace_segment(self.placeholder_value(self.segment));
        };
        let (min, max) = self.bounds(self.segment);
        let span = (max - min + 1) as i32;
        let value = (current as i32 - min as i32 + delta).rem_euclid(span);
        self.replace_segment(value as u32 + min)
    }

    fn page(&mut self, direction: i32) -> bool {
        self.step(direction * self.segment.page_step())
    }

    /// Home / End: the segment's first or last value; a 12-hour clock's hours run 12, 1, …, 11 (React Aria's
    /// `decrementToMin` / `incrementToMax`).
    fn jump_to_edge(&mut self, last: bool) -> bool {
        self.pending = None;
        let (min, max) = self.bounds(self.segment);
        let value = match (self.segment, self.hour_cycle(), last) {
            (Segment::Hour, HourCycle::H12, false) => 12,
            (Segment::Hour, HourCycle::H12, true) => 11,
            (_, _, false) => min,
            (_, _, true) => max,
        };
        self.replace_segment(value)
    }

    fn input_digit(&mut self, digit: u32) -> bool {
        if self.segment == Segment::Period {
            return false;
        }
        let (min, max) = self.bounds(self.segment);
        let width = digits(max);
        let typed = match self.pending.take() {
            Some(t) if t.digits < width && (min..=max).contains(&(t.value * 10 + digit)) => Typed {
                value: t.value * 10 + digit,
                digits: t.digits + 1,
            },
            // The digits cannot form a valid value, so the new digit starts over.
            _ => Typed {
                value: digit,
                digits: 1,
            },
        };
        let complete = typed.digits >= width || typed.value * 10 > max;
        if !complete {
            self.pending = Some(typed);
        }
        // A leading zero waits for the next digit (`0` is no month).
        let changed = (min..=max).contains(&typed.value) && self.replace_segment(typed.value);
        if complete {
            self.move_segment(1);
        }
        changed
    }

    /// Type `a` or `p` into the period segment.
    fn input_period(&mut self, pm: bool) -> bool {
        if self.segment != Segment::Period {
            return false;
        }
        self.replace_segment(pm as u32)
    }

    /// Empty the selected segment (a date's) or reset it to its first value (a time's: zero, or `12` / AM).
    fn clear_segment(&mut self) -> bool {
        self.pending = None;
        let fields = self.cleared(self.segment);
        let changed = fields != self.fields;
        self.fields = fields;
        changed
    }

    /// Set the selected segment; constrained unless it is still being typed.
    fn replace_segment(&mut self, value: u32) -> bool {
        let before = self.fields;
        self.fields = self.with_value(self.segment, value);
        if self.pending.is_none() {
            self.fields = self.constrained();
        }
        self.fields != before
    }
}

/// A segmented field's editing state: shared by [`TimeFieldState`] and
/// [`DateFieldState`](crate::DateFieldState), which turn its edits into their typed events.
pub(crate) struct Segments {
    focus_handle: FocusHandle,
    editor: SegmentEditor,
}

/// The user edited a segmented field.
pub(crate) struct SegmentsEdited;

impl Segments {
    fn new(editor: SegmentEditor, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            editor,
        }
    }

    /// A date's segments, empty, in `order`; arrows on an empty one start from `placeholder`.
    pub(crate) fn for_date(
        order: DateOrder,
        placeholder: civil::Date,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new(SegmentEditor::for_date(order, placeholder), cx)
    }

    pub(crate) fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    pub(crate) fn date(&self) -> Option<civil::Date> {
        self.editor.date()
    }

    /// Replaces the date without an edit event; `false` when nothing changed.
    pub(crate) fn set_date(&mut self, date: Option<civil::Date>) -> bool {
        self.editor.set_date(date)
    }

    pub(crate) fn set_order(&mut self, order: DateOrder) {
        self.editor.set_order(order);
    }

    pub(crate) fn set_placeholder(&mut self, date: civil::Date) {
        self.editor.set_placeholder(date);
    }

    /// Whether every segment is empty.
    pub(crate) fn is_empty(&self) -> bool {
        self.editor
            .segments()
            .iter()
            .all(|segment| self.editor.value(*segment).is_none())
    }

    /// Run an editor step; an edit event when the fields changed (moving off a half-typed segment commits it).
    fn edit<R>(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut SegmentEditor) -> R) -> R {
        let before = self.editor.fields;
        let result = edit(&mut self.editor);
        if self.editor.fields != before {
            cx.emit(SegmentsEdited);
        }
        cx.notify();
        result
    }

    fn on_key(&mut self, press: &SegmentKeyPress, _: &mut Window, cx: &mut Context<Self>) {
        match press.key {
            SegmentKey::Step(delta) => self.edit(cx, |e| e.step(delta)),
            SegmentKey::Page(direction) => self.edit(cx, |e| e.page(direction)),
            SegmentKey::ToMin => self.edit(cx, |e| e.jump_to_edge(false)),
            SegmentKey::ToMax => self.edit(cx, |e| e.jump_to_edge(true)),
            SegmentKey::Clear => self.edit(cx, SegmentEditor::clear_segment),
            SegmentKey::Move(offset) => self.edit(cx, |e| e.move_segment(offset)),
            // Tab walks the segments first and leaves the field only from the last one.
            SegmentKey::Tab(offset) => {
                let moved = self.edit(cx, |e| e.move_segment(offset));
                if !moved {
                    cx.propagate();
                }
                moved
            }
        };
    }

    /// Typed text: digits fill the selected segment, `a` / `p` set AM / PM; anything else is ignored.
    fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        for ch in text.chars() {
            match ch {
                '0'..='9' => self.edit(cx, |e| e.input_digit(ch as u32 - '0' as u32)),
                'a' | 'A' => self.edit(cx, |e| e.input_period(false)),
                'p' | 'P' => self.edit(cx, |e| e.input_period(true)),
                _ => false,
            };
        }
    }

    /// A press on a segment selects it; a second press on the selected AM/PM toggles it (touch keyboards have no
    /// `a` / `p` in their number layout).
    fn press(&mut self, segment: Segment, cx: &mut Context<Self>) {
        if segment == Segment::Period && self.editor.segment == Segment::Period {
            self.edit(cx, |e| e.step(1));
        } else {
            self.edit(cx, |e| e.select_segment(segment));
        }
    }

    /// A screen reader's increment or decrement of one segment.
    fn step_segment(&mut self, segment: Segment, delta: i32, cx: &mut Context<Self>) {
        self.edit(cx, |e| {
            e.select_segment(segment);
            e.step(delta)
        });
    }
}

impl EventEmitter<SegmentsEdited> for Segments {}

impl Render for Segments {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The platform's text input reaches the field through this handler: hardware keys' characters and a touch
/// keyboard's (number layout). The field holds no text of its own: every insertion is typed into the selected
/// segment.
impl EntityInputHandler for Segments {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        actual_range.replace(0..0);
        Some(String::new())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    /// An empty document, not none: iOS's text input edits only inside the document it is given, so without one
    /// every typed digit was dropped.
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(0)
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_text(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.type_text(text, cx);
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn text_input_configuration(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> TextInputConfiguration {
        TextInputConfiguration {
            keyboard_type: KeyboardType::Number,
            input_action: TextInputAction::Next,
            ..TextInputConfiguration::default()
        }
    }
}

/// A semantic notification from a [`TimeFieldState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeFieldEvent {
    /// Keyboard (or screen reader) editing changed the time.
    Change(Time),
}

/// Retained editing behavior for a segmented time field.
///
/// The field is one Tab stop. Inside it, one segment is selected at a time:
/// Up/Down step the selected segment and wrap within it (no carry into the
/// next unit), PageUp/PageDown step by more, Home/End go to its ends, Left/Right and Tab/Shift-Tab move between
/// segments, digits are typed with a two-digit buffer that advances to the next segment once no
/// further digit could fit, `a`/`p` set the AM/PM segment, and
/// Backspace/Delete reset the segment.
///
/// The owner supplies the value with [`TimeFieldState::set_time`], which does
/// not emit; user edits emit [`TimeFieldEvent::Change`].
pub struct TimeFieldState {
    segments: Entity<Segments>,
    _subscription: Subscription,
}

impl TimeFieldState {
    /// A field at midnight, to the minute, on a 24-hour clock.
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let segments = cx.new(|cx| Segments::new(SegmentEditor::new(), cx));
        let subscription = cx.subscribe(&segments, |_, segments, _: &SegmentsEdited, cx| {
            let time = segments.read(cx).editor.time();
            cx.emit(TimeFieldEvent::Change(time));
        });
        Self {
            segments,
            _subscription: subscription,
        }
    }

    /// Set the precision, default: [`TimePrecision::Minute`].
    pub fn precision(self, precision: TimePrecision, cx: &mut App) -> Self {
        self.segments
            .update(cx, |s, _| s.editor.set_precision(precision));
        self
    }

    /// Changes the precision without emitting an event.
    pub fn set_precision(&mut self, precision: TimePrecision, _: &mut Window, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            if let Fields::Time { precision: p, .. } = s.editor.fields
                && p != precision
            {
                s.editor.set_precision(precision);
                cx.notify();
            }
        });
    }

    /// Set the hour cycle, default: [`HourCycle::H23`].
    pub fn hour_cycle(self, hour_cycle: HourCycle, cx: &mut App) -> Self {
        self.segments
            .update(cx, |s, _| s.editor.set_hour_cycle(hour_cycle));
        self
    }

    /// Changes the hour cycle without emitting an event.
    pub fn set_hour_cycle(&mut self, hour_cycle: HourCycle, _: &mut Window, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            if s.editor.hour_cycle() != hour_cycle {
                s.editor.set_hour_cycle(hour_cycle);
                cx.notify();
            }
        });
    }

    /// The time the field shows.
    pub fn time(&self, cx: &App) -> Time {
        self.segments.read(cx).editor.time()
    }

    /// Replace the time without emitting [`TimeFieldEvent::Change`].
    pub fn set_time(&mut self, time: Time, _: &mut Window, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            if s.editor.set_time(time) {
                cx.notify();
            }
        });
    }

    /// Sets the precision and the hour cycle at once (an owner pushing its configuration), without an event.
    pub(crate) fn set_precision_hour_cycle(
        &mut self,
        precision: TimePrecision,
        hour_cycle: HourCycle,
        cx: &mut App,
    ) {
        self.segments.update(cx, |s, cx| {
            if s.editor.hour_cycle() != hour_cycle {
                s.editor.set_hour_cycle(hour_cycle);
            }
            if let Fields::Time { precision: p, .. } = s.editor.fields
                && p != precision
            {
                s.editor.set_precision(precision);
            }
            cx.notify();
        });
    }

    /// Replaces the time without an event (an owner pushing its value; no window needed).
    pub(crate) fn replace_time(&mut self, time: Time, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            if s.editor.set_time(time) {
                cx.notify();
            }
        });
    }

    /// The segment that keyboard editing applies to.
    pub fn selected_segment(&self, cx: &App) -> Segment {
        self.segments.read(cx).editor.segment
    }

    /// Moves keyboard focus into the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = self.segments.read(cx).focus_handle.clone();
        focus.focus(window, cx);
    }
}

impl Focusable for TimeFieldState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.segments.read(cx).focus_handle.clone()
    }
}
impl EventEmitter<TimeFieldEvent> for TimeFieldState {}
impl Render for TimeFieldState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// How a segmented field looks and reads: what [`TimeField`] and [`DateField`](crate::DateField) share.
pub(crate) struct FieldLook {
    pub(crate) label: Option<SharedString>,
    pub(crate) labels: SegmentLabeler,
    pub(crate) separator: Option<SharedString>,
    pub(crate) disabled: bool,
    pub(crate) invalid: bool,
    pub(crate) accessibility_id: Option<SharedString>,
    pub(crate) style: StyleRefinement,
    pub(crate) parts: StyleSheet<FieldPart>,
    pub(crate) segment: Option<SegmentSlot>,
}

impl FieldLook {
    pub(crate) fn new() -> Self {
        Self {
            label: None,
            labels: Rc::new(english_segment_label),
            separator: None,
            disabled: false,
            invalid: false,
            accessibility_id: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            segment: None,
        }
    }
}

/// A segmented field's pieces ([`TimeField`], [`DateField`](crate::DateField)), for their `part` and `part_state`
/// builders (docs/widgets-styling.md). The fields run no transitions, so they have no motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldPart {
    /// The visible box: fill, outline, radius, padding, height. States: `FocusVisible` (focused), `Invalid`,
    /// `Disabled`.
    Field,
    /// Every segment. States: `Selected` (the segment typing goes to, while focused), `Invalid`, `Disabled`.
    Segment,
    /// An empty segment showing its placeholder, over `Segment`.
    Placeholder,
    /// The text between segments.
    Separator,
    /// G22: the up and down stepper buttons of a field.
    Stepper,
}

/// What a segment shows, for the `render_segment` slot.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SegmentCell {
    /// Which segment it is.
    pub segment: Segment,
    /// The displayed value (the hour on the field's clock; 0 AM, 1 PM), `None` while empty.
    pub value: Option<u32>,
    /// The field's own text for it: two digits, four for a year, AM/PM, or the placeholder.
    pub text: SharedString,
    /// Typing goes to it (it is selected and the field focused).
    pub selected: bool,
    /// The field is disabled.
    pub disabled: bool,
}

pub(crate) type SegmentSlot = Rc<dyn Fn(SegmentCell, &mut Window, &mut App) -> AnyElement>;

/// Draws a segmented field: a group of spin buttons, one per segment, with the field's focus, keys and input
/// handler. Every look is the theme's.
pub(crate) fn render_segments(
    id: ElementId,
    segments: &Entity<Segments>,
    look: FieldLook,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ring_radius = cx.theme().radius.md;
    let focus_for_ring = segments.read(cx).focus_handle.clone();
    let ring_overlay = ring_overlay(
        (id.clone(), "ring"),
        &focus_for_ring,
        ring_radius,
        true,
        window,
        cx,
    );
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let ring = theme.parts.ring;
    let metrics = size.control(ControlSize::Medium);
    let (label_role, scale) = (
        theme.text.control(ControlSize::Medium),
        cx.text_scale_factor(),
    );
    let state = segments.read(cx);
    let focus_handle = state.focus_handle.clone();
    let focused = focus_handle.is_focused(window);
    let editor = state.editor;
    let disabled = look.disabled;
    let stepper = theme.parts.stepper.enabled;
    let labels = look.labels.clone();
    let separator = look
        .separator
        .clone()
        .unwrap_or_else(|| match editor.fields {
            Fields::Time { .. } => ":".into(),
            Fields::Date { order, .. } => order.layout().1.into(),
        });
    let sub_id = |suffix: &str| -> Option<SharedString> {
        look.accessibility_id
            .as_ref()
            .map(|id| format!("{id}-{suffix}").into())
    };

    let field_states: Vec<State> = [
        focused.then_some(State::Focused),
        focused.then_some(State::FocusVisible),
        look.invalid.then_some(State::Invalid),
        disabled.then_some(State::Disabled),
    ]
    .into_iter()
    .flatten()
    .collect();
    let hover: &[PointerStyle] = match disabled {
        true => &[],
        false => &[bare(State::Hovered, Pointer::Hover)],
    };
    let visible = div()
        .id("field-box")
        .debug_selector(|| "field-box".into())
        .relative()
        .flex()
        .items_center()
        .h(metrics.height)
        .px(metrics.padding_x)
        .border(size.focus_ring_width)
        .border_color(match (look.invalid, focused, ring.width) {
            (true, _, _) => colors.danger,
            (false, true, None) => colors.ring,
            (false, true, Some(_)) | (false, false, _) => colors.input,
        })
        // G21: a ring width draws the ring outside the border instead (an overlay when it animates).
        .when(ring_overlay.is_some(), |this| this.relative())
        .when_some(
            ring.width.filter(|_| focused && !ring.animate),
            |this, width| this.shadow(ring_shadows(ring, width, colors.ring, colors.background)),
        )
        .rounded(radius.md)
        .bg(if disabled {
            colors.muted
        } else {
            colors.background
        })
        .text_color(if disabled {
            colors.muted_foreground
        } else {
            colors.foreground
        })
        .typeset(label_role, scale)
        .map(|this| {
            apply_part(
                &look.parts,
                FieldPart::Field,
                this,
                &field_states,
                hover,
                None,
            )
        });
    let mut visible = visible.children(ring_overlay);
    let separator_style = look.parts.resolve(FieldPart::Separator, &[]);

    for (ix, segment) in editor.segments().iter().copied().enumerate() {
        if ix > 0 && segment != Segment::Period {
            visible = visible.child(
                div()
                    .child(separator.clone())
                    .refine_style(&separator_style),
            );
        }
        let value = editor.value(segment);
        let selected = focused && segment == editor.segment;
        let (min, max) = editor.bounds(segment);
        let text = editor.label(segment, &*labels);
        let value_text = if value.is_some() {
            text.clone()
        } else {
            labels(SegmentLabel::Empty)
        };
        let segment_states: Vec<State> = [
            selected.then_some(State::Selected),
            look.invalid.then_some(State::Invalid),
            disabled.then_some(State::Disabled),
        ]
        .into_iter()
        .flatten()
        .collect();
        let content = match &look.segment {
            Some(slot) => slot(
                SegmentCell {
                    segment,
                    value,
                    text: text.clone(),
                    selected,
                    disabled,
                },
                window,
                cx,
            ),
            None => text.clone().into_any_element(),
        };
        let name = labels(SegmentLabel::Name(segment));
        let name: SharedString = match &look.label {
            Some(label) => format!("{name}, {label}").into(),
            None => name,
        };
        let mut item = div()
            .id(segment.name())
            .when_some(sub_id(segment.name()), |this, id| this.accessibility_id(id))
            .debug_selector(move || format!("segment-{}", segment.name()))
            .role(Role::SpinButton)
            .aria_label(name)
            .aria_value(value_text)
            .when_some(value, |this, value| {
                this.aria_numeric_value(f64::from(value))
            })
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            // Only while the field itself has focus: GPUI honours a claim under any focused ancestor, so a group
            // around this field and a calendar would otherwise get two claims in one frame.
            .when(focused && segment == editor.segment, |this| {
                this.aria_active_descendant()
            })
            .aria_invalid(look.invalid)
            .px(size.border_width)
            .rounded(radius.sm)
            .when(value.is_none() && !selected, |this| {
                this.text_color(colors.muted_foreground)
            })
            .when(selected, |this| {
                this.bg(colors.primary)
                    .text_color(colors.primary_foreground)
            })
            .child(content)
            .refine_style(&look.parts.resolve(FieldPart::Segment, &segment_states))
            .when(value.is_none(), |this| {
                this.refine_style(&look.parts.resolve(FieldPart::Placeholder, &segment_states))
            });
        if !disabled {
            let (press, steps) = (segments.clone(), segments.clone());
            let focus = focus_handle.clone();
            item = item
                // A press on a segment stops here and selects that one.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    focus.focus(window, cx);
                    press.update(cx, |s, cx| s.press(segment, cx));
                })
                // Offers Click to screen readers, which GPUI sends as the press above.
                .on_click(|_, _, _| {});
            item = [
                (AccessibleAction::Increment, 1),
                (AccessibleAction::Decrement, -1),
            ]
            .into_iter()
            .fold(item, |item, (action, delta)| {
                let steps = steps.clone();
                item.on_a11y_action(action, move |_, _, cx| {
                    steps.update(cx, |s, cx| s.step_segment(segment, delta, cx));
                })
            });
        }
        visible = visible.child(item);
    }
    // G22: the up and down buttons step the segment typing goes to. Pointer and touch only: the keys and the segments'
    // own spin button actions cover the keyboard and screen readers, which these two buttons repeat by name.
    if !disabled && stepper {
        let style = look.parts.resolve(FieldPart::Stepper, &[]);
        let button = |delta: i32, toward: Placement, name: SegmentLabel| {
            let (click, steps, focus) = (segments.clone(), segments.clone(), focus_handle.clone());
            let segment = editor.segment;
            let name_id = id.clone();
            div()
                .id(("stepper", delta.unsigned_abs() * 2 + u32::from(delta > 0)))
                .debug_selector(move || format!("{name_id}-stepper-{delta}"))
                .role(Role::Button)
                .aria_label(labels(name))
                .flex()
                .items_center()
                .justify_center()
                .flex_1()
                .w_full()
                .child(triangle(toward, 0., colors.muted_foreground).size(px(8.)))
                // The press stops here (no new selection, no jump to the first segment), and the click steps.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    focus.focus(window, cx);
                })
                .on_click(move |_, _, cx| {
                    click.update(cx, |s, cx| s.step_segment(segment, delta, cx))
                })
                .on_a11y_action(
                    if delta > 0 {
                        AccessibleAction::Increment
                    } else {
                        AccessibleAction::Decrement
                    },
                    move |_, _, cx| steps.update(cx, |s, cx| s.step_segment(segment, delta, cx)),
                )
        };
        let box_id = id.clone();
        visible = visible.child(
            div()
                .debug_selector(move || format!("{box_id}-stepper"))
                .flex()
                .flex_col()
                .ml(size.border_width * 4.)
                .h_full()
                .w(px(16.))
                .child(button(1, Placement::Top, SegmentLabel::Increment))
                .child(button(-1, Placement::Bottom, SegmentLabel::Decrement))
                .refine_style(&style),
        );
    }
    if !disabled {
        let (handler, focus) = (segments.clone(), focus_handle.clone());
        visible = visible.child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    window.handle_input(&focus, ElementInputHandler::new(bounds, handler), cx);
                },
            )
            .absolute()
            .size_full(),
        );
    }

    div()
        .id(id)
        .when_some(look.accessibility_id.clone(), |this, id| {
            this.accessibility_id(id)
        })
        .debug_selector(|| "field".into())
        .role(Role::Group)
        .when_some(look.label.clone(), |this, label| this.aria_label(label))
        .flex()
        .items_center()
        // The hit area is at least the touch-target minimum; the visible box is the medium control.
        .min_h(size.min_touch_target)
        .track_focus(&focus_handle.clone().tab_stop(!disabled))
        .when(!disabled, |this| {
            let keys = segments.clone();
            let press = segments.clone();
            let focus = focus_handle.clone();
            this.key_context(CONTEXT)
                .on_action(move |press: &SegmentKeyPress, window, cx| {
                    keys.update(cx, |s, cx| s.on_key(press, window, cx));
                })
                // A press on the field outside any segment focuses it and selects the first segment.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                    press.update(cx, |s, cx| {
                        let first = s.editor.segments()[0];
                        s.editor.select_segment(first);
                        cx.notify();
                    });
                })
        })
        .child(visible)
        .refine_style(&look.style)
        .a11y_disabled(disabled)
        .into_any_element()
}

/// A themed segmented time field: hours, minutes (and seconds), and AM/PM on a 12-hour clock, each a spin button.
///
/// Focus selects a segment; digits fill it and move on, Up/Down step it, PageUp/PageDown step by more, Home/End go
/// to its ends, Left/Right and Tab move between segments, Backspace resets it. A press on a segment selects it; a
/// second press on AM/PM toggles it. Touch keyboards open in their number layout. Every look is the theme's.
#[derive(IntoElement)]
pub struct TimeField {
    id: ElementId,
    state: Entity<TimeFieldState>,
    look: FieldLook,
}

impl TimeField {
    /// A field showing `state`; `id` keys its element.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TimeFieldState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            look: FieldLook::new(),
        }
    }

    /// The field's accessible name; each segment reads as "`<segment>, <label>`" (React Aria prepends the segment
    /// name, as VoiceOver on iOS does not announce groups).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.look.label = Some(label.into());
        self
    }

    /// Names the segments and AM/PM (English until set): the field's locale.
    pub fn segment_label(mut self, label: impl Fn(SegmentLabel) -> SharedString + 'static) -> Self {
        self.look.labels = Rc::new(label);
        self
    }

    /// What stands between the field's segments (`:` by default), as a caller
    /// showing a time in its own locale may need.
    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.look.separator = Some(separator.into());
        self
    }

    /// Greys the field out, skips it on Tab and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.look.disabled = disabled;
        self
    }

    /// Names the field's accessibility node `id` and its segments `id-hour`, `id-minute`, `id-second`,
    /// `id-period`, for tests and automation.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.look.accessibility_id = Some(id.into());
        self
    }

    /// Styles a part in every state (docs/widgets-styling.md).
    pub fn part(mut self, part: FieldPart, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.look.parts = self.look.parts.part(part, build);
        self
    }

    /// Styles a part while the field or segment is in `state`.
    pub fn part_state(
        mut self,
        part: FieldPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.look.parts = self.look.parts.part_state(part, state, build);
        self
    }

    /// Draws each segment's content (its text until set), as gpui-base's `render_segment` slot; the segment keeps
    /// its spin button semantics, presses and keys.
    pub fn render_segment(
        mut self,
        render: impl Fn(SegmentCell, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.look.segment = Some(Rc::new(render));
        self
    }
}

impl Styled for TimeField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.look.style
    }
}

impl RenderOnce for TimeField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let segments = self.state.read(cx).segments.clone();
        let mut look = self.look;
        look.parts = cx.theme().styles.time_field.then(&look.parts);
        render_segments(self.id, &segments, look, window, cx)
    }
}

pub mod elastic; // the generic date and time fields: a highlight that travels between segments
#[cfg(test)]
mod tests;
