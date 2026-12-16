# Dates and time

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Dates are `jiff` civil dates; `parallax::widgets::jiff` re-exports the crate. The generic pickers share one element,
`pickers::Picker::new(&state, width)`, over a `PickerState` made once with the window around the widget's model.

Calendar (`calendar::elastic`): one indicator travels between days, months slide, and the title zooms out to months
and years. Days outside `model.bounds` (a `DateBounds`) are muted and cannot be picked.

```rust demo=calendar
fn demo_calendar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::calendar::elastic::{CalendarModel, CalendarTuning};
    let calendar = window.use_keyed_state("calendar", cx, |_, cx| {
        PickerState::new(CalendarModel::new(CalendarTuning::default(), 0.), cx)
    });
    Picker::new(&calendar, 308.).label("Calendar")
}
```

Date picker (`date_picker::elastic`): a date field that grows into the calendar in place. It reserves its open
size (`DatePickerMetrics::open_w()` by `open_h()`), so nothing below it moves.

```rust demo=date_picker
fn demo_date_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::date_picker::elastic::{DatePickerModel, DatePickerTuning};
    let picker = window.use_keyed_state("picker", cx, |_, cx| {
        PickerState::new(DatePickerModel::new(DatePickerTuning::default(), 0.), cx)
    });
    Picker::new(&picker, 316.).label("Pick a date")
}
```

Time field (`time_field::elastic`): segmented entry; one highlight travels between the segments, arrow keys step
the selected one, digits type into it. `FieldModel::date(..)` makes the date field the picker uses.

```rust demo=time_field
fn demo_time_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::time_field::elastic::{FieldModel, FieldTuning};
    let time = window.use_keyed_state("time", cx, |_, cx| PickerState::new(FieldModel::time(FieldTuning::default(), 0.), cx));
    Picker::new(&time, 160.).label("Start time")
}
```

| Call | Does |
|---|---|
| `PickerState::input(CalendarInput::Select(date), cx)` | set the value; other inputs open, step, show a grid |
| `cx.subscribe(&state, …)` on `pickers::Changed` | react to a change (the value as text) |
| `state.read(cx).model.selected` | the calendar's day (`model.calendar.selected` in the date picker) |
| `Picker::metrics(..)`, `.tuning(..)` | one instance's sizes and feel, over `theme.parts.pickers` |

The operating system's own date picker: `pick_date` in [System UI](system.md).

Reference: [calendar](../docs/widgets-calendar.md), [date picker](../docs/widgets-date-picker.md),
[time field](../docs/widgets-time-field.md).

Next: [Colour picker](widgets-color.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
