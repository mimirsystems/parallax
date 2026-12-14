// Ported from flutter/flutter packages/flutter/lib/src/material/time_picker.dart @ 3.50.1. Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Kept: `_Dial`'s angle and time maths (`_getThetaForTime`, `_getTimeForTheta`, `_getRadiusForTime`,
// `_updateThetaForPan`, `_nearest`, `_animateTo`'s start and its `_kDialAnimateDuration` on `standardEasing`), its
// pan and tap (a tap rounds minutes to five, a pan or a tap in hour mode then switches to minutes:
// `_TimePickerState._handleHourSelected`), the label rings (`_amHours`, `_twentyFourHours` with M3's inner ring, the
// minute markers), `_DialPainter`'s radii and its dot between labels, `_DialHourControl`'s and `_DialMinuteControl`'s
// steps and semantics (value, increase, decrease), `_DayPeriodControl._togglePeriod`, the header's time label, and
// the M3 defaults' sizes (`_TimePickerDefaultsM3`: dial 256, selector 48, centre 8, hand 2, hour and minute boxes
// 96 × 80, period 52 × 80).
//
// Dropped: the dialog, its input mode and entry-mode toggle (`TimePickerDialog`, `_TimePickerInput`, the double taps
// into input mode), landscape, the M2 dial (`_HourDialType.twentyFourHour`, `_twentyFourHoursM2`), haptics
// (`_vibrate`), restoration, locale time formats (`TimeOfDayFormat`: the separator is ':' and AM/PM follows the
// minutes), the colours and text styles (the theme's tokens and sheet). Added: arrow (mirrored right to left), Page
// Up/Down, Home/End and Enter keys on the dial (React Aria's page steps, shared with `TimeField`, and its slider's
// Home/End), the dial as a slider node.

//! A Material 3 time picker dial: the hour and minute toggles, AM/PM and the clock face, picked by tap, drag or keys.
//! See docs/widgets-time-dial.md.

use std::{f64::consts::PI, rc::Rc};

use gpui::{
    AccessibleAction, App, Context, ElementId, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, TouchDragEvent, TouchDragStart,
    TouchPhase, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use jiff::civil::Time;
use parallax_motion::{Motion, Transition};

use crate::{
    ActiveTheme as _, Button, ButtonPart, ButtonVariant, HourCycle, LayoutDirection, MotionTokens,
    Segment, State, StyleSheet, StyledExt as _,
    layout_direction::Mirror,
    measure::measure,
    part_draw::{ring_style, solid_background, stroke_polyline},
    part_style::{apply_part, ring_and_press},
    pointer::{Holder, MOUSE_SLOP},
    theme_text::Typeset as _,
    time_field::hour_of_period,
    toggle_control::touch_drag_layer,
};

/// `_kTwoPi`.
const TWO_PI: f64 = 2. * PI;
/// `_kTimePickerInnerDialOffset`: how far inside the outer labels the 24-hour inner ring sits.
const INNER_DIAL_OFFSET: f64 = 28.;
/// `_kTimePickerDialMinRadius`.
const DIAL_MIN_RADIUS: f64 = 50.;
/// `_kTimePickerDialPadding`: the outer labels' distance in from the dial's edge.
const DIAL_PADDING: f64 = 28.;
/// `_TimePickerDefaultsM3.dialSize`.
const DIAL_SIZE: f32 = 256.;
/// `_TimePickerDefaultsM3.dotRadius`: the selector's radius (48 / 2); a label's box is the selector's size.
const DOT_RADIUS: f32 = 24.;
/// `_TimePickerDefaultsM3.centerRadius` (8 / 2).
const CENTER_RADIUS: f32 = 4.;
/// `_TimePickerDefaultsM3.handWidth`.
const HAND_WIDTH: f32 = 2.;
/// `_TimePickerDefaultsM3.hourMinuteSize` and `dayPeriodPortraitSize`.
const HOUR_MINUTE_SIZE: (f32, f32) = (96., 80.);
const DAY_PERIOD_SIZE: (f32, f32) = (52., 80.);
/// The header row's gap and the separator's width (`_DialTimePickerHeader`'s `spacing: 12`, `_TimeSelectorSeparator`).
const HEADER_SPACING: f32 = 12.;
const SEPARATOR_WIDTH: f32 = 24.;
/// The dial's padding under the header (`_TimePickerState.build`'s portrait `dialPadding`: 36 less half of
/// 2 × kMinInteractiveDimension − 80).
const DIAL_TOP: f32 = 28.;

/// Whether the dial picks the hour or the minute (Flutter's `_HourMinuteMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DialMode {
    /// The hour: 12 on a 12-hour clock, 24 on two rings on a 24-hour clock.
    #[default]
    Hour,
    /// The minute, labelled every five.
    Minute,
}

/// What a [`TimeDial`] asks its labeler to name ([`TimeDial::labels`]); English (Flutter's `MaterialLocalizations`)
/// until set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeDialLabel {
    /// The hour toggle's and the hour dial's name: "Select hours" (`timePickerHourModeAnnouncement`).
    HourModeAnnouncement,
    /// The minute toggle's and the minute dial's name: "Select minutes" (`timePickerMinuteModeAnnouncement`).
    MinuteModeAnnouncement,
    /// "AM" (`anteMeridiemAbbreviation`).
    AnteMeridiem,
    /// "PM" (`postMeridiemAbbreviation`).
    PostMeridiem,
}

type Labeler = Rc<dyn Fn(TimeDialLabel) -> SharedString>;

fn english(label: TimeDialLabel) -> SharedString {
    match label {
        TimeDialLabel::HourModeAnnouncement => "Select hours",
        TimeDialLabel::MinuteModeAnnouncement => "Select minutes",
        TimeDialLabel::AnteMeridiem => "AM",
        TimeDialLabel::PostMeridiem => "PM",
    }
    .into()
}

