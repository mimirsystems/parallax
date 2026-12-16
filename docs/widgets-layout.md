# Layout containers: spacing the container owns

Leaf widgets have no outer margin; the container they sit in owns every gap, in
[`Space`](widgets-space.md) steps. All in [layout/](../crates/widgets/src/layout/), on GPUI's flexbox.

```rust
VStack::new(Space::Section)
    .child(Section::new("Account").description("Who you are.").child(field))
    .child(HStack::new(Space::Related).child(Spacer::new()).child(cancel).child(save))
```

| Container | Lays out | Defaults (all `Styled`: an app's `.gap`, `.items_*`, `.justify_*` win) | Source |
|---|---|---|---|
| `VStack::new(space)` | top to bottom | children stretch across (fill the column) | Braid `Stack` |
| `HStack::new(space)` | reading direction, mirrored right to left | centred across (SwiftUI `HStack`) | Braid `Stack`, row |
| `Cluster::new(space)` | a row that wraps, `space` both ways | every alignment `start` | Braid `Inline`, Flutter `Wrap` |
| `Stack::wrap(run)` | wraps any stack into runs `run` apart | | Flutter `runSpacing` |
| `Section::new(title)` | title, `.description(…)`, then its children; `.tier(…)` names the surface it sits on, so its text keeps contrast ([widgets-surface.md](widgets-surface.md)) | gaps from `theme.layout.section` | Braid's no-margin rule |
| `Spacer::new()` | takes the free room (`flex_1`) | | |
| `Divider::horizontal()` / `vertical()` | a one-device-pixel line, no room taken | insets from `theme.layout.divider` | Braid `Divider` |
| `Split::horizontal(id, a, b)` / `vertical` | two panes, a draggable divider | half each, 100 px minimum | gpui-kit `Resizable` |
| `AutoGrid::min_col(id, min)` | equal columns, as many as fit ([widgets-grid.md](widgets-grid.md)) | gap `theme.layout.grid_gap` | CSS `auto-fit` |

`VStack`, `HStack` and `Cluster` all build one `Stack`. Its gap sits between children only, so no stack pads its own
edges and two containers never pad twice. Flutter's other `Wrap` alignments are GPUI calls: `alignment` is
`justify_*`, `runAlignment` `content_*`, `crossAxisAlignment` `items_*` (same values: wrap.dart's `_distributeSpace`
is CSS justify-content).

## `fill`: the flexbox trap, pre-fixed

`stack.fill(scroll_view)` adds a child that takes the stack's free room and may shrink below its content: `flex_1` and
a zero minimum on the stack's axis. Without it a list in a stack grows to its full length and never scrolls. Taffy 0.15
(`compute/flexbox.rs` step 4.5, CSS Flexbox §4.5 `min-size: auto`) gives a flex item with no `min_size` and visible
overflow a minimum main size of its min-content size; only a scroll container gets zero. The stack must itself be
bounded (`size_full`, or `fill` in its own parent stack). A stack never sets a zero minimum on itself: inside a
scrolling flex column its children would shrink instead of overflowing.

## Section

| Gap (`SectionGaps`) | Step | Why |
|---|---|---|
| `title_description` | `Tight` | parts of one item |
| `heading_body` | `Related` | the heading belongs to what it heads |
| `body` | `Related` | items of one group |

A missing description or body leaves no gap. Sections sit `Space::Section` apart in their `VStack`. Override per
section with `.gaps(…)`, or for every section through `theme.layout.section`.

## Divider

Zero size on its stack's axis, stretched across, the line painted on whole device pixels (one device pixel thick, at
any scale), so the gaps either side are the stack's. Insets: `.inset(start, end)` > `theme.layout.divider` (zero, edge
to edge; a look with UIKit's inset separators sets `inset_start`). The start mirrors right to left. Colour: `.color(…)`
> the theme's `border`.

## Split

The divider is a one-device-pixel line with a hit band `theme.layout.split.hit_padding` past each side: the `Inline`
step (gpui-kit's 4 px) for a fine pointer, `Related` on a touch density. A finger competes for the drag on the pane axis
([touch-drag.md](touch-drag.md)), so a tap on the band stays a tap. Keys on the focused divider (role `Splitter`): arrows
along the axis move by `key_step` (`Group`), Home and End go to each pane's minimum. The split keeps the first pane's
share under its id (`.initial_fraction(…)` sets the start), so a window resize keeps the proportion; `.on_resize(…)`
hears each change. `.min_sizes(a, b)` > `theme.layout.split.min_pane`. The split fills its parent and never scrolls.

## Layout motion

A stack is a `ParentElement`, so parallax-motion's `.animated_layout(scope, transition)`
([motion-layout-siblings.md](motion-layout-siblings.md)) works on it as on a `div`:
`VStack::new(Space::Related).animated_layout("inbox", Spring::GENTLE).keyed_children(rows)`. Children added before the
call (a `fill` child included) do not animate.

See it: `cargo run -p widgets -- --page layout` ([layout.rs](../examples/widgets/src/layout.rs)). Ledgers:
[braid](../third_party/braid/PORTED.md), [flutter](../third_party/flutter/PORTED.md) (`wrap.dart`),
[gpui-kit](../third_party/gpui-kit/PORTED.md) (`resizable`).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
