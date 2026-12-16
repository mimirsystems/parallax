# Toggles: switch, check box, radio

[`switch.rs`](../crates/widgets/src/switch.rs), [`checkbox.rs`](../crates/widgets/src/checkbox.rs) and
[`radio.rs`](../crates/widgets/src/radio.rs) port gpui-base's behaviour ([ledger](../third_party/gpui-kit/PORTED.md));
what they share is [`toggle_control.rs`](../crates/widgets/src/toggle_control.rs). The slider:
[widgets-slider.md](widgets-slider.md). Theme: `size.toggle(ControlSize)`, `motion.toggle`
([widgets-theme.md](widgets-theme.md)). Styling contract: [widgets-styling.md](widgets-styling.md).

```rust
Switch::new("wifi").checked(on).label_side(LabelSide::Start).on_change(…).child("Wi-Fi")   // settings row
Checkbox::new("all").state(CheckboxState::Indeterminate).required(true).on_change(…).child("Select all")
RadioGroup::new("size").accessibility_label("Size").selected_index(Some(ix)).on_change(|ix, _, _, cx| …)
    .radios([Radio::new("s").child("Small"), …])
```

**The generic switch is [`ElasticSwitch`](../crates/widgets/src/switch/elastic.rs)** (owner, 2026-12-04): the knob
travels, stretches with speed and follows a dragging finger; `SwitchMetrics` / `SwitchTuning` hold every number
(`theme.parts.elastic_switch`, [hackable-widgets.md](hackable-widgets.md)). The OS looks keep `Switch`.

Every value is the app's: a control reports the next one (`on_change`) and the app renders it back.

## Input (WAI-ARIA Authoring Practices)

| Widget | Keys | Pointer and touch | Screen reader |
|---|---|---|---|
| Switch | Space, Enter toggle | click or tap on the control or its label; a horizontal drag moves the thumb, letting go past halfway flips it (Flutter's switch; a touch drag wins past the slop) | `Switch`, toggled, Click |
| Check box | Space, Enter: unchecked or mixed → checked → unchecked | click or tap | `CheckBox`, toggled true/false/mixed, Click |
| Radio | Space, Enter select; in a group arrows, Home and End move *and* select, wrapping, skipping disabled radios, Left/Right swapped in RTL (roving.rs, as tabs) | click or tap selects; a checked radio is inert | `RadioButton`, toggled and selected, Click, "2 of 4"; the group is `RadioGroup` |

A radio group is one Tab stop (the focused, else checked, else first enabled radio). `selected_index` overrides each
radio's `checked`; the group's `on_change(ix)` runs after the radio's own. `RadioGroup::disabled` disables every
radio. `invalid`/`required` (on toggles and the group) reach screen readers (patch 0108). Disabled controls take no
input, are skipped by Tab, read as disabled and keep a press from their parent. Hit areas are at least
`size.min_touch_target` (as `Button`'s). The row (indicator, label) runs in reading order: `label_side` is logical and
mirrors in right to left, as does a switch's thumb (off on the start edge).

## Styling and motion

| Parts (`TogglePart`) | States set (`State`) | Motion (`ToggleMotion`) | Slot |
|---|---|---|---|
| `Indicator` (box, circle, switch track), `Mark` (tick/dash, dot), `Thumb` (switch), `Label` | `Hovered`, `Pressed` (GPUI's, over the whole control while enabled), `FocusVisible`, `Checked`, `Mixed`, `Invalid`, `Disabled` | `thumb` (switch slide), `check` (fill and mark fade); `from_theme`: `motion.toggle` | `slot(\|toggled\| …)`: the mark, or the switch thumb's content |

`.part(TogglePart::Indicator, |s| …)`, `.part_state(TogglePart::Thumb, State::Checked, |s| …)`,
`.motion(|m| m.thumb(Spring…))`, `.size(ControlSize::Large)`; GPUI's `Styled` styles the control's box. Hover and
press are GPUI's group styles, so they land on top of the other states while the control is enabled.

## Parity

| Feature | gpui-kit | Flutter | React Aria / Radix | Here |
|---|---|---|---|---|
| Sizes | `Sizable` | `visualDensity` | `size` (Spectrum) | present |
| Label side, RTL row | `label_side`, `flex_row_dir` | `controlAffinity`, `Directionality` | `dir` | present |
| Switch thumb drag | no | `_handleDragUpdate/End` | no | present |
| Group value, change, disabled | `selected_index`, `on_change`, `disabled` | `RadioGroup` | `value`, `onValueChange`, `isDisabled` | present |
| Invalid, required | no | no | `isInvalid`, `isRequired` | present (patch 0108) |
| Part × state styles, motion, slots | styles structs | `WidgetStateProperty` | render props | present |
| User-cycled tristate | no | `tristate` | no (app-set mixed) | deferred: APG treats mixed as app-set; cycle in `on_change` |
| Checkbox group widget | no | no | `useCheckboxGroup` | deferred: `div().role(Role::Group)` covers it |
| Radios nested in wrappers | registry | `RadioGroup` ancestor | context | deferred: needs a registry the no-globals rule bans |
| Toggleable radio, group tab index | no / registry | `toggleable` | no | deferred: niche; APG radios never uncheck |
| Haptics on toggle | no | Cupertino | no | absent: no preset adds one yet ([haptics.md](haptics.md)) |
| Form name/value | no | no | `name` | not applicable: GPUI has no forms |

## Tests

`cargo test -p parallax-widgets` (filter `switch`, `checkbox`, `radio`, `toggle_control`): gpui-base's tests as
named rows, keys, disabled, RTL rows and label sides, sizes, drags (mouse and touch), group selection, styling
contract rows (root, part, part × state, motion), and the accessibility tree through the test platform (patch 0073).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
