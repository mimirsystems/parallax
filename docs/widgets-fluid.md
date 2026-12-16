# Fluid controls: hug or fill, shrink guards, one baseline

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The generic (elastic) widgets size themselves, so app code has no width arithmetic. [`fluid.rs`](../crates/widgets/src/fluid.rs)
holds the contract ([`Width`](../crates/widgets/src/fluid.rs): `Hug`, `Fill`, `Fixed(px)`), applied at each widget's
root; [`capsize.rs`](../crates/widgets/src/capsize.rs) the text-box trim and the shared first baseline.

```rust
use parallax::widgets::generic::{Button, Switch, TextField};
VStack::new(Space::Related)
    .child(Switch::new("wifi", on).label("Wi-Fi"))        // a full-width row: label left, switch right
    .child(TextField::new("name", name).max_w(320.))      // fills its column, up to 320 px
    .child(HStack::new(Space::Related).child(Button::new("ok", "OK")))  // hugs "OK"
```

| Widget | Default | Least width while filling (each a method on its metrics) |
|---|---|---|
| Button, badge, avatar, segmented control | Hug, never squeezed (`flex_none`); a button's `.sizing(Width::Fill)` is full-width, its content centred | the button's label width |
| Switch, checkbox | Hug with no label; with `.label(…)` Fill (owner decision, 2026-12-08) | ring room + glyph + gap + one target T of label (`min_row`) |
| Radio group | Fill | the same, per row (`min_row`) |
| Slider | Fill | thumb + T of travel = 68 (`min_width`) |
| Text field, search, select trigger | Fill | both icon columns + T of text (`FieldMetrics::min_width`) |
| Card | Fill | 2 · pad + T (`CardMetrics::min_width`) |
| Progress bar, banner | the width they are made with; `.sizing(Width::Fill)` fills | thickness; 2 · pad + T |
| Spin button, button group | the fixed 300 px they had, never squeezed | — |
| Combobox | the fixed 300 px it had; `.sizing(Width::Fill)` fills (its list and sheet follow) | `FieldMetrics::min_width` |

Every builder that fills also takes `.max_w(px)` (a cap) and `.sizing(Width)`; `.width(px)` still fixes it
(`Width::Fixed`), so existing code keeps its pixels. At the old 300 px default a column of 300 px draws the same
pixels: paint code reads the laid-out bounds, never a stored width.

- **Hug means `flex_none`.** A control's layout box is what it paints. Before this, a button in a narrow `HStack`
  was shrunk by flexbox while it still painted its full label, so neighbours overlapped. Hug and Fixed boxes are
  never squeezed; text beside them (`Text`) wraps between words instead.
- **Shrink guards.** Labels the controls paint themselves (switch, checkbox, radio, slider, select value) are cut
  at the end with an ellipsis to the room left beside the glyph (`fitted_line`, GPUI's `truncate_line`, kept whole
  when the shaped text fits).
- **The generic `Button` is label-only by default**: no icon and no icon slot, the label centred. `.icon(…)`,
  `.trailing_icon(…)` or `.icon_only(…)` bring the icon slot back. Loading and done fade the label and put the
  spinner and tick on the centre (MUI `LoadingButton`, `loadingPosition="center"`). `ElasticButton` keeps its
  defaults; `.label_only()` opts in.

## One first baseline

Every 44 px control centres its text's **caps** on its box (`first_baseline(top, height, cap, scale)`: baseline =
top + round((h + cap) / 2) in device px), as the button already did. The field and select move their value row onto
it (`value_shift`; an unlabelled select now centres its value and always shows its placeholder). A label beside them
uses `Text::body("Email").cap_trimmed()`: Capsize's leading trim (`cap_trim`, ported from
[Capsize](https://github.com/seek-oss/capsize) `precomputeValues.ts`, ledger
[third_party/capsize/PORTED.md](../third_party/capsize/PORTED.md)) makes its box exactly its cap height, so an
`HStack` (items centred) puts every baseline on one line. Controls set at different sizes (button 15 px, field 14)
can still differ by the rounding of half a cap-height difference: at most one device pixel.

**Why not Taffy's baseline alignment.** GPUI exposes `items_baseline()`, but its leaf measure returns only a size,
so Taffy sees no baseline: a leaf aligns by its bottom, a container by its top. Real baseline alignment needs a fork
patch to GPUI's measure (a first-baseline output); not done here.

## See it

`cargo run -p widgets -- --page fluid`: the controls at 240, 360 and 600 px columns, long labels at 240 px, and the
baseline row with the guide line ([fluid.rs](../examples/widgets/src/fluid.rs)). Related:
[widgets-layout.md](widgets-layout.md), [widgets-generic.md](widgets-generic.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
