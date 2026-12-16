//! The date and time picker.

use std::rc::Rc;

use parallax::gpui::{App, Bounds, Pixels, Task, Window};
use parallax::widgets::jiff::civil::DateTime;
#[cfg(any(target_os = "macos", target_os = "android", test))]
use parallax::widgets::jiff::{Timestamp, tz::Offset};

use crate::pending::{self, Answer, Guard};
use crate::route::Drawn;
use crate::{Error, Item, fallback, native};

/// What [`pick_date`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DateMode {
    /// A day; the answer keeps the initial time of day.
    Date,
    /// A time of day; the answer keeps the initial day.
    Time,
    /// A day, then a time of day.
    DateTime,
}

/// A date or time to pick ([`pick_date`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DatePick {
    /// What to pick.
    pub mode: DateMode,
    /// Shown first.
    pub initial: DateTime,
    /// The earliest the person may pick.
    pub min: Option<DateTime>,
    /// The latest the person may pick.
    pub max: Option<DateTime>,
    /// Minutes between the times offered (iOS's and Android's wheels); 1 offers every minute. One of
    /// [`MINUTE_INTERVALS`]; any other is [`Error::Invalid`].
    pub minute_interval: u8,
    /// The element it opened from, in window coordinates: where a popover points (iPad, macOS).
    pub anchor: Option<Bounds<Pixels>>,
}

/// The minute intervals every picker accepts: 1 to 30, dividing 60. UIDatePicker's `minuteInterval` rule (Apple's
/// docs; other values fall back to 1) and datetimepicker's `isValidMinuteInterval`
/// (MinuteIntervalSnappableTimePickerDialog.java), so iOS and Android agree with the web's `step`.
pub const MINUTE_INTERVALS: [u8; 11] = [1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30];

impl DatePick {
    /// Picks a `mode` value starting at `initial`, unbounded, every minute.
    pub fn new(mode: DateMode, initial: DateTime) -> Self {
        Self {
            mode,
            initial,
            min: None,
            max: None,
            minute_interval: 1,
            anchor: None,
        }
    }

    /// The earliest the person may pick.
    pub fn min(mut self, min: DateTime) -> Self {
        self.min = Some(min);
        self
    }

    /// The latest the person may pick.
    pub fn max(mut self, max: DateTime) -> Self {
        self.max = Some(max);
        self
    }

    /// Minutes between the times offered: one of [`MINUTE_INTERVALS`].
    pub fn minute_interval(mut self, minutes: u8) -> Self {
        self.minute_interval = minutes;
        self
    }

    /// Where a popover points.
    pub fn anchor(mut self, anchor: Bounds<Pixels>) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// datetimepicker's `sharedPropsValidation` (src/utils.js): `min` must not be after `max`; either may be unset;
    /// the minute interval is one of [`MINUTE_INTERVALS`]. Checked once here so every platform agrees.
    fn validate(&self) -> Result<(), Error> {
        if !MINUTE_INTERVALS.contains(&self.minute_interval) {
            return Err(Error::Invalid {
                reason: format!(
                    "pick_date: minute_interval {} is not one of {MINUTE_INTERVALS:?}.",
                    self.minute_interval
                ),
            });
        }
        match (self.min, self.max) {
            (Some(min), Some(max)) if min > max => Err(Error::Invalid {
                reason: format!("pick_date: min ({min}) is after max ({max}). Ensure min < max."),
            }),
            _ => Ok(()),
        }
    }
}

/// Shows a date, time or date-and-time picker. Answers the picked value, or `None` when the person dismissed it.
pub fn pick_date(
    window: &mut Window,
    cx: &mut App,
    pick: DatePick,
) -> Task<Result<Option<DateTime>, Error>> {
    if let Err(error) = pick.validate() {
        return Task::ready(Err(error));
    }
    // Native on the web (`showPicker()`), iOS (UIDatePicker), macOS (NSDatePicker) and Android
    // (Date/TimePickerDialog, chained for DateTime).
    pending::present(
        window,
        cx,
        Item::PickDate,
        move |drawn, token, window, cx| match drawn {
            Drawn::Native => native::pick_date(token, window, cx, pick),
            Drawn::Fallback => fallback::date(window, cx, Rc::new(Guard::new(token)), pick),
        },
        |answer| match answer {
            Answer::Date(date) => Some(Some(date)),
            _ => None,
        },
        None,
    )
}

