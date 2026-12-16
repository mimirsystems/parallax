// Ported from longbridge/gpui-kit crates/base/src/date_picker.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: the app-owned children, style and test-support observation of the unstyled root, and its own Enter/Escape
// handlers (the foundation's `Popover` and `Modals` own opening, Escape and focus return). Added: `DatePickerState`
// after gpui-kit's styled `crates/component/src/time/date_picker.rs`: the committed value apart from the calendar's
// draft (pushed to the calendar on open and restored on close, so an unfinished range or Escape changes nothing), the
// time of day (`DateTime`, a `TimeField` row in the popup; a day pick keeps it open, a second press on the picked day
// closes it), `cleanable` / `clean` and the Delete/Backspace keys, `DateRangePreset` (single and range; its
// `DateTime` variant left out), `set_year_range`; the trigger as a themed `Button` with gpui-base's combo box role.
// Also added: React Aria's `granularity` (day, hour, minute, second), calendar bounds, the calendar's labels passed
// through, typed entry (`DateEntry::Field`: a `DateField` per end and a `TimeField` beside a calendar button, as the
// APG date picker dialog and React Aria's `DatePicker`), and a bottom sheet on compact touch screens (Flutter's
// `showDatePicker` dialog, React Spectrum's mobile tray) by a visible table.

//! A date picker: a trigger showing the value (or typed date and time segments) and a popover or bottom sheet holding
//! a [`Calendar`] and, with a time granularity, a [`TimeField`]. See docs/widgets-date-picker.md.

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels,
    PointerDevice, Refineable as _, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window,
    accesskit::HasPopup, actions, div, prelude::FluentBuilder as _,
};
use jiff::civil::{self, Time, Weekday};
use parallax_motion::Transition;

use crate::adaptive::{self, OverlayPresentation, OverlaySurface, SizeClass};
use crate::dialog::DialogId;
use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, Calendar, CalendarEvent, CalendarItemKind,
    CalendarState, ControlSize, Customize, Date, DateBounds, DateField, DateFieldEvent,
    DateFieldState, DateOrder, DateTime, HourCycle, Matcher, Modals, MotionTokens, Popover,
    PopoverPart, SegmentLabel, State, StateStyle, StyleSheet, StyledExt as _, TimeField,
    TimeFieldEvent, TimeFieldState, TimePrecision,
};

actions!(
    date_picker,
    [
        /// Delete or Backspace on the trigger: clears a cleanable picker's value.
        Clear
    ]
);

const CONTEXT: &str = "DatePickerTrigger";

/// The trigger's keys (gpui-kit's `Delete` rows); they clear only a [`DatePicker::cleanable`] picker.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("delete", Clear, Some(CONTEXT)),
        KeyBinding::new("backspace", Clear, Some(CONTEXT)),
    ]);
}

/// The smallest unit a picker edits (React Aria's `granularity`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Granularity {
    /// Dates only.
    #[default]
    Day,
    /// A date and the hour.
    Hour,
    /// A date and the time to the minute.
    Minute,
    /// A date and the time to the second.
    Second,
}

impl Granularity {
    /// Granularity → the time field's precision, `None` for dates only. Add a granularity with a row.
    fn precision(self) -> Option<TimePrecision> {
        match self {
            Self::Day => None,
            Self::Hour => Some(TimePrecision::Hour),
            Self::Minute => Some(TimePrecision::Minute),
            Self::Second => Some(TimePrecision::Second),
        }
    }
}

/// Events emitted by [`DatePickerState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DatePickerEvent {
    /// The user committed a value: a picked day, a range's second end, a preset, a typed date, an edited time, or a
    /// clear.
    Change(DateTime),
}

/// What a preset commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatePresetValue {
    /// One date.
    Single(civil::Date),
    /// A range: its start date, then its end date.
    Range(civil::Date, civil::Date),
}

/// A preset shown beside the calendar ("Today", "Last 7 days"): one press commits its value and closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateRangePreset {
    label: SharedString,
    value: DatePresetValue,
}

impl DateRangePreset {
    /// A preset of one date.
    pub fn single(label: impl Into<SharedString>, date: civil::Date) -> Self {
        Self {
            label: label.into(),
            value: DatePresetValue::Single(date),
        }
    }
    /// A preset of a range of dates.
    pub fn range(label: impl Into<SharedString>, start: civil::Date, end: civil::Date) -> Self {
        Self {
            label: label.into(),
            value: DatePresetValue::Range(start, end),
        }
    }
}

/// How the user enters the date (two rows of Flutter's `DatePickerEntryMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateEntry {
    /// A button showing the value opens the calendar.
    #[default]
    Button,
    /// Typed segments (a [`DateField`] per end, a [`TimeField`] with a time granularity) beside a button that opens
    /// the calendar.
    Field,
}

/// Where the calendar shows: by the table below ([`PickerPresentation::Auto`]), or the one the app forces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerPresentation {
    /// By the window's size class and the pointer that opened it (`PRESENTATION`).
    #[default]
    Auto,
    /// A popover anchored to the trigger.
    Popover,
    /// A bottom sheet fitting its content.
    Sheet,
}

