# parallax-style: morphs and choreography

The motion half of [parallax-style](plugin-style.md).

## Shared elements and layout morphs ([layout_id.rs](../plugins/style/src/layout_id.rs))

**What.** `LayoutIdExt` on every styled element (`div`, `svg`, `img`, `Stateful<Div>`):
`.layout_id(id)` is Framer Motion's `layoutId` / CSS `view-transition-name`; `.morph_layout(id)` is Framer's `layout`
prop. Elements sharing a layout id morph into each other: render the id on a new element (another parent) in the same
frame the old one goes, and it morphs from where the old one was painted. The same element moving or resizing morphs
too. Options on the returned `LayoutMorph`: `.with_transition(Spring::GENTLE)` (Framer's `transition`; default the
theme's `motion.indicator`, `Spring::SNAPPY` with no theme), `.with_trailing_transition(..)` (the edges trailing the
travel; unset, the same; `span::trailing(&t)` is the tab bar's 15% slower) and `.with_reduce_motion(..)` (default the
theme's; reduced, it jumps). It forwards `Styled`, `ParentElement` and the interactive traits, so styling chains on.

```rust
// Framer: {selected && <motion.div layoutId="pill" className="absolute inset-0 rounded-full" />}
tab.when(selected, |tab| tab.child(div().layout_id("tabs-pill").absolute().inset_0().rounded_full().bg(accent)))
// Framer: <motion.div layout style={{ width: open ? 320 : 120 }} />
div().morph_layout("panel").w(px(if open { 320. } else { 120. }))
```

**How.** FLIP: each id's painted bounds go into the window's bounds history (fork patch 0096), which keeps one frame,
so an id not painted last frame is forgotten. Each element's morph (two parallax-motion `Span`s, x and y: an edge
whose target stays put stays still across retargets; the edge leading the travel runs `with_transition`, the other
the trailing one, as the tab bar's pill) is GPUI keyed element state, dropped when it stops rendering. A move offsets
the element in prepaint (hitboxes follow). A size change lays the element out again, each frame of the morph, at the
morph's size over an empty slot laid out with the element's own style: real sizes, so corners stay round and text
reflows, and a size the app or parent changes mid-morph retargets at once (Framer). A window resize jumps every morph to its new layout (Framer blocks layout animations while it resizes). A morph inside another works in the outer morph's layout space, so the outer offset is not animated twice. Idle: no frames.

**Limits.** Ids are window-wide: scope them by name (`format!("{list}-pill")`, Framer's `LayoutGroup`). A morph needs
the old and new element in consecutive frames. The first frame of a size change shows the new size at the old place.
The morph paints at its place in the tree: over what painted before it, under what paints after. Only `Styled`
elements (not `RenderOnce` components). Size morphs relayout per frame; a scale FLIP (`Draw`'s `Scaled` row, patch
0176's matrix) would skip that but stretch corners and text. An `auto` (content-sized) size that changes mid-morph is
seen when the morph ends: the empty slot can't measure content.

## Choreography: stagger, keyframes, scroll timelines

[choreo.rs](../plugins/style/src/choreo.rs) and [scroll.rs](../plugins/style/src/scroll.rs), on parallax-motion's
chains ([motion-chains.md](motion-chains.md)). Stagger is ported from Motion's `stagger.ts` (MIT).

| Web | Parallax |
|---|---|
| `animation-delay: calc(var(--i) * 40ms)` | `row.animate(("row", i)).stagger(i, ms(40))` |
| Framer `staggerChildren`, `stagger(0.04, { from: "center", ease, grid })` | `list.stagger_children(stagger(ms(40)).from(StaggerFrom::Center))` |
| `@keyframes` / Framer `x: [0, 100, 50]`, `times`, `ease` | `keyframes([(0.0, a), (0.4, b), (1.0, c)]).ease([Curves::EASE_OUT])` |
| keyframes as an animation | chain rows `fade_keyframes`, `scale_keyframes`, `move_keyframes`, `tint_keyframes` (OKLab) |
| Framer `animate(x, [..], { repeat, repeatType })` | `motion.drive(KeyframesDriver::new(k, ms(800))?.repeat(RepeatType::Mirror, Iterations::Infinite))` |
| `animation-timeline: scroll()` | `chain.scroll_timeline(&handle, scroll())` |
| `animation-timeline: view(); animation-range: entry` | `chain.scroll_timeline(&handle, view(i, ViewRange::Entry))` |
| Framer `useTransform(scrollY, [0, 300], [0, -100])` | `scroll_value(&handle, [0., 300.], [px(0.), px(-100.)])` |

```rust
div().children(
    cards.animate_list("cards", Duration::ZERO).fade_in().slide_y(0.2, 0.0)
        .stagger_children(stagger(ms(40)).from(StaggerFrom::Center)),
)
```

- Keyframe times are clamped to `[0, 1]` and sorted; holds fill before the first and after the last; default easing per
  segment is ease-in-out (Framer's). No frames: nothing animates (`KeyframesDriver::new` returns an error).
- On a chain, keyframes run over the row's duration; repeat with the chain's `.repeat(reverse)` (loop or alternate);
  a count: `.on_play(|c, _, _| { c.repeat(Repeat { count: Some(3), ..Default::default() }).ok(); })`. Mirror is the
  driver's only.
- `stagger_children` replaces the list's `interval`; the list's `animate_delay` is Framer's `delayChildren`.
- Scroll timelines request no frames: scrolling re-renders the view and the chain sits at the scroll's progress
  (`auto_play(false).value(p)`). `view()` needs the element to be child `i` of the container whose `ScrollHandle` is
  tracked. Reduce motion does not stop them (the user's own scroll moves them). A descending range
  (`scroll_value(&h, [300., 0.], ..)`) runs backwards.
- Not yet: rotate and skew keyframes (chain looks have none; GPUI's `.rotate(..)` animates by `transition`),
  background-colour keyframes (tint only),
  `repeatDelay`, `from: "random"`, multi-stop `scroll_value` (use `keyframes(..).sequence()?.evaluate(progress)`).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
