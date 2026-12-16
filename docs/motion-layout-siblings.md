# Motion: siblings that move, and the flexible app bar title

Three opt-ins on what [motion-layout-transitions.md](motion-layout-transitions.md) already has:
`.layout(id, transition)` on one element (patch 0096's bounds history, [motion-layout-hooks.md](motion-layout-hooks.md)).
None adds a second animation system.

## `.animated_layout(scope, transition)` on any parent

[`AnimatedLayoutExt`](../crates/motion/src/implicit/layout.rs), on every GPUI `ParentElement`, in the facade prelude:

```rust
div().flex().flex_col().gap_2()
    .animated_layout("inbox", Spring::GENTLE)
    .keyed_children(mails.iter().map(|mail| (mail.id, mail_row(mail))))
```

Each child added after it is wrapped in `.layout(id, transition)`, so when a sibling is inserted, removed, resized or
moved the others travel from where they were painted to their new layout. The id is `NamedChild(key, scope)`:
`scope` names the parent window-wide (patch 0096's records are window-wide). Keys:

| Added with | Known by | Right for |
|---|---|---|
| `keyed_child(key, child)`, `keyed_children((key, child)…)` | the key | children inserted, removed or reordered |
| `child`, `children` (GPUI's `ParentElement`) | position | siblings that resize in place (a banner's height, an expander) |

`transition` is any `LayoutTransition`: a `Spring`, a `Timing` or any `Transition` (all three become a
`LinearTransition`: [presets.rs](../crates/motion/src/implicit/presets.rs)), or a Reanimated preset. `Styled` and
`InteractiveElement` pass through to the parent. A new child rests where it first lays out; a removed one goes at
once (fade them with `Presence`, [motion-chains.md](motion-chains.md)). Sizes are not interpolated (why: the
transitions doc); wrap a resizing child in `animate_size` for that.

## `List::animated_layout(true)`

[list.rs](../crates/widgets/src/list.rs): every row of the list's sections (or `ListSection::animated_layout` on a
section shown alone) moves by `ListMotion::reorder` (the theme's swipe spring), keyed by the row's id under the
section's id. Each row sits in a slot `div` of its own, and the slot is what moves: a drag reorder's shift moves the
row inside it, so dragging is not a layout change. On a drop the rows that made room cancel out (slot and shift move by
one spring, in opposite directions); the dropped row lands by its own `Shift::Land`, so its slot jump uses a zero
`Timing`. `VirtualList` is not covered (rows come and go with the viewport).

## `AppBar::flexible_title(FlexibleTitle::default())`

Flutter's `SliverAppBar` with a `FlexibleSpaceBar` title, ported in
[app_bar/flexible.rs](../crates/widgets/src/app_bar/flexible.rs) (ledger: [PORTED.md](../third_party/flutter/PORTED.md)):
one title that shrinks from `expanded_scale` (Flutter's 1.5) times its toolbar size into the toolbar, rising as the
large-title row collapses. `t = 1 − shown / delta` (0 expanded, 1 collapsed), scale `expanded_scale → 1`. Where it is:

| Value | Derived from | Why |
|---|---|---|
| start | the toolbar title slot | Flutter's default 72 is the 56 leading box plus 16 spacing: the toolbar title's start |
| bottom | the toolbar title, centred in `nav.app_bar_height` | Flutter's 16 centres `titleLarge` in a 56 bar |
| scale | the font size, `title.size × text scale × scale` | sharp text; same visual width as Flutter's `maxWidth / scale` |

It follows the scroll offset ([`scroll`](../crates/widgets/src/app_bar.rs), `scroll_offset`), drawn each frame, so it
has no transition and reduce motion leaves it alone. Dropped: `background`, `CollapseMode`, `StretchMode`s.

## Reduce motion

Layout moves follow the `LayoutTransition` row of [the reduce-motion table](motion-reduce.md): reduced,
they jump. `AnimatedLayout::with_reduce_motion` and `LayoutAnimated::with_reduce_motion` override it; the list passes
`theme.motion.reduce_motion`.

## See it

Guide demos `animated_layout` ([guide/motion.md](../guide/motion.md)), `list_layout`
([guide/widgets-lists.md](../guide/widgets-lists.md)) and `flexible_title`
([guide/widgets-navigation.md](../guide/widgets-navigation.md)); build the site with
[docs-site.sh](../scripts/docs-site.sh) ([docs-site.md](docs-site.md)).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