/// The surface an open picker shows its calendar in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// A popover anchored to the trigger.
    Popover,
    /// A bottom sheet.
    Sheet,
}

/// Where the open calendar shows: [`Panel`] with the sheet's id, which closes that sheet and no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Showing {
    Popover,
    Sheet(DialogId),
}

/// Where an [`PickerPresentation::Auto`] picker opens in a window `width` wide, opened by touch or not: the shared
/// overlay table (crate::adaptive), whose native row is a bottom sheet here (Flutter's `showDatePicker`, React
/// Spectrum's mobile tray), as the picker has no native form.
fn auto_panel(width: Pixels, touch: bool) -> Panel {
    let device = touch.then_some(PointerDevice::Touch);
    match adaptive::surface(
        OverlayPresentation::Auto,
        SizeClass::from_width(width),
        device,
        false,
    ) {
        OverlaySurface::Popover => Panel::Popover,
        OverlaySurface::Sheet | OverlaySurface::Native => Panel::Sheet,
    }
}

/// A date picker's committed value, open state, the calendar it shows and the fields it types into.
pub struct DatePickerState {
    /// What the app sees; the calendar holds a draft until a pick completes.
    date: Date,
    /// The single date's (or a range start's) time, and a range end's (only [`DatePickerState::set_date_time`] sets
    /// it: a range picker edits dates only, as gpui-kit's).
    time: Time,
    end_time: Time,
    default_time: Time,
    granularity: Granularity,
    hour_cycle: HourCycle,
    calendar: Entity<CalendarState>,
    /// Typed entry: the single date (or a range's start), then a range's end.
    fields: [Entity<DateFieldState>; 2],
    time_field: Entity<TimeFieldState>,
    /// The surface the calendar shows in, `None` while closed.
    open: Option<Showing>,
    date_format: Option<SharedString>,
    /// The trigger's focus unless the app passes its own ([`DatePicker::track_focus`]): where a clear returns focus.
    trigger_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl DatePickerState {
    /// A picker for one date.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Single(None), window, cx)
    }

    /// A picker for a range: it stays open until both ends are picked.
    pub fn range(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_value(Date::Range(None, None), window, cx)
    }

