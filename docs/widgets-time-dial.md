# Time dial

[time_dial.rs](../crates/widgets/src/time_dial.rs): Material 3's time picker dial, ported from Flutter's
`time_picker.dart` (`_Dial`, `_DialPainter`, the dial header; [ledger](../third_party/flutter/PORTED.md)). Behaviour
only: every look styles it through the theme ([widgets-styling.md](widgets-styling.md)). It reuses
[`TimeField`](widgets-time-field.md)'s `HourCycle` and its `jiff` time.

```rust
let alarm = cx.new(|cx| TimeDialState::new(time(9, 30, 0, 0), cx).hour_cycle(HourCycle::H12));
cx.subscribe(&alarm, |_, _, event: &TimeDialEvent, _| if let TimeDialEvent::Changed(time) = event { … });
TimeDial::new("alarm", &alarm).labels(|label| …)
```

The picker is the hour and minute toggles (and AM/PM on a 12-hour clock) over the clock face. `DialMode` says what the
face picks: `Hour` (twelve labels, or Flutter's M3 two rings of 24, 12 to 23 inside) or `Minute` (labels every five).
The maths is Flutter's: a point's angle and distance pick the value (`_updateThetaForPan`, `_getTimeForTheta`), the
hand's angle comes from the time (`_getThetaForTime`) and turns the short way (`_animateTo`). A 12-hour dial keeps the
period. The time is whole minutes.

| Input | Result |
|---|---|
| Tap on the face | The nearest value; minutes round to five. In hour mode, on to the minutes |
| Drag on the face (past a 2 px slop) | The hand follows the pointer or finger, any minute; on release in hour mode, on to the minutes |
| Press lifted off the face (or outside the window) before the slop | Nothing: not a tap; `Pressed` clears |
| ↑ → / ↓ ← on the focused face | One hour or minute, wrapping inside the period or the hour (Flutter's toggle steps); → and ← swap right to left (`LayoutDirection`) |
| Page Up / Page Down | Two hours or fifteen minutes (React Aria's page steps, shared with `TimeField`) |
| Home / End | The mode's first and last value: 1 and 12 (the period kept), 00 and 23, minute 00 and 59 |
| Enter / Space | In hour mode, on to the minutes; in minute mode not taken, so a dialog's Enter still submits |
| Hour or minute toggle | That mode |
| AM / PM | That period (`_togglePeriod`) |

`set_time` and `set_mode` change it from code, the hand turning on the transition they are given;
`TimeDialEvent::Changed` and `ModeChanged` report both. The dial's own turns run on `TimeDialMotion::hand`, the
theme's `motion.dial`: by default Flutter's 200 ms `_kDialAnimateDuration` on `standardEasing`, which no look changes
yet (reduce motion still applies; `TimeDial::motion` changes it); a new state's hand, or one given a new hour cycle,
lands at once.

Screen readers: a group named by the time ("9:30 AM", Flutter's header label) holding the toggles, buttons named
"Select hours" and "Select minutes", pressed in their mode, valued by what they show and taking Increment and
Decrement (Flutter's `_DialHourControl` semantics); AM and PM, toggle buttons; and the face, a slider named by its
mode with the value, its range and step 1, taking Increment and Decrement. Flutter leaves the face out of the tree;
here it is the keyboard's stop. `labels` localises the names.

| Parts | States it sets | Motion |
|---|---|---|
| `Root`, `Header`, `HourToggle` and `MinuteToggle` (forwarded to their buttons' `Surface`), `Separator`, `Period` (each of AM and PM, forwarded), `Face`, `Number`, `SelectedNumber`, `Selector`, `Hand` (its background colours the line), `Centre` | the buttons' own (`Selected` on the current mode and period); `Face`: `Pressed` while picked, `FocusVisible` | `hand` |

Defaults are Flutter's M3 sizes (`_TimePickerDefaultsM3`: dial 256, selector 48, centre 8, hand 2, toggles 96 × 80,
period 52 × 80) with the theme's tokens: face `muted`, hand and selector `primary`, labels `foreground` and
`primary_foreground`, toggles the secondary button, toggle text `text.display`, labels `text.body` (OS scale up to 2).
The labels are placed for the face's measured size; a label is a box the selector's size, so restyle its text, not its
size. The labels under the selector are clipped to its box (GPUI clips to rectangles, Flutter to the circle).

## Parity

| Feature | gpui-kit | Flutter | React Aria | Here |
|---|---|---|---|---|
| Clock dial, tap and drag | no | `_Dial` | no | yes |
| 24-hour inner ring | no | M3 | no | yes |
| Minutes round to five on a tap | no | yes | no | yes |
| Hour pick moves on to minutes | no | yes | no | yes |
| Toggle steps (increase / decrease) | no | semantics actions | no | yes, plus keys on the face |
| Page keys | no | no | time field | yes |
| Keyboard input mode, dialog, landscape | `TimeField` | yes | `TimeField` | `TimeField` beside it; no dialog or landscape |
| Haptics on a pick | no | Android, desktop | no | no |
| Locale formats (`a h:mm`, `HH.mm`, `h`) | no | yes | yes | ':' only, AM/PM after |

Tests ([tests.rs](../crates/widgets/src/time_dial/tests.rs)): time_picker_test.dart's dial taps, drags and rounding,
its hour and minute increment and decrement cases as rows; angles, rings, radii, the dot between labels, the keys; the
dial driven by clicks, a touch drag, keys and its toggles; its nodes; the styling contract.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
