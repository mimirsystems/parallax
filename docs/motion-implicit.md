# Motion: implicit animations

`parallax::motion::implicit` ([implicit.rs](../crates/motion/src/implicit.rs)); overview in [motion.md](motion.md),
layout transitions and `animate_size` in [motion-layout-transitions.md](motion-layout-transitions.md).

Flutter's implicit widgets (`ImplicitlyAnimatedWidget`, `implicit_animations.dart`) share one rule: when the target
changes, animate from the current value to the new one; report the end once (`onEnd`). Here that rule is a value,
[`Implicit<T>`](../crates/motion/src/implicit.rs), on a [`Motion<T>`](motion-values.md): no second animation system,
and a spring keeps its velocity when the target changes mid-flight (Flutter's controller restarts from rest).

## Using it

In render, with the window keeping the value (GPUI's `use_keyed_state`, so it lives while the key is rendered):

```rust
let width = window.animated("width", px(if wide { 300. } else { 80. }), Spring::GENTLE, cx);
let colour = window.animated("colour", Hsla::from(rgb(c)), Timing::new(Duration::from_millis(400), Curves::EASE_IN_OUT), cx);
div().w(width).bg(colour)
```

Or hold an `Implicit<T>` in the view and call `implicit.animate(target, transition, window, cx)` while rendering;
`implicit.phase()` is `Resting`, `Animating`, or `Ended` on the frame the animation completed (Flutter's `onEnd`).
`update(target, transition, now, os_reduce_motion)` is the pure form tests drive. The first frame rests at the target;
a transition applies from the next change on. `T` is any `MotionValue` (`f32`, `Pixels`, `Point`, `Size`, `Bounds`,
`Edges`, `Corners`, `Hsla`, `Rgba`). A target with a NaN or infinite component is ignored (the value keeps going to
the last finite one).

## Flutter's widgets as fields

| Flutter | Here |
|---|---|
| `AnimatedOpacity`, `SliverAnimatedOpacity` | `.opacity(window.animated(k, o, t, cx))` |
| `AnimatedContainer` (width, height, colour, padding, radius) | one `animated` per field: `Pixels`, `Hsla`, `Edges<Pixels>`, `Pixels` or `Corners<Pixels>` |
| `AnimatedPadding` | an `Edges<Pixels>` |
| `AnimatedAlign`, `AnimatedSlide` | a `Point` read into the offset you lay out with |
| `AnimatedPositioned(Directional)`, `AnimatedFractionallySizedBox` | `Bounds`, `Pixels` or `f32` fields of an absolute element |
| `AnimatedScale` | an `f32` into `window.with_paint_transform` ([patch 0098](motion-layout-hooks.md)) |
| `AnimatedSize` | `.animate_size(id, transition)` ([motion-layout-transitions.md](motion-layout-transitions.md)) |
| `TweenAnimationBuilder` | `animated` itself |

`AnimatedRotation`, `AnimatedPhysicalModel`, `AnimatedDefaultTextStyle`: GPUI has no rotation, elevation or animated
text styles; an `f32` drives whatever the app maps them to.

## Frames and reduce motion

`animate` asks for the next frame only while the value moves, so a rested screen draws nothing; reduced
motion (`ReduceMotion`, default: the OS setting; the `Implicit` row of
[the reduce-motion table](motion-reduce.md)) jumps to each new target and still reports `Ended`. Test:
`every_change_animates_then_the_window_idles` in [tests.rs](../crates/motion/src/implicit/tests.rs).

## Tests

[tests.rs](../crates/motion/src/implicit/tests.rs) ports `implicit_animations_test.dart`'s rows that apply: every
"… transition test" (values at 0, 500, 750, 1000 ms) and every "… onEnd callback test" (fires once per completed
animation, never before, `tapTest2and3` included), one row per widget's toggled field. Not ported: the tween
control tests (no `BoxConstraints`, `Decoration`, `Matrix4` types), dispose checks (Rust ownership), default-argument
checks, the zero-area checks (except `AnimatedSize`'s). Ledger: [Flutter PORTED.md](../third_party/flutter/PORTED.md).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