    fn with_value(value: Date, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.apply_date(value);
            calendar
        });
        let fields = [(); 2].map(|_| cx.new(|cx| DateFieldState::new(window, cx)));
        let time_field = cx.new(|cx| TimeFieldState::new(window, cx));
        let mut subscriptions = vec![
            cx.subscribe_in(
                &calendar,
                window,
                |this, _, CalendarEvent::Selected(date): &CalendarEvent, window, cx| {
                    this.picked(*date, window, cx)
                },
            ),
            cx.subscribe(
                &time_field,
                |this, _, TimeFieldEvent::Change(time): &TimeFieldEvent, cx| {
                    this.time = *time;
                    this.emit_change(cx);
                },
            ),
        ];
        for (end, field) in fields.iter().enumerate() {
            subscriptions.push(cx.subscribe(
                field,
                move |this, _, DateFieldEvent::Change(typed): &DateFieldEvent, cx| {
                    this.typed(end, *typed, cx)
                },
            ));
        }
        Self {
            date: value,
            time: Time::midnight(),
            end_time: Time::midnight(),
            default_time: Time::midnight(),
            granularity: Granularity::Day,
            hour_cycle: HourCycle::H23,
            calendar,
            fields,
            time_field,
            open: None,
            date_format: None,
            trigger_focus: cx.focus_handle().tab_stop(true),
            _subscriptions: subscriptions,
        }
    }

    /// How the trigger shows the value: a jiff `strftime` format; until set `%Y-%m-%d`, followed by the time at the
    /// granularity and hour cycle when the picker edits times.
    pub fn date_format(mut self, format: impl Into<SharedString>) -> Self {
        self.date_format = Some(format.into());
        self
    }

    /// The smallest unit the picker edits, [`Granularity::Day`] until set. Finer, a single-date picker shows a time
    /// field (in the popup, or beside typed fields) and reports every edit.
    pub fn granularity(mut self, granularity: Granularity, cx: &mut App) -> Self {
        self.granularity = granularity;
        self.time = self.truncate(self.time);
        self.default_time = self.truncate(self.default_time);
        self.push_time_field(cx);
        self
    }

    /// How the time field counts hours (the locale's clock), [`HourCycle::H23`] until set.
    pub fn hour_cycle(mut self, hour_cycle: HourCycle, cx: &mut App) -> Self {
        self.hour_cycle = hour_cycle;
        self.push_time_field(cx);
        self
    }

    /// The time a date has before the user edits it, and after a clear: `00:00` until set.
    pub fn default_time(mut self, time: Time, cx: &mut App) -> Self {
        self.default_time = self.truncate(time);
        self.time = self.default_time;
        self.end_time = self.default_time;
        self.push_time_field(cx);
        self
    }

    /// The typed fields' segment order ([`DateEntry::Field`]), year-month-day until set: the locale's.
    pub fn date_order(self, order: DateOrder, cx: &mut App) -> Self {
        for field in &self.fields {
            field.update(cx, |field, cx| field.set_order(order, cx));
        }
        self
    }

    /// Disables dates; [`DatePickerState::bounds`] limits navigation to a minimum and a maximum as well.
    pub fn disabled_matcher(self, matcher: impl Into<Matcher>, cx: &mut App) -> Self {
        let matcher = Rc::new(matcher.into());
        self.calendar.update(cx, |calendar, _| {
            calendar.set_disabled_matcher_shared(Some(matcher))
        });
        self
    }

    /// The first and last selectable day: the calendar stops paging at them and typed dates outside are refused.
    pub fn bounds(self, bounds: DateBounds, cx: &mut App) -> Self {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_bounds(bounds, cx));
        self
    }

    /// Changes the first and last selectable day.
    pub fn set_bounds(&mut self, bounds: DateBounds, cx: &mut Context<Self>) {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_bounds(bounds, cx));
        cx.notify();
    }

    /// The years the calendar's year view offers, end exclusive; 50 years either side of today until set.
    pub fn set_year_range(&mut self, range: (i32, i32), cx: &mut Context<Self>) {
        self.calendar
            .update(cx, |calendar, cx| calendar.set_year_range(range, cx));
    }

    /// The date part of the value.
    pub fn date(&self) -> Date {
        self.date
    }

    /// The value: the date with its time of day.
    pub fn date_time(&self) -> DateTime {
        match self.date {
            Date::Single(date) => DateTime::Single(date.map(|d| d.to_datetime(self.time))),
            Date::Range(start, end) => DateTime::Range(
                start.map(|d| d.to_datetime(self.time)),
                end.map(|d| d.to_datetime(self.end_time)),
            ),
        }
    }

    /// Sets the date, keeping the time of day, without emitting [`DatePickerEvent::Change`] (unless the bounds or
    /// the matcher refuse it).
    pub fn set_date(&mut self, date: impl Into<Date>, _: &mut Window, cx: &mut Context<Self>) {
        if self.apply_date(date.into(), cx) {
            cx.notify();
        }
    }

    /// Applies `date` unless the bounds or the matcher refuse it; the caller notifies.
    fn apply_date(&mut self, date: Date, cx: &mut Context<Self>) -> bool {
        if self
            .calendar
            .update(cx, |calendar, _| calendar.apply_date(date))
        {
            self.date = date;
            self.push_fields(cx);
            true
        } else {
            false
        }
    }

    /// Sets the date and the time of day without emitting [`DatePickerEvent::Change`]. A date the bounds or the
    /// matcher refuse leaves the time as it is: the value changes whole or not at all.
    pub fn set_date_time(
        &mut self,
        value: impl Into<DateTime>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.into();
        let start = value.start().map_or(self.default_time, |v| v.time());
        let time = self.truncate(start);
        let end_time = self.truncate(value.end().map_or(start, |v| v.time()));
        if !self.apply_date(value.date(), cx) {
            return;
        }
        self.time = time;
        self.end_time = end_time;
        self.push_time_field(cx);
        cx.notify();
    }

    /// The calendar the popup shows.
    pub fn calendar(&self) -> &Entity<CalendarState> {
        &self.calendar
    }

    /// The typed fields: the single date (or a range's start), then a range's end.
    pub fn fields(&self) -> &[Entity<DateFieldState>; 2] {
        &self.fields
    }

    /// The time field (in the popup, or beside typed fields) of a picker with a time granularity.
    pub fn time_field(&self) -> &Entity<TimeFieldState> {
        &self.time_field
    }

    /// Whether the calendar is showing.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Where the calendar shows while open.
    pub fn panel(&self) -> Option<Panel> {
        self.open.map(|showing| match showing {
            Showing::Popover => Panel::Popover,
            Showing::Sheet(_) => Panel::Sheet,
        })
    }

    /// Opens or closes the popover. Opening shows the committed value's month with the keyboard day on it; closing
    /// without a complete pick (Escape, a press outside) puts the committed value back into the calendar.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.show(open.then_some(Showing::Popover), cx);
    }

    fn show(&mut self, open: Option<Showing>, cx: &mut Context<Self>) {
        let date = self.date;
        self.calendar.update(cx, |calendar, _| {
            calendar.set_draft(date);
            if open.is_some() {
                calendar.reset_cursor();
            }
        });
        self.open = open;
        cx.notify();
    }

    /// Closes whichever surface shows the calendar.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Showing::Sheet(id)) = self.open {
            // By its id: a dialog may have opened over the sheet.
            Modals::close_id(id, window, cx).ok();
        }
        self.show(None, cx);
    }

    /// Empties the value and emits [`DatePickerEvent::Change`] (gpui-kit's `clean`); nothing when already empty.
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.date.is_some() || self.fields.iter().any(|f| !f.read(cx).is_empty(cx)) {
            let empty = match self.date {
                Date::Single(_) => Date::Single(None),
                Date::Range(..) => Date::Range(None, None),
            };
            self.time = self.default_time;
            self.end_time = self.default_time;
            self.push_time_field(cx);
            self.commit(empty, cx);
            self.close(window, cx);
        }
    }

    /// Whether the popup edits a time of day: a time granularity on a single-date picker (gpui-kit's rule).
    fn edits_time(&self) -> Option<TimePrecision> {
        self.granularity
            .precision()
            .filter(|_| self.date.is_single())
    }

    fn truncate(&self, time: Time) -> Time {
        self.granularity
            .precision()
            .map_or(time, |precision| precision.truncate(time))
    }

    /// The display format: the app's, else the date and, when the picker edits times, the time.
    fn display_format(&self) -> SharedString {
        match (&self.date_format, self.edits_time()) {
            (Some(format), _) => format.clone(),
            (None, Some(precision)) => {
                format!("%Y-%m-%d {}", precision.format(self.hour_cycle)).into()
            }
            (None, None) => "%Y-%m-%d".into(),
        }
    }

    /// Pushes the granularity, clock and time into the time field (its edits flow back by its event).
    fn push_time_field(&mut self, cx: &mut App) {
        let precision = self.granularity.precision().unwrap_or_default();
        let (hour_cycle, time) = (self.hour_cycle, self.time);
        self.time_field.update(cx, |field, cx| {
            field.set_precision_hour_cycle(precision, hour_cycle, cx);
            field.replace_time(time, cx);
        });
    }

    /// A complete pick in the calendar. With a time to edit the popup stays open for it, and a second press on the
    /// picked day closes it (gpui-kit); otherwise the pick commits and closes.
    fn picked(&mut self, date: Date, window: &mut Window, cx: &mut Context<Self>) {
        if self.edits_time().is_some() {
            if date == self.date {
                self.close(window, cx);
            } else {
                self.commit(date, cx);
            }
        } else {
            self.commit(date, cx);
            self.close(window, cx);
        }
    }

    fn select_preset(
        &mut self,
        value: DatePresetValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = match value {
            DatePresetValue::Single(day) => Date::Single(Some(day)),
            DatePresetValue::Range(start, end) => Date::Range(Some(start), Some(end)),
        };
        if self.allows(date, cx) {
            self.commit(date, cx);
            self.close(window, cx);
        }
    }

    /// Whether `date` may be committed: complete (or empty), each end selectable, a range in order.
    fn allows(&self, date: Date, cx: &App) -> bool {
        let calendar = self.calendar.read(cx);
        let ends = [date.start(), date.end()];
        let ordered = !matches!(date, Date::Range(Some(a), Some(b)) if a > b);
        ordered && ends.iter().flatten().all(|d| calendar.is_selectable(d))
    }

    /// A typed field changed: commits the date it completes, if allowed; empties the value once its fields are empty.
    fn typed(&mut self, end: usize, typed: Option<civil::Date>, cx: &mut Context<Self>) {
        let other = self.fields[1 - end].read(cx).date(cx);
        let next = match (self.date, end, typed) {
            (Date::Single(_), _, typed) => Date::Single(typed),
            (Date::Range(..), 0, typed) => Date::Range(typed, other),
            (Date::Range(..), _, typed) => Date::Range(other, typed),
        };
        let empty = self.fields.iter().all(|f| f.read(cx).is_empty(cx));
        if next.is_complete() && next != self.date && self.allows(next, cx) {
            self.set_committed(next, cx);
        } else if empty && self.date.is_some() {
            let cleared = match self.date {
                Date::Single(_) => Date::Single(None),
                Date::Range(..) => Date::Range(None, None),
            };
            self.set_committed(cleared, cx);
        }
        cx.notify();
    }

    /// Commits `date` without pushing it back into the typed fields (that would drop a half-typed segment).
    fn set_committed(&mut self, date: Date, cx: &mut Context<Self>) {
        self.date = date;
        self.calendar
            .update(cx, |calendar, _| calendar.set_draft(date));
        cx.emit(DatePickerEvent::Change(self.date_time()));
    }

    fn commit(&mut self, date: Date, cx: &mut Context<Self>) {
        self.set_committed(date, cx);
        self.push_fields(cx);
        cx.notify();
    }

    /// Reports a time edit once there is a date to carry it.
    fn emit_change(&mut self, cx: &mut Context<Self>) {
        if self.date.is_complete() {
            cx.emit(DatePickerEvent::Change(self.date_time()));
        }
        cx.notify();
    }

    fn push_fields(&mut self, cx: &mut Context<Self>) {
        let (start, end) = (self.date.start(), self.date.end());
        let [first, second] = self.fields.clone();
        first.update(cx, |f, cx| f.set_date(start, cx));
        second.update(cx, |f, cx| f.set_date(end, cx));
    }

    /// Whether field `end` holds a complete date the picker refuses (outside the bounds, disabled, out of order).
    fn typed_invalid(&self, end: usize, cx: &App) -> bool {
        let Some(typed) = self.fields[end].read(cx).date(cx) else {
            return false;
        };
        let candidate = match (self.date, end) {
            (Date::Single(_), _) => Date::Single(Some(typed)),
            (Date::Range(..), 0) => Date::Range(Some(typed), self.fields[1].read(cx).date(cx)),
            (Date::Range(..), _) => Date::Range(self.fields[0].read(cx).date(cx), Some(typed)),
        };
        !self.allows(candidate, cx)
    }
}

