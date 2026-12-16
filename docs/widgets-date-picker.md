# Date picker

[`DatePicker`](../crates/widgets/src/date_picker.rs), ported from gpui-base's `date_picker.rs` with gpui-kit's styled
picker (`crates/component/src/time/date_picker.rs`) for its state and time of day
([ledger](../third_party/gpui-kit/PORTED.md)). The popup holds a [Calendar](widgets-calendar.md) and, with a time
granularity, a [TimeField](widgets-time-field.md); typed entry uses [DateField](widgets-time-field.md)s.

```rust
let picker = cx.new(|cx| DatePickerState::new(window, cx)       // ::range for a start and an end
    .granularity(Granularity::Minute, cx).hour_cycle(HourCycle::H12, cx)   // React Aria's granularity
    .bounds(DateBounds::new(Some(min), Some(max)), cx)           // paging and typing stop there
    .date_order(DateOrder::Dmy, cx));                            // typed segments' order
cx.subscribe(&picker, |_, _, event: &DatePickerEvent, _| if let DatePickerEvent::Change(value) = event { … });   // DateTime
DatePicker::new("due", &picker).label("Due date").cleanable(true).entry(DateEntry::Field)
    .presets([DateRangePreset::single("Christmas", christmas)]).presentation(PickerPresentation::Auto)
```

The state keeps the **committed** value (`date()`, `date_time()`) apart from the calendar's draft: the first pick of
a new range, paging, or Escape changes nothing until a pick completes; closing puts the committed value back.
`set_date` / `set_date_time` set it without an event; a pick, preset, typed date, edited time or clear emits
`Change(DateTime)` (jiff `civil::DateTime`s; zoned values are the app's). With `Granularity::Hour`, `Minute` or
`Second` a single-date picker edits the time too (gpui-kit's rule: a range picker edits dates only): a day pick
commits with the time and keeps the popup open, a second press on the picked day closes it, every time edit commits.
The trigger shows `%Y-%m-%d` plus the time at the granularity and hour cycle, unless `date_format` is set.

## Where it opens

`PickerPresentation::Auto` picks from one table (`PRESENTATION` in date_picker.rs): window width class (compact below
600 px, Material's) × the pointer that opened it. A compact window opened by touch gets a bottom sheet fitting its
content (`Modals`, [widgets-dialog.md](widgets-dialog.md); Flutter's `showDatePicker`, React Spectrum's mobile tray);
everything else a popover, which flips and keeps clear of the keyboard ([widgets-overlays.md](widgets-overlays.md)).
`Popover` or `Sheet` force one.

## Input

| Input | Result |
|---|---|
| Click, tap, Enter or Space on the trigger (or the calendar button) | Opens the popup; focus goes to the calendar's keyboard day |
| Calendar keys, click, tap | As [the calendar](widgets-calendar.md); a complete pick commits and closes (stays open for a time) |
| Escape | In the month or year view back to the days; then closes unchanged; focus returns to the trigger |
| A preset | Commits its value (a reversed range is refused) and closes |
| Delete / Backspace on the trigger, the clear button | Empties a `cleanable` picker (emits `Change`) |
| Digits in typed fields (`DateEntry::Field`) | A complete date inside the bounds commits; one outside reads invalid; a typed time commits with the date |

## Screen readers

The trigger is a `ComboBox` named "label, value", `has_popup` dialog, expanded while the popover shows; the popover or
sheet is a `Dialog` named by the label. The time field's segments are spin buttons. Typed entry is a `Group` named by
the label holding the fields, the calendar button and "Clear" (`clear_label`). Ids from `accessibility_id("due")`:
`due`, `due-calendar`, `due-time`, `due-sheet`, `due-clear`, `due-preset-<n>`, `due-button`, `due-field`,
`due-field-end`.

## Look, parts and motion

[The styling contract](widgets-styling.md). Parts: `Trigger` (`Selected` while open, `Disabled`), `CalendarButton`,
`ClearButton`, `Preset` (button surfaces), `Surface` (the popover's panel), `TimeRow`. `DatePickerMotion`: `open`,
`close` (the popover; the sheet moves by the dialog's motion). Slots: `value(|date_time, …| …)`; customisers
`calendar(|c| …)`, `field(|f| …)`, `time_field(|t| …)` reach the inner widgets' parts, motion and slots. Labels:
`time_label` ("Time"), `clear_label`, `calendar_label`, `day_name`, `segment_label`.

## Parity

| Feature | gpui-kit | Flutter | React Aria | Here |
|---|---|---|---|---|
| Popup calendar, single and range; committed value, Escape restores | yes | dialog | yes | yes |
| Clear, presets | yes | no | segment clear | yes |
| Typed entry | no | input mode | `DateField` | yes (`DateEntry::Field`) |
| Time of day | `time_precision` | `showTimePicker` | `granularity` | yes: hour, minute, second, 12/24 h |
| Time on a range | no | no | yes | deferred: gpui-kit's rule, two single pickers do it |
| Sheet on phones | no | dialog | tray | yes (table, forcible) |
| Min/max, year range, localised labels | partly | yes | yes | yes |
| Native OS picker | no | no | n/a | `parallax-system` |
| OK / Cancel buttons | no | yes | no | not applicable: commits on pick (APG) |

Tests: `cargo test -p parallax-widgets -- date_picker` (APG dialog rows, committed value and Escape, clear, presets,
labels, typed entry and bounds, time granularity, the presentation table and sheet, styling and motion rows).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