/// A time dial's pieces, for [`TimeDial::part`]; `theme.styles.time_dial` styles them for every dial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeDialPart {
    /// The whole picker: the header over the dial.
    Root,
    /// The row of the hour and minute toggles, the separator and AM/PM.
    Header,
    /// The hour toggle (forwarded to its button's `Surface`; `Selected` in hour mode).
    HourToggle,
    /// The ':' between the toggles.
    Separator,
    /// The minute toggle (forwarded to its button's `Surface`; `Selected` in minute mode).
    MinuteToggle,
    /// Each of AM and PM (forwarded to its button's `Surface`; `Selected` on the current period).
    Period,
    /// The clock face: its fill, size and corners; `Pressed` while picked, `FocusVisible` with keyboard focus.
    Face,
    /// Each label on the face, a box the selector's size centred on its place.
    Number,
    /// The labels under the selector, clipped to it.
    SelectedNumber,
    /// The selector: the circle at the hand's end.
    Selector,
    /// The line from the centre to the selector: its background colours it.
    Hand,
    /// The dot at the centre.
    Centre,
}

/// The transitions a time dial runs. Change them with [`TimeDial::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct TimeDialMotion {
    /// The hand turning to a picked value or the other mode; a drag follows the pointer without it.
    pub hand: Transition,
}

impl TimeDialMotion {
    /// The theme's: the hand turns on `motion.dial` (Flutter's 200 ms `standardEasing` unless a look changes it).
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            hand: motion.dial.clone(),
        }
    }

    /// Sets how the hand turns.
    pub fn hand(mut self, transition: impl Into<Transition>) -> Self {
        self.hand = transition.into();
        self
    }
}

/// What a [`TimeDialState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeDialEvent {
    /// The time changed: a tap, a drag, a key, a toggle step, AM/PM.
    Changed(Time),
    /// The dial switched between hours and minutes.
    ModeChanged(DialMode),
}

/// `time` at `hour`:`minute`, whole minutes (Flutter's `TimeOfDay.replacing`).
fn replacing(time: Time, hour: i32, minute: i32) -> Time {
    Time::new(hour as i8, minute as i8, 0, 0).unwrap_or(time)
}

/// `_getThetaForTime`: the hand's angle for `time`, counter-clockwise from three o'clock. Both M3 hour dials count
/// twelve hours a turn (the 24-hour one on two rings).
pub(crate) fn theta_for_time(time: Time, mode: DialMode) -> f64 {
    let fraction = match mode {
        DialMode::Hour => (time.hour() as f64 / 12.) % 12.,
        DialMode::Minute => (time.minute() as f64 / 60.) % 60.,
    };
    (PI / 2. - fraction * TWO_PI).rem_euclid(TWO_PI)
}

/// `_getRadiusForTime`: 0 on the 24-hour dial's inner ring (12 to 23), else 1.
pub(crate) fn radius_for_time(time: Time, mode: DialMode, cycle: HourCycle) -> f64 {
    match (mode, cycle) {
        (DialMode::Hour, HourCycle::H23) if time.hour() >= 12 => 0.,
        (DialMode::Hour, HourCycle::H23 | HourCycle::H12) | (DialMode::Minute, _) => 1.,
    }
}

/// `_getTimeForTheta`: the time the hand at `theta` (and `radius`, on the 24-hour dial) picks, keeping `selected`'s
/// other half (and its period on a 12-hour dial); `round_minutes` rounds to five (a tap).
pub(crate) fn time_for_theta(
    theta: f64,
    round_minutes: bool,
    radius: f64,
    selected: Time,
    mode: DialMode,
    cycle: HourCycle,
) -> Time {
    let fraction = (0.25 - theta.rem_euclid(TWO_PI) / TWO_PI).rem_euclid(1.);
    let (hour, minute) = (selected.hour() as i32, selected.minute() as i32);
    match (mode, cycle) {
        (DialMode::Hour, HourCycle::H23) => {
            let new_hour = (fraction * 12.).round() as i32 % 12;
            let inner = if radius < 0.5 { 12 } else { 0 };
            replacing(selected, new_hour + inner, minute)
        }
        (DialMode::Hour, HourCycle::H12) => {
            let new_hour = (fraction * 12.).round() as i32 % 12;
            replacing(selected, new_hour + hour / 12 * 12, minute)
        }
        (DialMode::Minute, _) => {
            let mut new_minute = (fraction * 60.).round() as i32 % 60;
            if round_minutes {
                // Round the minutes to nearest 5 minute interval.
                new_minute = (new_minute + 2) / 5 * 5 % 60;
            }
            replacing(selected, hour, new_minute)
        }
    }
}

/// `_updateThetaForPan`: (theta, radius) for a pointer `offset` from the centre of a dial `side` wide; a tap
/// (`round_minutes`) snaps the angle to the rounded time's.
pub(crate) fn theta_for_pan(
    offset: (f64, f64),
    side: f64,
    round_minutes: bool,
    selected: Time,
    mode: DialMode,
    cycle: HourCycle,
) -> (f64, f64) {
    let (dx, dy) = offset;
    // The radii `radii` paints with (clamped on a narrow dial); classification must match what the person sees.
    let (_, inner_radius, _) = radii(side, 0.);
    let mut angle = (dx.atan2(dy) - PI / 2.).rem_euclid(TWO_PI);
    let distance = (dx * dx + dy * dy).sqrt();
    let radius = ((distance - inner_radius) / INNER_DIAL_OFFSET).clamp(0., 1.);
    if round_minutes {
        let time = time_for_theta(angle, round_minutes, radius, selected, mode, cycle);
        angle = theta_for_time(time, mode);
    }
    (angle, radius)
}