impl Focusable for DatePickerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.trigger_focus.clone()
    }
}

impl EventEmitter<DatePickerEvent> for DatePickerState {}

impl Render for DatePickerState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

type Labeler = Rc<dyn Fn(CalendarItemKind, i32) -> SharedString>;
type DayNamer = Rc<dyn Fn(civil::Date) -> SharedString>;
type SegmentLabeler = Rc<dyn Fn(SegmentLabel) -> SharedString>;
type ValueSlot = Rc<dyn Fn(DateTime, &mut Window, &mut App) -> AnyElement>;
type FieldCustomizer = Rc<dyn Fn(DateField) -> DateField>;
type CalendarCustomizer = Rc<dyn Fn(Calendar) -> Calendar>;
type TimeCustomizer = Rc<dyn Fn(TimeField) -> TimeField>;

/// The pieces a date picker draws itself, for [`DatePicker::part`] and [`DatePicker::part_state`]
/// (docs/widgets-styling.md). The calendar and the typed fields take their own parts through
/// [`DatePicker::calendar`], [`DatePicker::field`] and [`DatePicker::time_field`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DatePickerPart {
    /// The trigger button's visible box ([`DateEntry::Button`]); `Selected` while the calendar shows, `Disabled`.
    Trigger,
    /// The calendar button beside typed fields ([`DateEntry::Field`]).
    CalendarButton,
    /// The clear button.
    ClearButton,
    /// A preset button.
    Preset,
    /// The popover's panel around the calendar and presets.
    Surface,
    /// The time row under the calendar (its label and field).
    TimeRow,
}

