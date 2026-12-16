# Slider

[`slider.rs`](../crates/widgets/src/slider.rs) ports gpui-base's slider and [`value_mapping.rs`](../crates/widgets/src/value_mapping.rs)
its `ValueMapping` ([ledger](../third_party/gpui-kit/PORTED.md)), with rules from Flutter, React Stately and Radix
([Flutter](../third_party/flutter/PORTED.md), [React Aria](../third_party/react-aria/PORTED.md),
[Radix](../third_party/radix/PORTED.md) ledgers). Toggles: [widgets-toggles.md](widgets-toggles.md). Styling
contract: [widgets-styling.md](widgets-styling.md).

**The generic slider is [`ElasticSlider`](../crates/widgets/src/slider/elastic.rs)** (owner, 2026-12-04): the knob
follows the finger, rubber-bands past the ends and stretches with speed; every size and timing is a row of its
`GEOMETRY` table (formula and reason), shown and checked live by the [widget harness](widget-harness.md). The OS
looks keep `Slider` below. Its sizes and feel are fields (`ElasticMetrics`, `ElasticTuning`; theme
`theme.parts.elastic_slider`; instance `.metrics(..)` / `.tuning(..)` win): [hackable-widgets.md](hackable-widgets.md).

```rust
let volume = cx.new(|_| SliderState::new().min(0.).max(10.).step(1.).default_value(5.));   // (2., 8.) for a range
Slider::new(&volume).accessibility_label("Volume").value_text(|v| format!("{v} of 10").into())
let hz = SliderState::new().min(20.).max(20_000.).mapping(ValueMapping::Logarithmic);
cx.subscribe(&volume, |_, _, event: &SliderEvent, _| …)   // Start, Change, Release
```

## Input

Keys (focused thumb): arrows a step (Left/Right mirrored in RTL on a horizontal slider), Page Up/Down ten steps,
Home/End the ends; a modifier makes a key pass (`KEYS` table). Pointer: a press jumps the nearer thumb, a drag moves
it; on a range's coincident thumbs nothing moves until the drag's direction picks one (Flutter's
`_defaultRangeThumbSelector`, `select_thumb`). Touch: a tap jumps; a finger drag competes for the touch and moves the
thumb past the platform's slop ([behaviour.md](behaviour.md)). `SliderEvent::Start` comes when a pointer or finger
picks up a thumb, before its first `Change`; `Release` when it lets go and after every key or screen reader step.

Screen readers: one `Slider` node (a range: a group of two, each bounded by the other, named "Price, Minimum" /
"Price, Maximum" after Radix or by `thumb_labels`), with value, min, max and step rounded to the step's precision
(React Stately's `roundToStepPrecision`: 0.3, not 0.30000001192092896), the app's `value_text`, Increment, Decrement
and SetValue. A step that is not a positive finite number makes the slider continuous (keys move a hundredth).
`ValueMapping::Logarithmic` needs `0 < min < max` and maps linearly otherwise (gpui-base asserted). `tab_stop(false)`
leaves the Tab order; `track_focus(&handle)` lets the app focus the end thumb.

## Styling and motion

| Parts (`SliderPart`) | States set (`State`) | Motion (`SliderMotion`) | Slot |
|---|---|---|---|
| `Track`, `Range` (the fill), `Thumb` | `Hovered` (GPUI's: the thumb, or the slider for track and range), `Pressed` (a held thumb), `FocusVisible` (keyboard), `Disabled` | `thumb` (slide after a key, click or step; default `motion.toggle`) | `thumb_slot(\|thumb, value\| …)` inside each thumb |

`.part(SliderPart::Thumb, |s| …)`, `.part_state(SliderPart::Range, State::Pressed, |s| …)`, `.motion(|m| m.thumb(…))`.
`reverse(true)` fills from the thumb to the maximum. The focus ring shows for keyboard focus only
(`Window::last_input_was_keyboard`, GPUI's focus-visible rule). Reduced motion lands the thumbs at once.

## Parity

| Feature | gpui-kit | Flutter | React Aria / Radix | Here |
|---|---|---|---|---|
| Value mapping (log, custom) | `ValueMapping` | no | no | present |
| Step precision, value text | no | `semanticFormatterCallback` | `formatOptions` / `getDecimalCount` | present |
| Thumb names in a range | no | no | `getLabel` | present |
| Coincident thumbs | stuck | thumb selector | thumb swap | present (Flutter's) |
| Change start | no | `onChangeStart` | `onChangeEnd` + dragging | present |
| Reverse fill, tab stop, own focus | `reverse`, `tab_stop` | no | `inverted` | present |
| Part × state styles, motion, slot | colours | `activeColor`, `thumbColor` | render props | present |
| Min distance between thumbs | no | no | `minStepsBetweenThumbs` | deferred: one framework, equal values are valid |
| Value indicator, ticks, secondary track | no | `label`, `divisions`, `secondaryTrackValue` | no | deferred: needs the overlay tooltip / styling-heavy / media niche |
| Page step, interaction mode, haptics | no | `allowedInteraction`, Cupertino haptics | Shift+Arrow ×10 | page step: APG's 10 steps; interaction mode and haptics absent |

## Tests

`cargo test -p parallax-widgets slider`: gpui-base's tests and mapping tests as named rows, key and snap tables,
precision rows, Flutter's thumb-selector rows, coincident drags (mouse, touch), start events, value text and thumb
names through the test platform's screen reader (patch 0073), reverse, tab stop, focus handle, focus-visible ring,
and the styling contract rows.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