impl DateMode {
    /// The answer for a `picked` value: a date keeps `initial`'s time of day, a time keeps `initial`'s day, a date
    /// and time is the pick. Every picker answers through it.
    pub(crate) fn merge(self, initial: DateTime, picked: DateTime) -> DateTime {
        match self {
            DateMode::Date => picked.date().to_datetime(initial.time()),
            DateMode::Time => initial.date().to_datetime(picked.time()),
            DateMode::DateTime => picked,
        }
    }
}

/// A civil date-time as milliseconds since 1970 read in UTC: how macOS's and Android's pickers, set to GMT, carry
/// it, so the day and time shown are these whatever the device's time zone. `None` out of range.
#[cfg(any(target_os = "macos", target_os = "android", test))]
pub(crate) fn utc_millis(at: DateTime) -> Option<i64> {
    Some(Offset::UTC.to_timestamp(at).ok()?.as_millisecond())
}

/// `utc_millis` back as a civil date-time.
#[cfg(any(target_os = "macos", target_os = "android", test))]
pub(crate) fn from_utc_millis(millis: i64) -> Option<DateTime> {
    Some(Offset::UTC.to_datetime(Timestamp::from_millisecond(millis).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use parallax::widgets::jiff::civil::date;

    /// Ported from react-native-datetimepicker test/utils.test.js @ v9.3.0 (`sharedPropsValidation`, "minimumDate
    /// and maximumDate validation"); each row keeps its test's name.
    #[test]
    fn shared_props_validation_rows() {
        let day = |y, m, d| date(y, m, d).at(0, 0, 0, 0);
        let value = day(2023, 6, 15);
        // (the upstream `it(...)` name, min, max, error)
        let rows = [
            (
                "should not throw when dates are in correct order",
                Some(day(2023, 1, 1)),
                Some(day(2023, 12, 31)),
                None,
            ),
            (
                "should not throw when dates are equal",
                Some(value),
                Some(value),
                None,
            ),
            (
                "should not throw when only minimumDate is provided",
                Some(day(2023, 1, 1)),
                None,
                None,
            ),
            (
                "should not throw when only maximumDate is provided",
                None,
                Some(day(2023, 12, 31)),
                None,
            ),
            (
                "should not throw when neither minimumDate nor maximumDate is provided",
                None,
                None,
                None,
            ),
            (
                "should throw when minimumDate is after maximumDate",
                Some(day(2023, 12, 31)),
                Some(day(2023, 1, 1)),
                Some(
                    "pick_date: min (2023-12-31T00:00:00) is after max (2023-01-01T00:00:00). Ensure min < max.",
                ),
            ),
        ];
        for (name, min, max, error) in rows {
            let mut pick = DatePick::new(DateMode::Date, value);
            pick.min = min;
            pick.max = max;
            let want = error.map_or(Ok(()), |reason| {
                Err(Error::Invalid {
                    reason: reason.into(),
                })
            });
            assert_eq!(pick.validate(), want, "{name}");
        }
    }

    /// DateMode's rule, which every picker answers through.
    #[test]
    fn merge_rows() {
        let initial = date(2026, 12, 3).at(9, 30, 0, 0);
        let chosen = date(2027, 1, 15).at(18, 45, 0, 0);
        // (mode, answer when `chosen` is picked)
        let rows = [
            (DateMode::Date, date(2027, 1, 15).at(9, 30, 0, 0)),
            (DateMode::Time, date(2026, 12, 3).at(18, 45, 0, 0)),
            (DateMode::DateTime, chosen),
        ];
        for (mode, want) in rows {
            assert_eq!(mode.merge(initial, chosen), want, "{mode:?}");
        }
    }

    #[test]
    fn utc_millis_rows() {
        // (name, civil time, milliseconds since 1970 in UTC)
        let rows = [
            ("the epoch", date(1970, 1, 1).at(0, 0, 0, 0), 0),
            (
                "the example's initial",
                date(2026, 12, 3).at(9, 30, 0, 0),
                1_796_290_200_000,
            ),
            (
                "before the epoch (Android's DatePicker floor, 1900)",
                date(1900, 1, 1).at(0, 0, 0, 0),
                -2_208_988_800_000,
            ),
        ];
        for (name, at, ms) in rows {
            assert_eq!(utc_millis(at), Some(ms), "{name}: to millis");
            assert_eq!(from_utc_millis(ms), Some(at), "{name}: back");
        }
    }
}