/// The transitions a date picker runs; defaults from `theme.motion`. Change them with [`DatePicker::motion`]; the
/// calendar's month change is [`CalendarMotion::page`](crate::CalendarMotion), through [`DatePicker::calendar`]; the
/// bottom sheet moves by the dialog's motion.
#[derive(Clone)]
#[non_exhaustive]
pub struct DatePickerMotion {
    /// The popover fading in (`theme.motion.open`).
    pub open: Transition,
    /// The popover fading out (`theme.motion.close`).
    pub close: Transition,
}

impl DatePickerMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            open: motion.open.clone(),
            close: motion.close.clone(),
        }
    }

    /// Fades the popover in with `transition`.
    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    /// Fades the popover out with `transition`.
    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }
}

/// What the popover or sheet shows: presets, the calendar and, with a time to edit, the time row. Built at each
/// render and kept by the sheet, which draws it again on every frame.
struct PanelContent {
    state: Entity<DatePickerState>,
    calendar: Entity<CalendarState>,
    months: usize,
    first_day: Weekday,
    calendar_id: Option<SharedString>,
    calendar_label: Option<Labeler>,
    day_name: Option<DayNamer>,
    calendar_customizer: Option<CalendarCustomizer>,
    presets: Vec<(DateRangePreset, Option<SharedString>)>,
    parts: StyleSheet<DatePickerPart>,
    /// The time field, its row label and id, when the popup edits a time.
    time: Option<(Entity<TimeFieldState>, SharedString, Option<SharedString>)>,
    time_customizer: Option<TimeCustomizer>,
    label: SharedString,
}

impl PanelContent {
    fn render(&self, cx: &App) -> AnyElement {
        let calendar = Calendar::new("calendar", &self.calendar)
            .number_of_months(self.months)
            .first_day_of_week(self.first_day)
            .when_some(self.calendar_id.clone(), |this, id| {
                this.accessibility_id(id)
            })
            .when_some(self.calendar_label.clone(), |this, label| {
                this.label(move |kind, value| label(kind, value))
            })
            .when_some(self.day_name.clone(), |this, name| {
                this.day_name(move |date| name(date))
            });
        let calendar = match &self.calendar_customizer {
            Some(build) => build(calendar),
            None => calendar,
        };
        let theme = cx.theme();
        let gap = theme.size.overlay_padding;
        let presets = self.presets.iter().enumerate().map(|(n, (preset, id))| {
            let picker = self.state.clone();
            let value = preset.value;
            Button::new(("preset", n))
                .parts(
                    self.parts
                        .forward(DatePickerPart::Preset, ButtonPart::Surface),
                )
                .debug_selector(move || format!("date-picker-preset-{n}"))
                .when_some(id.clone(), |this, id| this.accessibility_id(id))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(preset.label.clone())
                .child(preset.label.clone())
                .on_click(move |_, window, cx| {
                    picker.update(cx, |p, cx| p.select_preset(value, window, cx));
                })
        });
        let time_row = self.time.clone().map(|(field, row_label, id)| {
            let field = TimeField::new("time", &field)
                .label(self.label.clone())
                .when_some(id, |this, id| this.accessibility_id(id));
            let field = match &self.time_customizer {
                Some(build) => build(field),
                None => field,
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(gap)
                .pt(gap / 2.)
                .border_t(theme.size.border_width)
                .border_color(theme.colors.border)
                .child(
                    div()
                        .text_color(theme.colors.muted_foreground)
                        .child(row_label),
                )
                .child(field)
                .refine_style(&self.parts.resolve(DatePickerPart::TimeRow, &[]))
        });
        div()
            .flex()
            .gap(gap)
            .child(div().flex().flex_col().gap(gap / 2.).children(presets))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(gap / 2.)
                    .child(calendar)
                    .children(time_row),
            )
            .into_any_element()
    }
}

