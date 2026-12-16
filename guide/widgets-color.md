# Colour picker

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The colour picker (`color_picker::elastic`): a saturation and brightness area, a hue bar and a swatch with the hex
value. Its thumbs are knobs that stretch with speed. Like every generic picker it is a `pickers::Picker` over a
`PickerState`, here around a `ColourModel`.

```rust demo=color_picker
fn demo_color_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::color_picker::elastic::{ColourModel, ColourTuning};
    let picker = window.use_keyed_state("color", cx, |_, cx| PickerState::new(ColourModel::new(ColourTuning::default(), 0.), cx));
    Picker::new(&picker, 256.).label("Colour")
}
```

Subscribe to `pickers::Changed` (the hex value) to react to a change, and read the colour from the model:

```rust
cx.subscribe(&picker, |this, picker, _: &pickers::Changed, cx| {
    this.colour = picker.read(cx).model.colour();   // an Hsla
    cx.notify();
}).detach();
```

Sizes and feel come from `theme.parts.pickers.colour` (`ColourMetrics`, `ColourTuning`); `Picker::metrics(..)` and
`.tuning(..)` override one instance. The OS's own picker is `pick_colour` in [System UI](system.md).

Reference: [docs/widgets-color-picker.md](../docs/widgets-color-picker.md).

Next: [Theming](theming.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
