# Calendar

[`Calendar`](../crates/widgets/src/calendar.rs), ported from gpui-base's `calendar.rs`
([ledger](../third_party/gpui-kit/PORTED.md)); the picker around it is [widgets-date-picker.md](widgets-date-picker.md).
Dates are [jiff](https://docs.rs/jiff) `civil::Date`s, re-exported as `parallax::widgets::jiff`. Today comes from the
system time zone; on the web from the browser (jiff's `js` feature).

```rust
let calendar = cx.new(|cx| CalendarState::new(window, cx)
    .bounds(DateBounds::new(Some(min), Some(max)))        // first and last day: paging, keys, years stop there
    .disabled_matcher(Matcher::DayOfWeek(vec![0, 6])));   // weekdays, intervals, ranges, closures
Calendar::new("cal", &calendar).first_day_of_week(Weekday::Monday)
    .label(|kind, value| …).day_name(|date| …)            // the app's language
```

`Date` is `Picked<civil::Date>` (`DateTime`, the date picker's, is `Picked<civil::DateTime>`): `Single(Option<date>)`
or `Range(start, end)`. The first pick starts a range, a later day completes it unless the span holds a disabled day
(refused, as React Aria's default), an earlier one restarts it. A complete pick emits `CalendarEvent::Selected`. `month_days(first_day)` / `days(first_day)`
give the shown weeks.

## Input

| Input | Result |
|---|---|
| ← → | Previous / next day (mirrored when `LayoutDirection::Rtl`) |
| ↑ ↓ | Same weekday, previous / next week |
| Home / End | First / last day of the week, by `first_day_of_week` |
| PageUp / PageDown, with Shift | Same day, previous / next month (year); 31 March → 29 February |
| Enter, Space, click or tap on a day | Picks it (not if disabled or outside the bounds) |
| Header buttons | Previous / next month (a page of years in the year view), month and year pickers |

Keys are one table (`DAY_KEYS`). The keyboard day stays inside the bounds; moving past the shown month pages to it.
The calendar is one tab stop. In the month and year views (mirrored in right to left) the same keys move a cursor
over the grid (Home/End the row; PageUp/PageDown a year or a page of years), Enter or Space picks, Escape goes back
to the days (a second Escape is the popup's). The toggles hand focus to the grid; the year view opens on the page
holding the shown year; a pick returns to the day view, the keyboard day on the same day of the month. Header
buttons are ordinary `Button`s, disabled at the bounds.

## Screen readers

Each month is a `Grid` named by its heading ("September 2026"), with a `Row` of seven `ColumnHeader`s and a `Row`
per week of `GridCell`s. A cell is named by its full date ("Monday, 7 September 2026", Flutter's `formatFullDate`;
`day_name` for another language), so moving into another month by keyboard announces it; it reads as selected when
picked or inside the range, disabled when matched or outside the bounds, and today's carries "Today". The keyboard
day is the active descendant while the calendar has focus (only then, so a focused group around it and a time field makes one claim). Automation ids from `accessibility_id("cal")`: `cal`, `cal-prev`, `cal-next`,
`cal-month`, `cal-year`, `cal-grid-<n>`, `cal-<date>` (days of a shown month), `cal-month-<m>`, `cal-year-<y>`.

## Look, parts and motion

Every look is the theme's: a day's column is `size.min_touch_target` wide where there is room and the seven share
the width of a tighter container (Flutter's day grid, tile = width / 7), so a month fits a 320 px card; a row is at
least `size.min_touch_target` tall, a day's box `size.controls[Medium]` (the `Day` part resizes it);
tones by priority (`DayTone::colors`): picked end `primary`, in range `accent`, outside or disabled
`muted_foreground`, today `secondary`. [The styling contract](widgets-styling.md):

| Part | States set | Notes |
|---|---|---|
| `Header`, `Weekday`, `Grid` | — | rows and grids |
| `NavButton`, `ViewToggle`, `PickerItem` | `Hovered`, `Pressed`, `FocusVisible`, `Selected`, `Disabled` | ghost `Button` surfaces |
| `Day` | `Selected`, `Hovered`, `FocusVisible` (keyboard day), `Disabled` | every day's box |
| `Today`, `RangeDay`, `OutsideDay` | as `Day` | refine `Day` for those days |

`CalendarMotion::page` (`theme.motion.open`): a new month, page of years or view fades in. Slot: `Calendar::day(|cell:
DayCell, …| …)` draws a day's content (marks, prices); the cell keeps its hit area, keys, name and tone.

Tests: `cargo test -p parallax-widgets -- calendar` (gpui-base's rows, keys, bounds, ranges, RTL, a11y, styling).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