/// A date picker: a combo box trigger showing the value (or the placeholder) and, while open, a popover dialog (or a
/// bottom sheet on a compact touch screen) with the calendar and, with a time granularity, the time. Click, tap,
/// Enter or Space on the trigger opens it and focuses the calendar's keyboard day; a complete pick or a preset
/// commits and closes it, Escape closes it unchanged; both give focus back to the trigger. With [`DateEntry::Field`]
/// the date (and time) is also typed into segments beside a calendar button.
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    placeholder: SharedString,
    label: SharedString,
    clear_label: SharedString,
    time_label: SharedString,
    disabled: bool,
    cleanable: bool,
    entry: DateEntry,
    presentation: PickerPresentation,
    presets: Vec<DateRangePreset>,
    number_of_months: usize,
    first_day_of_week: Weekday,
    calendar_label: Option<Labeler>,
    day_name: Option<DayNamer>,
    segment_label: Option<SegmentLabeler>,
    accessibility_id: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    style: StyleRefinement,
    parts: StyleSheet<DatePickerPart>,
    motion: Option<Customize<DatePickerMotion>>,
    value: Option<ValueSlot>,
    calendar: Option<CalendarCustomizer>,
    field: Option<FieldCustomizer>,
    time_field: Option<TimeCustomizer>,
}

