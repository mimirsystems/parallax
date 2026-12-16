# AutoGrid: as many columns as fit

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

[`AutoGrid`](../crates/widgets/src/layout/grid.rs) lays its children out in equal columns, as many as its own width
holds, each at least `min` wide: CSS `grid-template-columns: repeat(auto-fit, minmax(min, 1fr))` in one call. Cards
reflow from four columns to one as a window or pane narrows, with no width arithmetic in app code.

```rust
use parallax::widgets::{AutoGrid, Card, Space};
AutoGrid::min_col("trips", px(240.))
    .gap(Space::Group) // optional: the theme's `layout.grid_gap` otherwise
    .children(cards)
```

## The rule

The column count is CSS Grid's auto-repeat rule ([css-grid-1 §7.2.3.2](https://www.w3.org/TR/css-grid-1/#auto-repeat),
"Repeat-to-fill"): the largest count of `min` tracks with their gaps that fits the width, and one if none does. A grid
`W` wide with gap `g` holds `n` columns when `n·min + (n − 1)·g ≤ W`, so

```
columns = max(1, min(floor((W + g) / (min + g)), children))
```

The upper clamp is `auto-fit`'s: tracks no child fills collapse, so two cards in a wide grid share its width. The
columns are GPUI's own grid (`.grid().grid_cols(n)`, whose tracks are `minmax(0, 1fr)`), so they stay equal and the
rows are as tall as their tallest child. Nothing is ported, so there is no ledger row.

With `min` 240 and the standard gap (28): four columns from a 1044 px wide grid, three from 776, two from 508, else one.

## The width

`W` is the grid's own width, measured as [`SizeClassLayout`](widgets-adaptive.md) measures it (the same element
underneath): kept under the grid's id, so the id must be unique among its siblings. The first frame uses the window's
width; a change redraws with the new width on the next frame. The grid fills its parent's width: never set its
width, or the measure would chase itself.

## Tokens

| Value | Default | Why |
|---|---|---|
| `theme.layout.grid_gap` | `Space::Section` (28 at standard density) | `Space::Group.next()`: a grid usually holds cards padded by `Group`, and the gap between padded siblings is the next step up ([widgets-space.md](widgets-space.md)) |

Precedence: `.gap(…)` on the instance, then the theme's, then the derived default above.

## Try it

`cargo run -p widgets -- --page grid`: eight cards; resize the window to watch them reflow
([examples-widgets.md](examples-widgets.md)). [`--page shell`](widgets-navigation-shell.md) uses one per destination.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
