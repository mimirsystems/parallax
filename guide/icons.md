# Icons

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

The whole Lucide set is built in as `parallax::icons`: about 2,200 icons, stored as SVG path data on a 24 grid and
stroked by GPUI at any size. Use Lucide's names (`circle-check`, `house`) or any Lucide alias (`check-circle`,
`home`), as on lucide.dev. Lucide is outline only, so there are no filled icons.

```rust
use parallax::icons::icon;
icon("search").size(px(20.)).color(theme.colors.primary)
```

With no colour an icon takes the text colour in effect. An unknown name draws nothing and logs a warning, never a
box. The look's numbers are fields of `IconStyle`: `size` (16, 20 or 24), `stroke` (2 at the 24 grid, scaled with
size), `cap`, `join`, `color`. Precedence: the instance, then `theme.parts.icons`, then the default; the box and
stroke land on whole device pixels, so lines stay crisp.

## Override and add

The theme holds the set, an `IconSet`; replace a built-in or add a name with path data or an SVG:

```rust
theme.parts.icons.set = theme.parts.icons.set
    .with("search", &["M11 4a7 7 0 1 0 0 14"])?       // path data on the 24 grid
    .with_svg("logo", include_str!("logo.svg"))?;     // a 24 x 24 SVG of strokes
```

`IconSet::with_grid(15.)` (before `with`) draws the app's own icons on another grid than 24; `with_svg` then wants that `viewBox`.

`with_svg` reads `<path>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`, `<polyline>` and `<polygon>`; another
`viewBox` is refused.

## Morph

Paired icons share one skeleton, so `Icon::morph("plus", "x", t)` blends them instead of jumping: plus and x, menu
and x, menu and arrow left, chevron down and up, arrow right and check, play and pause. Under reduce motion pass
`t` as 0 or 1.

Next: [Theming](theming.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