/// `_DialHourControl.hoursFromSelected` and `_DialMinuteControl`'s next and previous minute: `by` steps in `mode`,
/// wrapping inside the hour, the day or (on a 12-hour dial) the period.
pub(crate) fn step(time: Time, mode: DialMode, cycle: HourCycle, by: i32) -> Time {
    let (hour, minute) = (time.hour() as i32, time.minute() as i32);
    match (mode, cycle) {
        (DialMode::Hour, HourCycle::H23) => replacing(time, (hour + by).rem_euclid(24), minute),
        // Cycle 1 through 12 without changing day period.
        (DialMode::Hour, HourCycle::H12) => replacing(
            time,
            hour / 12 * 12 + (hour_of_period(time) + by).rem_euclid(12),
            minute,
        ),
        (DialMode::Minute, _) => replacing(time, hour, (minute + by).rem_euclid(60)),
    }
}

/// `_DayPeriodControl._togglePeriod`.
pub(crate) fn toggle_period(time: Time) -> Time {
    replacing(time, (time.hour() as i32 + 12) % 24, time.minute() as i32)
}

/// `_DialState._nearest`.
fn nearest(target: f64, a: f64, b: f64) -> f64 {
    if (target - a).abs() < (target - b).abs() {
        a
    } else {
        b
    }
}

/// `_animateTo`'s start: of `value` and its `min` and `max` the one nearest `target`, so the hand turns the short way.
pub(crate) fn animation_start(target: f64, value: f64, min: f64, max: f64) -> f64 {
    nearest(target, nearest(target, value, max), min)
}

/// `_DialPainter.paint`'s dot inside the selector, shown only when the hand is between two of `count` labels.
pub(crate) fn shows_dot(theta: f64, count: usize) -> bool {
    // A remainder between 0.1 and 0.45 indicates that the selector is roughly not above any labels.
    let remainder = theta.rem_euclid(TWO_PI / count as f64);
    remainder > 0.1 && remainder < 0.45
}

/// `_DialPainter.paint`'s (label radius, inner label radius, handle radius at `radius`) on a dial `side` wide.
pub(crate) fn radii(side: f64, radius: f64) -> (f64, f64, f64) {
    let dial_radius = (side / 2.).max(DIAL_MIN_RADIUS + DOT_RADIUS as f64);
    let label_radius = (dial_radius - DIAL_PADDING).max(DIAL_MIN_RADIUS);
    let inner_label_radius = (label_radius - INNER_DIAL_OFFSET).max(0.);
    let inner = if radius < 0.5 { 1. } else { 0. };
    let handle_radius =
        (label_radius - inner * (label_radius - inner_label_radius)).max(DIAL_MIN_RADIUS);
    (label_radius, inner_label_radius, handle_radius)
}

/// `getOffsetForTheta`: the point `radius` from the centre at `theta`, y down.
fn offset_for_theta(theta: f64, radius: f64) -> (f64, f64) {
    (radius * theta.cos(), -radius * theta.sin())
}

/// A label on the face: (value, on the 24-hour dial's inner ring, text).
type Label = (i32, bool, &'static str);

/// `_amHours`: from 12 clockwise.
const AM_HOURS: [Label; 12] = [
    (12, false, "12"),
    (1, false, "1"),
    (2, false, "2"),
    (3, false, "3"),
    (4, false, "4"),
    (5, false, "5"),
    (6, false, "6"),
    (7, false, "7"),
    (8, false, "8"),
    (9, false, "9"),
    (10, false, "10"),
    (11, false, "11"),
];

/// `_twentyFourHours` with M3's inner ring (12 to 23); the M3 specs show 0 as "00" and 1 to 9 as one digit.
const TWENTY_FOUR_HOURS: [Label; 24] = [
    (0, false, "00"),
    (1, false, "1"),
    (2, false, "2"),
    (3, false, "3"),
    (4, false, "4"),
    (5, false, "5"),
    (6, false, "6"),
    (7, false, "7"),
    (8, false, "8"),
    (9, false, "9"),
    (10, false, "10"),
    (11, false, "11"),
    (12, true, "12"),
    (13, true, "13"),
    (14, true, "14"),
    (15, true, "15"),
    (16, true, "16"),
    (17, true, "17"),
    (18, true, "18"),
    (19, true, "19"),
    (20, true, "20"),
    (21, true, "21"),
    (22, true, "22"),
    (23, true, "23"),
];

/// The minute markers, every five.
const MINUTE_MARKERS: [Label; 12] = [
    (0, false, "00"),
    (5, false, "05"),
    (10, false, "10"),
    (15, false, "15"),
    (20, false, "20"),
    (25, false, "25"),
    (30, false, "30"),
    (35, false, "35"),
    (40, false, "40"),
    (45, false, "45"),
    (50, false, "50"),
    (55, false, "55"),
];

/// What the face picks in one (mode, hour cycle).
struct DialRow {
    /// The value the face shows: the hour as its clock counts it, or the minute.
    value: fn(Time) -> i32,
    /// The value's (min, max): the slider's range, Home and End.
    range: (i32, i32),
    /// The digits the toggles pad to: `formatHour` (none on a 12-hour clock, two on a 24-hour one), `formatMinute`.
    pad: usize,
    /// The field segment whose page step Page Up / Page Down take.
    segment: Segment,
    /// The labels, each ring from the top clockwise.
    ring: &'static [Label],
    /// The mode a pick or Enter moves on to (`onHourSelected`), `None` when done.
    next: Option<DialMode>,
}

/// The hours on a 12-hour clock.
const HOURS_12: DialRow = DialRow {
    value: hour_of_period,
    range: (1, 12),
    pad: 0,
    segment: Segment::Hour,
    ring: &AM_HOURS,
    next: Some(DialMode::Minute),
};

/// The hours on a 24-hour clock.
const HOURS_23: DialRow = DialRow {
    value: |time| time.hour() as i32,
    range: (0, 23),
    pad: 2,
    segment: Segment::Hour,
    ring: &TWENTY_FOUR_HOURS,
    next: Some(DialMode::Minute),
};

/// The minutes on either clock.
const MINUTES: DialRow = DialRow {
    value: |time| time.minute() as i32,
    range: (0, 59),
    pad: 2,
    segment: Segment::Minute,
    ring: &MINUTE_MARKERS,
    next: None,
};

/// The row for `mode` on a `cycle` clock: one per (mode, cycle). Add a mode or a cycle with its row and arm.
fn dial_row(mode: DialMode, cycle: HourCycle) -> &'static DialRow {
    match (mode, cycle) {
        (DialMode::Hour, HourCycle::H12) => &HOURS_12,
        (DialMode::Hour, HourCycle::H23) => &HOURS_23,
        (DialMode::Minute, HourCycle::H12 | HourCycle::H23) => &MINUTES,
    }
}

