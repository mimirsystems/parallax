# Button

[`button.rs`](../crates/widgets/src/button.rs), the reference widget for the [styling contract](widgets-styling.md).
Overview: [widgets.md](widgets.md).

`Button::new(id).variant(ButtonVariant::Primary).size(ControlSize::Large).child("Save").on_click(…)`. Its hit area is
at least `size.min_touch_target` on each axis (Flutter's padded tap target), with the visible box centred in it.
Enter and Space click when focused, a tap clicks once, disabled buttons are skipped by Tab and read as disabled. As a
popover's trigger it reads as expanded while open (`Selectable::open`). `.toggled(bool)` makes a toggle button
(`aria-pressed`, selected look while on); `.loading(bool)` keeps its look, focus and Tab stop but ignores hover,
presses and keys; `.on_hover(f)` hears mouse and pen hover, never a tap (no sticky hover on touch screens). The
visible box's height is a minimum and its label follows the OS text scale. Variants: `Primary`, `Secondary`,
`Outline`, `Ghost`, `Danger`, and for looks with them `Elevated` (a raised surface), `Fab` (a floating action) and
`Chip` (a compact choice, filled while selected); every look styles each through its sheet. With an icon and no label
the visible box is a square of the control's height (an icon button).

| Parts (`ButtonPart`) | States it sets | Motion (`ButtonMotion`) |
|---|---|---|
| `Root` (hit box, focus ring; also GPUI `Styled`), `Surface` (visible box), `Label` (`.label(text)`), `Icon` (`.icon(element)`, `icon_size` square, before the label) | `Hovered`, `Pressed`, `FocusVisible` (root), `Selected`, `Busy`, `Disabled` | `hover` (`theme.motion.hover`) |

| Feature | gpui-kit | Flutter | React Aria / RN | Parallax |
|---|---|---|---|---|
| Toggle (`aria-pressed`) | `toggled` | `ToggleButtons` | `useToggleButton` | present |
| Loading / pending | `loading` | — | `isPending` | present (`aria-busy`) |
| App hover handler | `on_hover` | `onHover` | `onHoverChange` | present |
| No hover after a tap | — | no hover on touch | `useHover` | present |
| OS text scale | — | `textScaler` | `allowFontScaling` | present |
| Tooltip shortcut, ButtonGroup, DropdownButton, long press, link variants | yes | some | some | deferred: separate widgets or part styles; long press via GPUI gestures later |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