impl DatePicker {
    /// A picker showing `state` behind a button, one month, weeks starting on Sunday; `id` keys its element.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DatePickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            placeholder: text(Text::SelectDate).into(),
            label: text(Text::ChooseDate).into(),
            clear_label: text(Text::Clear).into(),
            time_label: text(Text::Time).into(),
            disabled: false,
            cleanable: false,
            entry: DateEntry::Button,
            presentation: PickerPresentation::Auto,
            presets: Vec::new(),
            number_of_months: 1,
            first_day_of_week: Weekday::Sunday,
            calendar_label: None,
            day_name: None,
            segment_label: None,
            accessibility_id: None,
            focus_handle: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            value: None,
            calendar: None,
            field: None,
            time_field: None,
        }
    }

    /// Styles a part in every state (docs/widgets-styling.md).
    pub fn part(
        mut self,
        part: DatePickerPart,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, build);
        self
    }

    /// Styles a part while it is in `state`.
    pub fn part_state(
        mut self,
        part: DatePickerPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, build);
        self
    }

    /// Changes the popover's transitions.
    pub fn motion(
        mut self,
        build: impl Fn(DatePickerMotion) -> DatePickerMotion + 'static,
    ) -> Self {
        self.motion = Some(Rc::new(build));
        self
    }

    /// Draws the trigger's content from the committed value (the formatted value or the placeholder until set).
    pub fn value(
        mut self,
        render: impl Fn(DateTime, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.value = Some(Rc::new(render));
        self
    }

    /// Customises the popup's calendar: its parts, motion, day slot (see [`Calendar`]).
    pub fn calendar(mut self, build: impl Fn(Calendar) -> Calendar + 'static) -> Self {
        self.calendar = Some(Rc::new(build));
        self
    }

    /// Customises the typed fields ([`DateEntry::Field`]): their parts and segment slot (see [`DateField`]).
    pub fn field(mut self, build: impl Fn(DateField) -> DateField + 'static) -> Self {
        self.field = Some(Rc::new(build));
        self
    }

    /// Customises the time field: its parts, segment slot and labels (see [`TimeField`]).
    pub fn time_field(mut self, build: impl Fn(TimeField) -> TimeField + 'static) -> Self {
        self.time_field = Some(Rc::new(build));
        self
    }

    /// What the trigger shows while there is no complete value.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The accessible name of the trigger (followed by its value), of the popup's dialog, and of the fields.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Greys the trigger out and keeps the calendar closed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a clear button while there is a value, and lets Delete or Backspace on the trigger clear it
    /// (gpui-kit's `cleanable`). Off until set: a required date has no way to empty it.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// The clear button's accessible name, "Clear" until set: the picker's locale.
    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }

    /// The time row's label in the popup, "Time" until set: the picker's locale.
    pub fn time_label(mut self, label: impl Into<SharedString>) -> Self {
        self.time_label = label.into();
        self
    }

    /// Presets shown beside the calendar ("Today", "Last 7 days"); one press commits and closes.
    pub fn presets(mut self, presets: impl IntoIterator<Item = DateRangePreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// How the date is entered: a button (until set) or typed segments with a calendar button.
    pub fn entry(mut self, entry: DateEntry) -> Self {
        self.entry = entry;
        self
    }

    /// Where the calendar shows: by the window and pointer (`Auto`, until set), or always a popover or a sheet.
    pub fn presentation(mut self, presentation: PickerPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Draws the calendar with `count` months side by side (at least 1).
    pub fn number_of_months(mut self, count: usize) -> Self {
        self.number_of_months = count.max(1);
        self
    }

    /// The trigger's focus handle, owned by the app (gpui-base's `DatePicker::new` takes one), so it can focus the
    /// trigger itself.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// The weekday the calendar's weeks start on (default Sunday).
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }

    /// Names the calendar's items (see [`Calendar::label`]): the picker's locale.
    pub fn calendar_label(
        mut self,
        label: impl Fn(CalendarItemKind, i32) -> SharedString + 'static,
    ) -> Self {
        self.calendar_label = Some(Rc::new(label));
        self
    }

    /// Names the calendar's day cells (see [`Calendar::day_name`]).
    pub fn day_name(mut self, name: impl Fn(civil::Date) -> SharedString + 'static) -> Self {
        self.day_name = Some(Rc::new(name));
        self
    }

    /// Names the typed fields' segments (see [`DateField::segment_label`]).
    pub fn segment_label(mut self, label: impl Fn(SegmentLabel) -> SharedString + 'static) -> Self {
        self.segment_label = Some(Rc::new(label));
        self
    }

    /// Names the trigger's accessibility node `id`, the calendar's `id-calendar` (see
    /// [`Calendar::accessibility_id`]), the clear button `id-clear`, presets `id-preset-<n>`, the time field
    /// `id-time`, the sheet `id-sheet`, and with typed entry the fields `id-field` / `id-field-end` (see
    /// [`DateField::accessibility_id`]), for tests and automation.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DatePicker {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.date_picker.then(&self.parts);
        let gap = cx.theme().size.control(ControlSize::Medium).gap;
        let motion = DatePickerMotion::from_theme(&cx.theme().motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let picker = self.state.read(cx);
        let value = picker.date;
        let value_time = picker.date_time();
        let edits_time = picker.edits_time().is_some();
        let shown = value_time
            .format(&picker.display_format())
            .unwrap_or(self.placeholder.clone());
        let trigger_content = match &self.value {
            Some(slot) => slot(value_time, window, cx),
            None => shown.clone().into_any_element(),
        };
        let picker = self.state.read(cx);
        let calendar = picker.calendar.clone();
        let open = picker.open.filter(|_| !self.disabled);
        let trigger_focus = self
            .focus_handle
            .clone()
            .unwrap_or_else(|| picker.trigger_focus.clone());
        let invalid = [0, 1].map(|end| picker.typed_invalid(end, cx));
        let fields = picker.fields.clone();
        let time_field = picker.time_field.clone();
        let focus = calendar.read(cx).focus_handle.clone();
        let sub_id = |suffix: &str| -> Option<SharedString> {
            self.accessibility_id
                .as_ref()
                .map(|id| format!("{id}-{suffix}").into())
        };
        let clear_state = self.state.clone();
        let clear_focus = trigger_focus.clone();
        let cleanable = self.cleanable && !self.disabled;
        let clear = Rc::new(move |window: &mut Window, cx: &mut App| {
            clear_state.update(cx, |state, cx| state.clear(window, cx));
            clear_focus.focus(window, cx);
        });

        let parts = &self.parts;
        let trigger = match self.entry {
            DateEntry::Button => Button::new("trigger")
                .parts(parts.forward(DatePickerPart::Trigger, ButtonPart::Surface))
                .debug_selector(|| "date-picker-trigger".into())
                .when_some(self.accessibility_id.clone(), |this, id| {
                    this.accessibility_id(id)
                })
                .role(Role::ComboBox)
                .accessibility_label(format!("{}, {shown}", self.label))
                .child(trigger_content),
            // The calendar button; the fields sit beside it.
            DateEntry::Field => Button::new("trigger")
                .parts(parts.forward(DatePickerPart::CalendarButton, ButtonPart::Surface))
                .debug_selector(|| "date-picker-trigger".into())
                .when_some(sub_id("button"), |this, id| this.accessibility_id(id))
                .variant(ButtonVariant::Ghost)
                .accessibility_label(self.label.clone())
                .child("▾"),
        }
        .track_focus(&trigger_focus)
        // Says the trigger opens a dialog (APG date picker dialog; patch 0108).
        .aria_has_popup(HasPopup::Dialog)
        .disabled(self.disabled)
        .when(cleanable, |this| {
            let clear = clear.clone();
            this.key_context(CONTEXT)
                .on_action(move |_: &Clear, window, cx| clear(window, cx))
        })
        // The popup opens on the press (mouse, a tap through touch to mouse, a screen reader's click, which GPUI
        // sends as a press and release) and on Enter or Space; this handler only gives the trigger its Click action
        // in the accessibility tree.
        .on_click(|_, _, _| {});

        let surface = parts.resolve(DatePickerPart::Surface, &[]);
        let typed_time = edits_time && self.entry == DateEntry::Field;
        let content = Rc::new(PanelContent {
            state: self.state.clone(),
            calendar,
            months: self.number_of_months,
            first_day: self.first_day_of_week,
            calendar_id: sub_id("calendar"),
            calendar_label: self.calendar_label.clone(),
            day_name: self.day_name.clone(),
            calendar_customizer: self.calendar.clone(),
            presets: self
                .presets
                .iter()
                .enumerate()
                .map(|(n, preset)| (preset.clone(), sub_id(&format!("preset-{n}"))))
                .collect(),
            parts: self.parts,
            // Typed entry shows the time beside the date fields instead.
            time: (edits_time && !typed_time)
                .then(|| (time_field.clone(), self.time_label.clone(), sub_id("time"))),
            time_customizer: self.time_field.clone(),
            label: self.label.clone(),
        });
        let parts = &content.parts;
        let state = self.state.clone();
        let presentation = self.presentation;
        let (sheet_label, sheet_id) = (self.label.clone(), sub_id("sheet"));
        let sheet_content = content.clone();
        let sheet_trigger = trigger_focus.clone();
        let popover = Popover::new(self.id.clone())
            .accessibility_label(self.label.clone())
            .part(PopoverPart::Surface, move |mut s| {
                s.style().refine(&surface);
                s
            })
            .motion(move |m| m.open(motion.open.clone()).close(motion.close.clone()))
            .open(open == Some(Showing::Popover))
            .on_open_change(move |open, window, cx| {
                let panel = match presentation {
                    PickerPresentation::Popover => Panel::Popover,
                    PickerPresentation::Sheet => Panel::Sheet,
                    // The window's last input stands for the opening device: the popover may announce its opening
                    // outside the press that caused it.
                    PickerPresentation::Auto => {
                        auto_panel(window.viewport_size().width, window.last_input_was_touch())
                    }
                };
                match (*open, panel) {
                    (false, _) => state.update(cx, |state, cx| state.show(None, cx)),
                    (true, Panel::Popover) => {
                        state.update(cx, |state, cx| state.show(Some(Showing::Popover), cx))
                    }
                    (true, Panel::Sheet) => open_sheet(
                        &state,
                        &sheet_content,
                        &sheet_label,
                        &sheet_id,
                        &sheet_trigger,
                        window,
                        cx,
                    ),
                }
            })
            .track_focus(&focus)
            .trigger(trigger)
            .content({
                let content = content.clone();
                move |_, _, cx| content.render(cx)
            });

        let clear_button = (cleanable && value.is_some()).then(|| {
            Button::new("clear")
                .parts(parts.forward(DatePickerPart::ClearButton, ButtonPart::Surface))
                .debug_selector(|| "date-picker-clear".into())
                .when_some(sub_id("clear"), |this, id| this.accessibility_id(id))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .accessibility_label(self.clear_label.clone())
                .child("×")
                .on_click(move |_, window, cx| clear(window, cx))
        });

        let field = |end: usize, id: Option<SharedString>| {
            let field = DateField::new(("field", end), &fields[end])
                .label(self.label.clone())
                .disabled(self.disabled)
                .invalid(invalid[end])
                .when_some(id, |this, id| this.accessibility_id(id))
                .when_some(self.segment_label.clone(), |this, label| {
                    this.segment_label(move |text| label(text))
                });
            match &self.field {
                Some(build) => build(field),
                None => field,
            }
        };
        let time = typed_time.then(|| {
            let field = TimeField::new("time", &time_field)
                .label(self.label.clone())
                .disabled(self.disabled)
                .when_some(sub_id("time"), |this, id| this.accessibility_id(id));
            match &self.time_field {
                Some(build) => build(field),
                None => field,
            }
        });
        let typed = (self.entry == DateEntry::Field).then(|| {
            div()
                .flex()
                .items_center()
                .gap(gap)
                .child(field(0, sub_id("field")))
                .when(!value.is_single(), |this| {
                    this.child("–").child(field(1, sub_id("field-end")))
                })
                .children(time)
        });

        div()
            .id(self.id)
            .debug_selector(|| "date-picker".into())
            .when(self.entry == DateEntry::Field, |this| {
                this.role(Role::Group)
                    .aria_label(self.label.clone())
                    .when_some(self.accessibility_id.clone(), |this, id| {
                        this.accessibility_id(id)
                    })
            })
            .flex()
            .items_center()
            .gap(gap)
            .children(typed)
            .child(popover)
            .children(clear_button)
            .refine_style(&self.style)
    }
}

