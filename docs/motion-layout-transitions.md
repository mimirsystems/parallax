# Motion: layout transitions and animated size

Part of `parallax::motion::implicit` ([motion-implicit.md](motion-implicit.md)). Two elements, both from
[`LayoutExt`](../crates/motion/src/implicit/layout.rs), implemented on every `IntoElement`:

## `.layout(id, transition)`: Reanimated's layout transitions

```rust
div().id(("row", key)).child(..).layout(("row", key), LinearTransition::default().springify())
```

When the element is laid out somewhere new (a row inserted above it, a reorder, a sibling resizing), it is painted at
a rect that travels from where it was painted to the new layout. The wrapper pattern of
[motion-layout-hooks.md](motion-layout-hooks.md): layout-transparent (the child's own layout id), prepaint records
the window bounds under `id` (patch 0096) and prepaints the child under `with_element_offset`, so hitboxes move with
it; fading presets fade through `with_element_opacity` (patch 0097). Positions are compared in layout space (bounds
less the element offset), so scrolling is not a move. `id` is window-wide: an element that moves to another parent
starts from where its id was last frame. The first frame an id appears it rests (entering is not a layout change).

Size: the child keeps its new size; a size change is not interpolated. Why: GPUI lays an element out once a frame,
so painting it at a lerped size needs a second instance laid out as a root (what the hero flight does with a shuttle
it builds) or a non-uniform scale (patch 0098 scales uniformly only). Animate sizes with `animate_size` or an
implicit value instead.

| Preset (Reanimated 4.8.0) | Moves | Default |
|---|---|---|
| `LinearTransition` (`Layout`) | straight there; `.springify()` / `.spring(s)` keep the velocity of the move it interrupts; `.easing(c)` | 300 ms, `Easing.inOut(Easing.quad)` |
| `SequencedTransition` | x and width, then y and height (`.reverse()`: y first) | 500 ms, two halves |
| `FadingTransition` | fades out, jumps, fades in | 500 ms, two halves |
| `JumpingTransition` | up by the larger distance, then bounces down; x straight | 300 ms |
| `CurvedTransition` | per component easing (`easing_x`, `easing_y`, …) | 300 ms, in(ease), out(ease), in(exp), out(exp) |
| `EntryExitTransition` | `FadeOut` while moving, then `FadeIn` | 300 + 300 ms |

All take `.duration(d)` and `.delay(d)` (`BaseAnimationBuilder`, shared with the entering and exiting presets of
[motion-chains.md](motion-chains.md); `TIMING_DURATION` is the one 300 ms default). Each preset is a pure plan (`LayoutTransition::plan(current, target)`: one
sequence of `Step`s per x, y, width, height and opacity) run by the `Steps` driver
([steps.rs](../crates/motion/src/implicit/steps.rs), Reanimated's `withSequence` / `withDelay`) on a
`Motion<Bounds<Pixels>>`. To add a preset: a struct with a `base: Base` field and its `plan`, a variant and its arm
in `LayoutTransition::plan`, a row in `base_builder!`.

## `.animate_size(id, transition)`: Flutter's `AnimatedSize`

A box that animates to its child's size and clips the child while smaller; the child is centred. The child is
measured as a root at its max-content size (as `uniform_list` measures an item) in request layout, and the box's own
layout node takes the animated size, so siblings follow it smoothly. `RenderAnimatedSize`'s states (`Stable`,
`Changed`, `Unstable`: a child that changes size every frame is tracked, not chased) are one `state × changed → action,
next` table in [size.rs](../crates/motion/src/implicit/size.rs).

Every child of a parent at once: `.animated_layout(scope, transition)`
([motion-layout-siblings.md](motion-layout-siblings.md)).

## Frames, reduce motion, tests

Both ask for frames only while moving; reduced motion jumps to the new layout or size (the `LayoutTransition` and
`AnimatedSize` rows of [the reduce-motion table](motion-reduce.md)). Tests in
[tests.rs](../crates/motion/src/implicit/tests.rs): each preset as bounds in, painted rect and opacity out per frame
(Reanimated has no preset tests to port); a retargeted spring keeps its velocity; `animated_size_test.dart`'s rows
(forwards then backwards, does not run unnecessarily, tracks an unstable child, zero size) and its state table; a
window test that swaps two rows and checks the painted rect passes between them, then that no frame is asked for.

The hero's rect maths: `Lerp for Bounds<Pixels>` ([lerp.rs](../crates/motion/src/curves/lerp.rs)) and
`Motion<Bounds<Pixels>>`; `LayoutTransition::plan` + `Steps` if a flight wants a Reanimated preset.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