/// The value the dial shows in `mode`.
fn dial_value(time: Time, mode: DialMode, cycle: HourCycle) -> i32 {
    (dial_row(mode, cycle).value)(time)
}

/// The value as the toggles show it: `formatHour` ("9", or "09" on a 24-hour clock) or `formatMinute` ("05").
fn format_value(time: Time, mode: DialMode, cycle: HourCycle) -> String {
    let row = dial_row(mode, cycle);
    format!("{:0width$}", (row.value)(time), width = row.pad)
}

/// What a key does on the focused dial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DialKey {
    /// One hour or minute up or down (the toggles' increase and decrease).
    Step(i32),
    /// One hour or minute towards the reading direction's end: right is up left to right, down right to left.
    Across(i32),
    /// React Aria's page step: two hours, fifteen minutes.
    Page(i32),
    /// The mode's first value (Home: 1 or 0 o'clock, minute 0).
    First,
    /// The mode's last value (End: 12 or 23 o'clock, minute 59).
    Last,
    /// Done with the hour: on to the minutes, as a pick does; nothing in the minutes, so the key goes on (a dialog's
    /// Enter still submits).
    NextMode,
}

impl Mirror for DialKey {
    fn mirrored(self) -> Self {
        match self {
            DialKey::Across(by) => DialKey::Across(-by),
            key @ (DialKey::Step(_)
            | DialKey::Page(_)
            | DialKey::First
            | DialKey::Last
            | DialKey::NextMode) => key,
        }
    }
}

/// The keys a focused dial takes (Home and End as React Aria's slider). Add a key with a row.
const KEYS: [(&str, DialKey); 10] = [
    ("up", DialKey::Step(1)),
    ("down", DialKey::Step(-1)),
    ("right", DialKey::Across(1)),
    ("left", DialKey::Across(-1)),
    ("pageup", DialKey::Page(1)),
    ("pagedown", DialKey::Page(-1)),
    ("home", DialKey::First),
    ("end", DialKey::Last),
    ("enter", DialKey::NextMode),
    ("space", DialKey::NextMode),
];

/// The (time, mode) `key` moves the dial to in `direction`, or `None` when the dial does not take it (another key, or
/// Enter and Space in the minutes).
pub(crate) fn key_move(
    key: &str,
    time: Time,
    mode: DialMode,
    cycle: HourCycle,
    direction: LayoutDirection,
) -> Option<(Time, DialMode)> {
    let (_, dial_key) = KEYS.iter().find(|(name, _)| *name == key)?;
    let row = dial_row(mode, cycle);
    // `step` wraps inside the range, so stepping by the distance lands on either end.
    let to = |value: i32| Some((step(time, mode, cycle, value - (row.value)(time)), mode));
    match direction.mirror(*dial_key) {
        DialKey::Step(by) | DialKey::Across(by) => Some((step(time, mode, cycle, by), mode)),
        DialKey::Page(by) => Some((step(time, mode, cycle, by * row.segment.page_step()), mode)),
        DialKey::First => to(row.range.0),
        DialKey::Last => to(row.range.1),
        DialKey::NextMode => row.next.map(|next| (time, next)),
    }
}

/// The screen reader's step actions on the toggles and the face: (action, steps).
const STEP_ACTIONS: [(AccessibleAction, i32); 2] = [
    (AccessibleAction::Increment, 1),
    (AccessibleAction::Decrement, -1),
];

/// What holds the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture {
    /// Nothing: the hand rests or turns.
    Idle,
    /// The pointer went down at `at`: a tap unless it travels [`MOUSE_SLOP`].
    Pressed { by: Holder, at: Point<Pixels> },
    /// The pointer drags the hand (Flutter's `_dragging`).
    Dragging { by: Holder },
}

impl Gesture {
    fn holder(self) -> Option<Holder> {
        match self {
            Gesture::Idle => None,
            Gesture::Pressed { by, .. } | Gesture::Dragging { by } => Some(by),
        }
    }
}

/// Where a held pointer lifted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lift {
    /// On the face, at this point.
    Face(Point<Pixels>),
    /// Off the face, or outside the window.
    Outside,
}

/// A time dial's time, mode and hand, held in an `Entity` the app keeps.
pub struct TimeDialState {
    time: Time,
    mode: DialMode,
    cycle: HourCycle,
    theta: Motion<f32>,
    radius: Motion<f32>,
    gesture: Gesture,
    face: Option<gpui::Bounds<Pixels>>,
    focus: FocusHandle,
}

impl EventEmitter<TimeDialEvent> for TimeDialState {}

