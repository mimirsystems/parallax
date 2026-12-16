# Time field and date field

[`TimeField`](../crates/widgets/src/time_field.rs), ported from gpui-base's `time_field.rs`
([ledger](../third_party/gpui-kit/PORTED.md)), and [`DateField`](../crates/widgets/src/date_field.rs) on the same
segment engine, with React Aria's date field rules and spin button semantics
([ledger](../third_party/react-aria/PORTED.md)). The [date picker](widgets-date-picker.md) types into `DateField`s.

```rust
let start = cx.new(|cx| TimeFieldState::new(window, cx)
    .precision(TimePrecision::Second, cx).hour_cycle(HourCycle::H12, cx));   // the locale's clock
cx.subscribe(&start, |_, _, event: &TimeFieldEvent, _| if let TimeFieldEvent::Change(time) = event { … });
TimeField::new("start", &start).label("Start time").segment_label(|label| …)
let due = cx.new(|cx| DateFieldState::new(window, cx).order(DateOrder::Dmy, cx));   // DateFieldEvent::Change(Option<date>)
DateField::new("due", &due).label("Due date")
```

A time is always complete (midnight until set). A date's segments are empty until typed or stepped; it reports
`Some(date)` once all three are set. `set_time` / `set_date` change the value without an event.

## Input

The field is one tab stop; one segment is selected. Keys are one table (`SEGMENT_KEYS`) bound to one action.

| Input | Result |
|---|---|
| Digits | Fill the segment; it moves on once no further digit fits (two digits, four for a year; a leading 0 waits) |
| `a` / `p` | AM / PM |
| ↑ ↓ | Step by one, wrapping inside the segment (no carry); an empty date segment takes the placeholder date's value |
| PageUp / PageDown | Step by React Aria's page step (year 5, month 2, day 7, hour 2, minute and second 15) |
| Home / End | The segment's first / last value (12 and 11 on a 12-hour clock) |
| ← → , Tab / Shift+Tab | Neighbouring segment; Tab leaves the field from the last segment |
| Backspace / Delete | Empties a date segment, resets a time segment |
| Click or tap on a segment | Focuses the field and selects it; a second press on AM/PM toggles it |

Typed text comes through GPUI's input handler, so touch keyboards open (number layout) and type digits. A day past
the month's end is clamped (31 January → February: 28 or 29) once an entry is committed (completed, stepped, or
left), never while a segment is half-typed (React Aria's rule), so `2024` typed over 29 February keeps the 29th; an
empty month or year allows the most days it could.

## Screen readers

The field is a `Group` named by its label. Each segment is a `SpinButton` named "<segment>, <label>" ("Hour, Start
time", React Aria prepends the segment name since VoiceOver on iOS does not read groups), with its value text ("09",
"PM", "Empty"), numeric value, range, Increment and Decrement; the selected segment is the active descendant while the field has focus. The
picker marks a refused typed date invalid. Ids from `accessibility_id("start")`: `start`, `start-hour`,
`start-minute`, `start-second`, `start-period`; a date field's `due-year`, `due-month`, `due-day`.

## Look and parts

Every look is the theme's: a `size.controls[Medium]` box (`input` outline, `ring` focused, `danger` invalid) in a hit
area of at least `size.min_touch_target`; the selected segment `primary`, placeholders `muted_foreground`.
[The styling contract](widgets-styling.md): `FieldPart::Field` (`FocusVisible`, `Invalid`, `Disabled`), `Segment`
(`Selected`, `Invalid`, `Disabled`), `Placeholder` (over `Segment`), `Separator`. The fields run no transitions, so
they have no motion. Slot: `render_segment(|cell: SegmentCell, …| …)` draws a segment's content.

## Parity

| Feature | gpui-kit | Flutter | React Aria | Here |
|---|---|---|---|---|
| Segmented time entry, 12/24 h; hour, minute or second precision | minute, second | input mode | `TimeField` | yes |
| Segmented date entry, locale order | no | text field | `DateField` | yes (`DateOrder`) |
| Page / Home / End keys | no | no | yes | yes |
| Spin button per segment | no | no | yes | yes |
| Touch keyboard | no | yes | `inputMode` | yes (number layout) |
| Min/max on a field | no | no | yes | in the date picker (refused, invalid); a bare field takes any date |
| Eras, time zones, other calendars | no | no | yes | deferred: Gregorian only |
| Localised digits and segment order from the locale | `t!` | yes | `Intl` | the app passes order, cycle and labels |

Tests: `cargo test -p parallax-widgets -- time_field`.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
