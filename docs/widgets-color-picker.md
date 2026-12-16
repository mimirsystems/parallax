# Colour picker

[`color_picker.rs`](../crates/widgets/src/color_picker.rs) ports gpui-base's colour picker state, hex parsing and
swatch ([ledger](../third_party/gpui-kit/PORTED.md)), with React Aria's colour area, slider and swatch picker as the
oracle for keys, value text and HSB maths ([ledger](../third_party/react-aria/PORTED.md)). Styling contract:
[widgets-styling.md](widgets-styling.md). Its demo screen and checks: [examples-widgets.md](examples-widgets.md),
[widgets-checks.md](widgets-checks.md).

```rust
let accent = cx.new(|cx| ColorPickerState::new("accent", cx).default_value(rgb(0x3366cc)));
ColorPicker::new(&accent).accessibility_label("Accent").alpha(true).swatch(rgb(0xef4444), "Red")
cx.subscribe(&accent, |_, _, event: &ColorPickerEvent, _| …)   // Change(Hsla) while it moves, Release(Hsla) when done
accent.read(cx).value(); accent.read(cx).hex();                  // Hsla; "#3366CC" ("#RRGGBBAA" when translucent)
```

It is inline; put it in a `Popover` or a `Dialog` to open it from a button. The state names every node after its id:
`<id>` (the group), `-area`, `-saturation`, `-brightness`, `-hue`, `-alpha`, `-hex`, `-swatches`, `-swatch-<n>`.

## Input

| Part | Keys | Pointer and touch | Screen reader |
|---|---|---|---|
| Area (saturation × brightness) | React Aria's `AREA_KEYS`: arrows a step (Shift: 10), Page Up/Down 10 on brightness, Home/End 10 on saturation, mirrored in RTL; the moved channel takes focus | a press takes the colour under it, a drag follows; a finger down takes it at once and the page does not scroll from the area (React Aria's `touch-action: none`) | a group "<label>, Color picker" holding one slider per channel: value text names all three channels ("Saturation: 75%, Brightness: 80%, Hue: 220°") until a step, then the stepped one; Increment, Decrement, SetValue |
| Hue, alpha | the `Slider`'s ([widgets-slider.md](widgets-slider.md)) | the slider's | sliders "Hue" ("220°"), "Alpha" ("100%") |
| Hex field | a `TextField` "Hex": `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` take effect as typed; other text waits; Enter or leaving shows the value again | | the field's |
| Swatches | one Tab stop, arrows move, Enter or Space chooses | click or tap chooses | a list box "Swatches", an option per swatch named by the app or its hex, the value's selected |

Events: `Change` on every move, `Release` when a drag lets go, a key, screen reader or swatch step, or the field submits
or loses focus after typing (React Aria's `onChangeEnd`). A grey keeps the hue it had and black its saturation too.
`track_focus(&handle)` lets the app focus the area; `disabled(true)` makes every part inert.

## Styling and motion

| Parts (`ColorPickerPart`) | States set | Motion (`ColorPickerMotion`) | Theme (`theme.color_picker`) |
|---|---|---|---|
| `Area`, `AreaThumb`, `SliderTrack`, `SliderThumb` (forwarded to both sliders), `Preview`, `Swatch` | `Pressed` (area held), `FocusVisible` (area thumb, swatch), `Hovered`, `Selected` (swatch), `Disabled` | `thumb` (area and slider thumbs; default `motion.toggle`) | `ColorPickerTokens`: `area_height`, `thumb`, `swatch` |

The hex field takes the theme's text field look (no part of its own yet).

## Parity

| Part | React Aria | GPUI Kit | Here |
|---|---|---|---|
| 2-D area | `ColorArea` | none | present (HSB, React Aria's keys and value text) |
| Hue / alpha sliders | `ColorSlider` | HSLA sliders | present, on `Slider` |
| Hex field | `ColorField` | `Input` with a pattern | present, on `TextField` |
| Swatches | `ColorSwatchPicker` (list box) | swatch radios | present (list box) |
| Colour names in value text | `getColorName` (OkLCH tables) | no | not built: locale tables |
| Wheel, eyedropper, other spaces, popover trigger | `ColorWheel`, `parseColor` | trigger + palette popover | not built: a full picker |

## 8-bit channels

`parallax::widgets::color8` (`to_rgba8`, `from_rgba8`, `to_hex`, `from_hex`) is the picker's one rule from 0–1 to 8
bits (clamped, the nearest step) and its hex text; parallax-system's OS pickers answer through it too.

## Tests

`cargo test -p parallax-widgets color_picker`: gpui-base's hex rows, React Aria's HSB conversions, area keys and value
text as tables; keys, mouse drag, touch, screen reader, typing, swatches, disabled and the styling rows through the
test platform. The demo's Colour screen rows run on every target ([widgets-checks.md](widgets-checks.md)).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