/// Opens the calendar in a bottom sheet that fits its content (the dialog lane's `Modals`); closing it any way (a
/// pick, a drag, the scrim, Escape) puts the committed value back into the calendar.
fn open_sheet(
    state: &Entity<DatePickerState>,
    content: &Rc<PanelContent>,
    label: &SharedString,
    id: &Option<SharedString>,
    trigger: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    // The sheet gives focus back to whatever had it when it opened: the trigger, not the calendar the popover's press
    // may have focused.
    trigger.focus(window, cx);
    let content = content.clone();
    let closed = state.clone();
    let opened = adaptive::open_sheet(
        Some(label.clone()),
        id.clone(),
        move |_, cx| vec![content.render(cx)],
        move |_, cx| closed.update(cx, |state, cx| state.show(None, cx)),
        window,
        cx,
    );
    // Without a `Root` there is no sheet: the popover stands in.
    let panel = match opened {
        Some(id) => Showing::Sheet(id),
        None => Showing::Popover,
    };
    state.update(cx, |state, cx| state.show(Some(panel), cx));
    // The sheet takes focus to its first control; the calendar's keyboard day is the one the keys need.
    let focus = state.read(cx).calendar.read(cx).focus_handle.clone();
    focus.focus(window, cx);
}

pub mod elastic; // the generic date picker: the field morphs into the calendar
#[cfg(test)]
mod tests;