impl TimeDialState {
    /// At `time` (whole minutes), picking the hour, on a 24-hour clock until [`TimeDialState::hour_cycle`].
    pub fn new(time: Time, cx: &mut Context<Self>) -> Self {
        let reduce = cx
            .try_global::<crate::Theme>()
            .map_or(parallax_motion::ReduceMotion::System, |theme| {
                theme.motion.reduce_motion
            });
        let mut state = Self {
            time: replacing(time, time.hour() as i32, time.minute() as i32),
            mode: DialMode::Hour,
            cycle: HourCycle::H23,
            theta: Motion::new(0.).with_reduce_motion(reduce),
            radius: Motion::new(1.).with_reduce_motion(reduce),
            gesture: Gesture::Idle,
            face: None,
            focus: cx.focus_handle(),
        };
        state.turn_hand(None);
        state
    }

    /// Counts hours on `hour_cycle`: one ring of 12 with AM/PM, or two rings of 24.
    pub fn hour_cycle(mut self, hour_cycle: HourCycle) -> Self {
        self.cycle = hour_cycle;
        self.turn_hand(None);
        self
    }

    /// The time picked.
    pub fn time(&self) -> Time {
        self.time
    }

    /// Whether it picks the hour or the minute.
    pub fn mode(&self) -> DialMode {
        self.mode
    }

    /// Sets the time (whole minutes); the hand turns to it on `transition` (a dial's is
    /// [`TimeDialMotion::hand`]).
    pub fn set_time(
        &mut self,
        time: Time,
        transition: impl Into<Transition>,
        cx: &mut Context<Self>,
    ) {
        self.change(time, cx);
        self.turn_hand(Some(transition.into()));
    }

    /// Picks the hour or the minute; the hand turns to it on `transition` (a dial's is [`TimeDialMotion::hand`]).
    pub fn set_mode(
        &mut self,
        mode: DialMode,
        transition: impl Into<Transition>,
        cx: &mut Context<Self>,
    ) {
        if mode != self.mode {
            self.mode = mode;
            cx.emit(TimeDialEvent::ModeChanged(mode));
        }
        self.turn_hand(Some(transition.into()));
        cx.notify();
    }

    fn change(&mut self, time: Time, cx: &mut Context<Self>) {
        let time = replacing(time, time.hour() as i32, time.minute() as i32);
        if time != self.time {
            self.time = time;
            cx.emit(TimeDialEvent::Changed(time));
        }
        cx.notify();
    }

    /// `_animateTo` the time's angle and radius on `hand`, from the nearest turn of where the hand is; `None` lands
    /// at once (before the first render, when no dial has given its transition).
    fn turn_hand(&mut self, hand: Option<Transition>) {
        let target = theta_for_time(self.time, self.mode);
        let target_radius = radius_for_time(self.time, self.mode, self.cycle);
        match hand {
            Some(hand) => {
                let theta = self.theta.value() as f64;
                let begin = animation_start(target, theta, theta - TWO_PI, theta + TWO_PI);
                let radius = self.radius.value() as f64;
                let radius_begin = animation_start(target_radius, radius, 0., 1.);
                self.theta.set(begin as f32);
                self.theta.to(target as f32, hand.clone());
                self.radius.set(radius_begin as f32);
                self.radius.to(target_radius as f32, hand);
            }
            None => {
                self.theta.set(target as f32);
                self.radius.set(target_radius as f32);
            }
        }
    }

    /// The hand follows the pointer at `at` (`_updateThetaForPan` and `_notifyOnChangedIfNeeded`).
    fn pan(&mut self, at: Point<Pixels>, round_minutes: bool, cx: &mut Context<Self>) {
        let Some(face) = self.face else { return };
        let center = face.center();
        let offset = (f64::from(at.x - center.x), f64::from(at.y - center.y));
        let side = f64::from(face.size.width.min(face.size.height));
        let (theta, radius) = theta_for_pan(
            offset,
            side,
            round_minutes,
            self.time,
            self.mode,
            self.cycle,
        );
        self.theta.set(theta as f32);
        self.radius.set(radius as f32);
        let time = time_for_theta(
            theta,
            round_minutes,
            radius,
            self.time,
            self.mode,
            self.cycle,
        );
        self.change(time, cx);
    }

    /// Past the slop a press becomes a drag (`_handlePanStart`, `_handlePanUpdate`).
    /// A press at `at`, unless another pointer has the hand. Whether it took it.
    fn press(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) -> bool {
        let open = (self.gesture.holder()).is_none_or(|holder| !holder.blocks(window));
        if open {
            let by = Holder::current(window);
            self.gesture = Gesture::Pressed { by, at };
            cx.notify();
        }
        open
    }

    /// Whether the pointer being dispatched has the hand.
    fn is_own(&self, window: &Window) -> bool {
        self.gesture.holder() == Some(Holder::current(window))
    }

    fn drag_to(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        if !self.is_own(window) {
            return;
        }
        self.gesture = match self.gesture {
            Gesture::Pressed { by, at: from }
                if (at.x - from.x).abs().max((at.y - from.y).abs()) >= MOUSE_SLOP =>
            {
                Gesture::Dragging { by }
            }
            gesture => gesture,
        };
        match self.gesture {
            Gesture::Dragging { .. } => self.pan(at, false, cx),
            Gesture::Idle | Gesture::Pressed { .. } => {}
        }
    }

    /// The pointer lifts: a tap on the face picks the rounded value (`_handleTapUp`), a drag keeps its own
    /// (`_handlePanEnd`); either way an hour pick moves on to the minutes (`onHourSelected`). A press lifted off the
    /// face (or outside the window) without dragging is no tap: it only lets go.
    fn release(&mut self, lift: Lift, hand: Transition, window: &Window, cx: &mut Context<Self>) {
        if !self.is_own(window) {
            return;
        }
        match (self.gesture, lift) {
            (Gesture::Idle, Lift::Face(_) | Lift::Outside) => return,
            (Gesture::Pressed { .. }, Lift::Outside) => {
                self.gesture = Gesture::Idle;
                cx.notify();
                return;
            }
            (Gesture::Pressed { .. }, Lift::Face(at)) => self.pan(at, true, cx),
            (Gesture::Dragging { .. }, Lift::Face(_) | Lift::Outside) => {}
        }
        self.gesture = Gesture::Idle;
        let next = dial_row(self.mode, self.cycle).next.unwrap_or(self.mode);
        self.set_mode(next, hand, cx);
    }
}

