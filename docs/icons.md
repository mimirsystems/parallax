# Icons

[`parallax-icons`](../crates/icons/src/lib.rs) (`parallax::icons`): the whole [Lucide](../third_party/lucide/PORTED.md)
set (2177 icons, 2512 names with aliases, Lucide `1.89.0`) as SVG path data, drawn by GPUI's `PathBuilder` on Lucide's
24 grid, 2 px stroke, round caps and joins. Lucide is outline only: there are no filled icons (a few tiny dots Lucide
fills are drawn as strokes, which covers them the same).

## Use

```rust
use parallax::icons::icon;
icon("search").size(px(20.)).color(theme.colors.primary)   // instance over theme over default
```

Names are Lucide's (`circle-check`, `house`), every Lucide alias (`check-circle`, `home`, deprecated ones too) and
Parallax's own 101 names from before the full set ([`PARALLAX_NAMES`](../crates/icons/src/names.rs): `back`, `cart`,
`share` …), which win where a Lucide name is spelt the same. With no colour the icon takes the text colour in effect
(`currentColor`). An unknown name draws nothing and logs a warning (never a tofu box).

## Look: [`IconStyle`](../crates/icons/src/style.rs)

Every number is a field with a cited default: `size` (16/20/24 = 8u/10u/12u, u = 2), `stroke` (2 at the 24 grid,
scaled with size), `cap`, `join` (round), `color` (`Inherit` or a theme role), `min_stroke_device_px` (1).
Precedence: `IconOverride` on the instance, then `IconTheme::style` (`theme.parts.icons`), then the default.
The box and stroke land on whole device pixels, and the stroke never goes under one, so lines stay crisp at any size.

## Override and add

The theme holds the set: `theme.parts.icons.set`, an [`IconSet`](../crates/icons/src/set.rs). Every
`IconSet::default()` shares the one built-in table (parsed paths included), and painted paths are cached by
drawing, size and position, so a repaint builds again only the icons that moved or changed.

- `set.with("search", &["M11 4a7 7 0 1 0 0 14 …"])` replaces a built-in or adds a name (absolute and relative
  M L H V C S Q T A Z; strokes on the 24 grid).
- `set.with_grid(15.)` puts the set's own drawings on a 15 x 15 grid (default 24), before `with` and `with_svg`: they are
  scaled from it and the stroke is in its units; built-ins stay on 24 (`IconSet::grid_of(name)` says which).
- `set.with_svg("logo", svg_text)` reads a 24 x 24 SVG (the set's grid): `<path d>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`,
  `<polyline>`, `<polygon>`. A different `viewBox` is refused. Comments, `<?…?>`, CDATA and `<!DOCTYPE>` are skipped
  whole (a commented-out shape is not drawn); a `<rect>` radius follows SVG's rule (one given serves both, each
  capped at half its side, negative refused); an odd `points` count is an error.

## The generated table: updating Lucide

[`generated/lucide.rs`](../crates/icons/src/generated/lucide.rs) is written by
[`parallax-icons-gen`](../crates/icons-gen/src/main.rs) and committed, so crates.io builds never fetch. Never edit it.

```sh
scripts/lucide-fetch.sh 1.90.0                  # icons/*.svg + *.json into target/lucide/1.90.0 (git-ignored)
cargo run -p parallax-icons-gen -- 1.90.0       # rewrites generated/lucide.rs, prints name clashes
```

The generator turns shapes into path strings with `svg_paths` (the same code `with_svg` uses), reads `aliases` from
each `.json`, and keeps static tables (`ICONS`, `ALIASES`, `LUCIDE_TAG`): one copy of the data, no code per icon.
Precedence per name: Parallax name, then Lucide name, then Lucide alias. A `PARALLAX_NAMES` target Lucide dropped
fails the run. After it: diff the output, update the tag in [PORTED.md](../third_party/lucide/PORTED.md), `NOTICE`
and the CHANGELOG. [`fetch`](../scripts/lucide-fetch.sh) takes release tags only (track releases, never `main`).

## Morph

[`MORPHS`](../crates/icons/src/morph.rs) (hand-written, the generator never touches it): plus/x, menu/x,
chevron-down/chevron-up, arrow-right/check, play/pause, drawn originally on one skeleton (same commands, same order),
so `Icon::morph("plus", "x", t)` interpolates and never teleports. `morph(a, b, t)` does it for any two drawings that
share a skeleton; others return `Error::Skeleton`. A pair's endpoints are its own drawings, close to but not
identical with the Lucide icons. Reduced motion may pass t = 0 or 1.

Harness page: `cargo run -p widget-harness -- --icons` (every icon with its name, a name search, size, stroke,
colour, keylines, morph scrubber). Credits: [NOTICE](../NOTICE).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
