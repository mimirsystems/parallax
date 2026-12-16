# `Presence`: keeping a removed child

Part of [motion chains](motion-chains.md): how a child removed from the tree keeps painting while its exit chain runs.

```rust
Presence::new("toasts", div().flex().flex_col())
    .entering(FadeInRight.springify())
    .exiting(ZoomOut.duration(Duration::from_millis(250)))   // use parallax::motion::Preset::*
    .children(toasts.iter().map(|t| (ElementId::from(("toast", t.id)), builder(t))))
```

GPUI elements live one frame, so the host stores each child's builder (`Rc<dyn Fn(&mut Window, &mut App) ->
AnyElement>`) in its element state. Each frame [`merge`](../crates/motion/src/chain/presence.rs) lines the app's keys
up with the last frame's: a new key enters; a missing key keeps its last builder and plays `exiting` in its old place
(after the child it followed); when that chain completes its `Life` goes `Exiting` → `Exited` and one frame is
asked for, which drops it; a key that comes back enters again. Without `exiting` a child goes at once, also one caught mid-exit when the app drops its `exiting`. Like framer's
`AnimatePresence`; siblings jump when it goes (a layout transition smooths that).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