/// A Material 3 time picker dial over a [`TimeDialState`]: the hour and minute toggles (and AM/PM on a 12-hour
/// clock) over the clock face. Screen readers hear a group named by the time holding the toggles (buttons named
/// "Select hours" and "Select minutes", pressed in their mode, valued by what they show, taking Increment and
/// Decrement), AM and PM (toggle buttons) and the face, a slider in the current mode.
#[derive(IntoElement)]
pub struct TimeDial {
    id: ElementId,
    state: Entity<TimeDialState>,
    style: StyleRefinement,
    parts: StyleSheet<TimeDialPart>,
    labeler: Labeler,
    accessibility_id: Option<SharedString>,
    motion: Option<crate::Customize<TimeDialMotion>>,
}

impl TimeDial {
    /// A dial showing `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TimeDialState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            labeler: Rc::new(english),
            accessibility_id: None,
            motion: None,
        }
    }

    /// Names its toggles, dial and periods (localisation); English until set.
    pub fn labels(mut self, labeler: impl Fn(TimeDialLabel) -> SharedString + 'static) -> Self {
        self.labeler = Rc::new(labeler);
        self
    }

    /// The id automation finds the picker's group by.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }
}

crate::state_style::stylable!(
    TimeDial,
    TimeDialPart,
    parts,
    "Refines `part` in `state`: the face is `Pressed` while picked and `FocusVisible` with keyboard focus; the toggles and periods take their buttons' states (`Selected` on the current mode and period).",
    TimeDialMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl Styled for TimeDial {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TimeDial {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = cx.theme().styles.time_dial.then(&self.parts);
        let theme = cx.theme();
        let (colors, display, body) = (theme.colors, theme.text.display.size, theme.text.body);
        let ring = ring_style(theme, false);
        let motion = TimeDialMotion::from_theme(&theme.motion);
        let hand = match self.motion {
            Some(build) => build(motion),
            None => motion,
        }
        .hand;
        // Dial labels scale with the OS text up to 2 (`textScaler.clamp(maxScaleFactor: 2.0)`); the toggles do not.
        let scale = cx.text_scale_factor().min(2.);
        let state = self.state.clone();
        let (time, mode, cycle, theta, radius, gesture, face, focus) = state.update(cx, |s, cx| {
            let theta = s.theta.sample(window, cx) as f64;
            let radius = s.radius.sample(window, cx) as f64;
            (
                s.time,
                s.mode,
                s.cycle,
                theta,
                radius,
                s.gesture,
                s.face,
                s.focus.clone(),
            )
        });
        let label = |label| (self.labeler)(label);
        let announcement = |mode| match mode {
            DialMode::Hour => label(TimeDialLabel::HourModeAnnouncement),
            DialMode::Minute => label(TimeDialLabel::MinuteModeAnnouncement),
        };
        let pm = time.hour() >= 12;
        let period = |pm| match pm {
            false => label(TimeDialLabel::AnteMeridiem),
            true => label(TimeDialLabel::PostMeridiem),
        };
        // The header's label (`formatTimeOfDay`): "9:30 AM", or "21:30".
        let spoken: SharedString = match cycle {
            HourCycle::H12 => format!(
                "{}:{:02} {}",
                hour_of_period(time),
                time.minute(),
                period(pm)
            ),
            HourCycle::H23 => format!("{:02}:{:02}", time.hour(), time.minute()),
        }
        .into();

        // Increment and Decrement on a toggle (its mode) or the face (the mode it shows): one step
        // (`_DialHourControl`'s and `_DialMinuteControl`'s semantics actions).
        let step_action = |step_mode: DialMode, by: i32| {
            let (state, hand) = (state.clone(), hand.clone());
            move |_: Option<&gpui::accesskit::ActionData>, _: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| {
                    let next = step(s.time, step_mode, s.cycle, by);
                    s.set_time(next, hand.clone(), cx);
                });
            }
        };

        // The header: each toggle a button picking its mode, stepped by screen readers.
        let toggle = |toggle_mode: DialMode, part: TimeDialPart, name: &'static str| {
            let (select, select_hand) = (state.clone(), hand.clone());
            let button = Button::new((self.id.clone(), name))
                .debug_selector(move || format!("time-dial-{name}"))
                .variant(ButtonVariant::Secondary)
                .toggled(mode == toggle_mode)
                .accessibility_label(announcement(toggle_mode))
                .aria_value(SharedString::from(format_value(time, toggle_mode, cycle)))
                .label(format_value(time, toggle_mode, cycle))
                .parts(
                    StyleSheet::default()
                        .part(ButtonPart::Surface, |s| {
                            s.w(px(HOUR_MINUTE_SIZE.0))
                                .h(px(HOUR_MINUTE_SIZE.1))
                                .text_size(display)
                                .line_height(gpui::relative(1.))
                        })
                        .then(&parts.forward(part, ButtonPart::Surface)),
                )
                .on_click(move |_, _, cx| {
                    select.update(cx, |s, cx| s.set_mode(toggle_mode, select_hand.clone(), cx));
                });
            STEP_ACTIONS
                .into_iter()
                .fold(button, |button, (action, by)| {
                    button.on_a11y_action(action, step_action(toggle_mode, by))
                })
        };
        let separator = div()
            .id((self.id.clone(), "separator"))
            .debug_selector(|| "time-dial-separator".into())
            .aria_hidden(true)
            .w(px(SEPARATOR_WIDTH))
            .h(px(HOUR_MINUTE_SIZE.1))
            .flex()
            .items_center()
            .justify_center()
            .text_size(display)
            .line_height(gpui::relative(1.))
            .text_color(colors.foreground)
            .child(":")
            .refine_style(&parts.resolve(TimeDialPart::Separator, &[]));
        let half = px(DAY_PERIOD_SIZE.1 / 2.);
        let period_button = |is_pm: bool| {
            let toggled = state.clone();
            let name = if is_pm { "pm" } else { "am" };
            let corners = move |s: crate::StateStyle| match is_pm {
                false => s.rounded_b(px(0.)),
                true => s.rounded_t(px(0.)).border_t_0(),
            };
            Button::new((self.id.clone(), name))
                .debug_selector(move || format!("time-dial-{name}"))
                .variant(ButtonVariant::Ghost)
                .toggled(pm == is_pm)
                .accessibility_label(period(is_pm))
                .label(period(is_pm))
                .parts(
                    StyleSheet::default()
                        .part(ButtonPart::Root, |s| s.min_h(px(0.)))
                        .part(ButtonPart::Surface, move |s| {
                            corners(
                                s.w(px(DAY_PERIOD_SIZE.0))
                                    .h(half)
                                    .min_h(px(0.))
                                    .px(px(0.))
                                    .border_1()
                                    .border_color(colors.border),
                            )
                        })
                        .then(&parts.forward(TimeDialPart::Period, ButtonPart::Surface)),
                )
                .on_click(move |_, _, cx| {
                    toggled.update(cx, |s, cx| {
                        if (s.time.hour() >= 12) != is_pm {
                            let next = toggle_period(s.time);
                            s.change(next, cx);
                        }
                    });
                })
        };
        let header = div()
            .debug_selector(|| "time-dial-header".into())
            .flex()
            .items_center()
            .gap(px(HEADER_SPACING))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(toggle(DialMode::Hour, TimeDialPart::HourToggle, "hour"))
                    .child(separator)
                    .child(toggle(
                        DialMode::Minute,
                        TimeDialPart::MinuteToggle,
                        "minute",
                    )),
            )
            .when(cycle == HourCycle::H12, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(period_button(false))
                        .child(period_button(true)),
                )
            })
            .refine_style(&parts.resolve(TimeDialPart::Header, &[]));

        // The face, laid out as `_DialPainter` paints it on the face's last measured size.
        let side = face.map_or(DIAL_SIZE as f64, |face| {
            f64::from(face.size.width.min(face.size.height))
        });
        let center = side / 2.;
        let (label_radius, inner_label_radius, handle_radius) = radii(side, radius);
        let rings = dial_row(mode, cycle).ring;
        let outer_count = rings.iter().filter(|(_, inner, _)| !inner).count();
        // Each ring from the top, clockwise: `labelTheta` from π/2 by −2π / the ring's count.
        let placed: Vec<(i32, (f64, f64), &'static str)> = [false, true]
            .into_iter()
            .flat_map(|inner| {
                let ring: Vec<_> = rings.iter().filter(|(_, i, _)| *i == inner).collect();
                let count = ring.len() as f64;
                let r = if inner {
                    inner_label_radius
                } else {
                    label_radius
                };
                ring.into_iter()
                    .enumerate()
                    .map(move |(ix, (value, _, text))| {
                        let theta = PI / 2. - ix as f64 * TWO_PI / count;
                        (*value, offset_for_theta(theta, r), *text)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let number_style = |part| parts.resolve(part, &[]);
        let label_box = |(x, y): (f64, f64), text: &'static str, part, color| {
            div()
                .absolute()
                .left(px(x as f32 - DOT_RADIUS))
                .top(px(y as f32 - DOT_RADIUS))
                .size(px(DOT_RADIUS * 2.))
                .flex()
                .items_center()
                .justify_center()
                .typeset(body, scale)
                .text_color(color)
                .child(text)
                .refine_style(&number_style(part))
        };
        let numbers = placed.iter().map(|(value, (x, y), text)| {
            let value = *value;
            label_box(
                (center + x, center + y),
                text,
                TimeDialPart::Number,
                colors.foreground,
            )
            .debug_selector(move || format!("time-dial-number-{value}"))
        });
        let (hx, hy) = offset_for_theta(theta, handle_radius);
        let (handle_x, handle_y) = (center + hx, center + hy);
        // The labels under the selector, in its box (`clipPath` of the selector circle; GPUI clips to the box).
        let selected = placed
            .iter()
            .filter(|(_, (x, y), _)| {
                let (dx, dy) = (center + x - handle_x, center + y - handle_y);
                (dx * dx + dy * dy).sqrt() < (DOT_RADIUS * 2.) as f64
            })
            .map(|(_, (x, y), text)| {
                let at = (
                    center + x - handle_x + DOT_RADIUS as f64,
                    center + y - handle_y + DOT_RADIUS as f64,
                );
                label_box(
                    at,
                    text,
                    TimeDialPart::SelectedNumber,
                    colors.primary_foreground,
                )
            });
        let selector = div()
            .debug_selector(|| "time-dial-selector".into())
            .absolute()
            .left(px(handle_x as f32 - DOT_RADIUS))
            .top(px(handle_y as f32 - DOT_RADIUS))
            .size(px(DOT_RADIUS * 2.))
            .rounded_full()
            .overflow_hidden()
            .bg(colors.primary)
            .children(selected)
            .when(shows_dot(theta, outer_count), |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(DOT_RADIUS - 2.))
                        .top(px(DOT_RADIUS - 2.))
                        .size(px(4.))
                        .rounded_full()
                        .bg(colors.primary_foreground),
                )
            })
            .refine_style(&parts.resolve(TimeDialPart::Selector, &[]));
        let hand_color =
            solid_background(&parts.resolve(TimeDialPart::Hand, &[])).unwrap_or(colors.primary);
        let unit = |v: f64| (v / side) as f32;
        let line = [(0.5, 0.5), (unit(handle_x), unit(handle_y))];
        let hand_line = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                stroke_polyline(window, bounds, &line, false, px(HAND_WIDTH), hand_color);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let centre = div()
            .debug_selector(|| "time-dial-centre".into())
            .absolute()
            .left(px(center as f32 - CENTER_RADIUS))
            .top(px(center as f32 - CENTER_RADIUS))
            .size(px(CENTER_RADIUS * 2.))
            .rounded_full()
            .bg(colors.primary)
            .refine_style(&parts.resolve(TimeDialPart::Centre, &[]));

        let states: Vec<State> = match gesture {
            Gesture::Idle => vec![],
            Gesture::Pressed { .. } | Gesture::Dragging { .. } => vec![State::Pressed],
        };
        let (min, max) = dial_row(mode, cycle).range;
        let (record, down, up, up_out, keys, drags) = (
            state.clone(),
            state.clone(),
            state.clone(),
            state.clone(),
            state.clone(),
            state.clone(),
        );
        let (key_hand, up_hand, up_out_hand) = (hand.clone(), hand.clone(), hand.clone());
        let touch_hand = hand.clone();
        let (touch_down, touch_drags, touch_up) = (down.clone(), drags.clone(), up.clone());
        let face_el = div()
            .id((self.id.clone(), "face"))
            .debug_selector(|| "time-dial-face".into())
            .role(Role::Slider)
            .aria_label(announcement(mode))
            .aria_numeric_value(dial_value(time, mode, cycle) as f64)
            .aria_value(SharedString::from(format_value(time, mode, cycle)))
            .aria_min_numeric_value(min as f64)
            .aria_max_numeric_value(max as f64)
            .aria_numeric_value_step(1.)
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .relative()
            .flex_none()
            .size(px(DIAL_SIZE))
            .rounded_full()
            .bg(colors.muted)
            .children(numbers)
            .child(hand_line)
            .child(centre)
            .child(selector)
            .child(measure(move |bounds, _, cx| {
                record.update(cx, |s, _| {
                    let changed = s.face != Some(bounds);
                    s.face = Some(bounds);
                    changed
                })
            }))
            // A held pointer followed anywhere in the window (it may leave the face, as Flutter's pan does).
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let state = drags.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if !phase.bubble() || event.pressed_button != Some(MouseButton::Left) {
                                return;
                            }
                            state.update(cx, |s, cx| s.drag_to(event.position, window, cx));
                        });
                    },
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
            // A finger claims the dial at once (the colour picker's rule): the hand follows and the page never
            // scrolls from the face.
            .child(touch_drag_layer(
                move |event: &TouchDragEvent, hit, window, cx| match (event.phase, event.start) {
                    (TouchPhase::Started, TouchDragStart::Down)
                        if hit && !window.default_prevented() =>
                    {
                        // A second finger on the face is the dial's too, and moves nothing.
                        window.prevent_default();
                        cx.stop_propagation();
                        touch_down.update(cx, |s, cx| s.press(event.start_position, window, cx));
                    }
                    // Every listener hears every drag: this one is another finger's, or another widget's.
                    _ if !touch_drags.read(cx).is_own(window) => {}
                    (TouchPhase::Moved, _) => {
                        cx.stop_propagation();
                        touch_drags.update(cx, |s, cx| s.drag_to(event.position, window, cx));
                    }
                    (TouchPhase::Ended, _) => {
                        cx.stop_propagation();
                        touch_up.update(cx, |s, cx| {
                            s.release(Lift::Face(event.position), touch_hand.clone(), window, cx)
                        });
                    }
                    (TouchPhase::Cancelled, _) => {
                        cx.stop_propagation();
                        touch_up.update(cx, |s, cx| {
                            s.release(Lift::Outside, touch_hand.clone(), window, cx)
                        });
                    }
                    (TouchPhase::Started, _) => {}
                },
            ))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let direction = LayoutDirection::global(cx);
                keys.update(cx, |s, cx| {
                    let key = event.keystroke.key.as_str();
                    if let Some((next, next_mode)) =
                        key_move(key, s.time, s.mode, s.cycle, direction)
                    {
                        s.change(next, cx);
                        s.set_mode(next_mode, key_hand.clone(), cx);
                        cx.stop_propagation();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                down.update(cx, |s, cx| s.press(event.position, window, cx));
            })
            .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                up.update(cx, |s, cx| {
                    s.release(Lift::Face(event.position), up_hand.clone(), window, cx)
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                up_out.update(cx, |s, cx| {
                    s.release(Lift::Outside, up_out_hand.clone(), window, cx)
                });
            });
        let face_el = STEP_ACTIONS
            .into_iter()
            .fold(face_el, |face_el, (action, by)| {
                face_el.on_a11y_action(action, step_action(mode, by))
            });
        let face_el = apply_part(
            &parts,
            TimeDialPart::Face,
            face_el,
            &states,
            &ring_and_press(ring, None),
            None,
        );

        div()
            .id(self.id)
            .debug_selector(|| "time-dial".into())
            .role(Role::Group)
            .aria_label(spoken)
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(DIAL_TOP))
            .child(header)
            .child(face_el)
            .refine_style(&parts.resolve(TimeDialPart::Root, &[]))
            .refine_style(&self.style)
    }
}

pub mod elastic; // the generic time dial: the hand travels along its arc
#[cfg(test)]
mod tests;
