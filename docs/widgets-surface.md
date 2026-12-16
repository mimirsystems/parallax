# Surface depth

A card, sheet or popover on the page paints the theme's own `surface`, exactly as before. Put one inside another (a
card in a card, a sheet over a card) and it steps a tone further, and the controls, lines and muted text inside resolve
their colours against the tier they sit on, so a field in a nested card is never grey on the same grey. Code:
[surface.rs](../crates/widgets/src/surface.rs).

## The tier is a value passed down

[`SurfaceTier`](../crates/widgets/src/surface.rs) is `Ground`, `Raised1` … `Raised4`. A container takes the tier it sits
on (`.tier(t)`, Ground by default), paints `t.up()`, and hands `t.up()` to its `.content` closures:

```rust
Card::new("trip").content(|tier, _, _| {
    div()
        .child(Text::muted("Three days by the sea").tier(tier))
        .child(Switch::new("wifi", wifi).label("Wi-Fi").tier(tier))
        .child(Card::new("nested").tier(tier).content(|tier, _, _| Slider::new("v", 40.).tier(tier)))
})
```

Why an argument (owner decision, 2026-12-08): GPUI has no typed context a parent can hand to descendants during
render; its inherited stacks live on `Window`, and `cx.theme()` reads globals. A scope would need new state on
`Window` or a global stack. A closure argument is visible at the call site and costs nothing; a control given no tier
is `Ground`, today's look.

| Container | `.tier(t)` | Tiered content |
|---|---|---|
| `Card`, `ElasticCard`, `Dialog` (dialog and sheet) | what it sits on; paints `t.up()` | `.content(\|tier, window, cx\| …)` (mixes with `.child` in order) |
| `Popover` | what its trigger sits on | `.content_on(\|tier, state, window, cx\| …)` (`content` keeps its signature) |
| `NavigationDrawer` | what its column sits on; paints no surface | `.content(…)` below the destinations, given `t` |

Controls taking `.tier(t)`: generic `Button` / `Switch` / `Slider`, `ElasticField`, `ElasticSelect`, `Text`, and
`Section`, `Form`, `Prose` for the text they set. An app-drawn glass panel paints `theme.material_on(material, t)` and
passes `t.up()` by hand. Layout containers (VStack, Section, Form, Split) do not step a tier.

## Colours per tier

`theme.colors_on(tier)`: where the tier's tone step is 0 (Ground and Raised1) it is `theme.colors` unchanged, so the
page and a container on it are the approved look. Above, every role measured from what it sits on (background,
surface, secondary and its hover and active, muted, accent, border, input) moves by the step (CIELAB L\*, hue and
saturation kept), so a control keeps its step from its surface. Muted text then moves further, if needed, to keep
`theme.surfaces.muted_contrast` (4.5:1, WCAG 1.4.3) against the stepped surface, with Material's contrast tone solver
(`Contrast.lighter` / `darker`). Accents and text on fills stay. The five tiers are worked out once, by
`Theme::resolve` (the presets, `Theme::set` and `set_for_window` call it), so `colors_on` is a lookup; changed
`colors` or `surfaces` on an installed theme are still honoured, worked out per call until `resolve` runs again.

`theme.ground(tier)` is what a control actually sits on: the background on Ground, the tier's surface above. The
switch's off track (3:1) and a ghost button's label are checked against it.

`theme.material_on(material, tier)`: the material itself where the inner tier does not step; deeper, a solid's colour
or a backdrop's tint and fallback become the inner tier's surface (glass optics and tint strength stay).

## The tone table

`theme.surfaces.tones`, Ground first. The neutral preset uses `SurfaceTokens::material3(appearance)`: Material 3's
`surfaceContainerLow`, `Container` and `High` tones less its `surface` tone, at standard contrast
(material-color-utilities `color_spec_2021.ts`), starting at Raised2:

| Appearance | M3 tones (surface, Low, Container, High) | Steps (Ground … Raised4) |
|---|---|---|
| Light | 98, 96, 94, 92 | 0, 0, −2, −4, −6 (containers darken) |
| Dark | 6, 10, 12, 17 | 0, 0, +4, +6, +11 (containers lighten) |

Apple's base and elevated backgrounds (dark `systemBackground` black, `secondarySystemBackground` #1C1C1E, from
[roles.rs](../crates/platform/src/system_colors/roles.rs)) step the same way. A look sets its own steps in
`theme.surfaces.tones`; all zeros keeps every surface in the theme's `surface`. A widget's `.part(…)` style wins.

## Demo

`cargo run -p widgets -- --page surface` (add `--appearance dark`): controls on the ground, in a card, in a card in a
card and on glass, and a non-modal bottom sheet ([surface.rs](../examples/widgets/src/surface.rs)).

Ported: [third_party/material-color-utilities/PORTED.md](../third_party/material-color-utilities/PORTED.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
