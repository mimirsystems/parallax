# Motion chains, entering and exiting

`parallax::motion::chain` ([chain.rs](../crates/motion/src/chain.rs)); overview in [motion.md](motion.md). Ports
flutter_animate v4.5.2 ([ledger](../third_party/flutter_animate/PORTED.md)) and Reanimated 4.8.0's layout presets
([ledger](../third_party/reanimated/PORTED.md)).

## Chains as data

```rust
div().animate(("card", played))          // AnimateExt; a new id replays the chain
    .fade_in().duration(Duration::from_millis(300))   // one row; `.delay/.early/.duration/.curve` edit the last row
    .then().move_x(px(0.), px(160.)).curve(Curves::EASE_IN_OUT)
    .then().scale(1., 1.6)
    .on_complete(|controller, _, _| { controller.reverse(None).ok(); })
```

- **Rows.** `Effects` is a `Vec<EffectRow>` (kind, delay, duration, curve). `resolve` is `Animate.addEffect`'s rule: a
  row without a delay, duration or curve takes the previous row's (first: 0, 300 ms, linear); `then()` makes the
  previous row's end plus its own delay the baseline; `.early(d)` is a negative delay. `Effects` is reusable data:
  `.add_effects(chain)` on any `Animate`, `AnimateList` or `Effects` (the `Chain` trait).
- **Effects** (flutter_animate defaults): `fade`/`fade_in`/`fade_out`, `slide`/`slide_x`/`slide_y` (fractions of
  the size), `move_`/`move_x`/`move_y` (pixels), `scale` (uniform: flutter_animate's `scaleXY`), `tint`/`untint`,
  `shake`/`shake_x`/`shake_y`, `custom(begin, end, |child, value, window| …)`, `effect()` (timing only). Your own:
  `impl Effect` with a `look` (opacity, translate, slide, scale, tint) or a whole `build`; add it with `add_effect`.
- **Drawing.** Each effect wraps the child in one layout-transparent `Layer`: opacity is patch 0097's subtree
  opacity, moves are the element offset (hit tests follow, as Flutter's `transformHitTests: true`), scale is patch
  0098's paint transform about the centre (hit tests stay on the layout box), tint a quad over the box. Effects nest
  in row order, so a later scale also scales an earlier move, as in Flutter; tints nest innermost
  (`wrapping_order`), so the quad moves, shakes and scales with the element.
- **Controls** (`Controlled`): `on_play`, `on_complete` (both get the `AnimationController`, window and app),
  `auto_play`, `animate_delay` (Flutter's `Animate.delay`: a timer, no frames while waiting), `value`,
  `reduce_motion`; how it plays is one `Play`: `Once`, `repeat(reverse)` or `target(t)` (animate to a position
  whenever it changes), the last call wins.
- **Lists.** `AnimateList::new(id, children)` or `children.animate_list(id, interval)`: the same chain on every
  child, child `i` starting `interval * i` later; use it as `div().children(list)`.

## Entering and exiting presets

`use parallax::motion::Preset::*;` then `FadeIn.duration(d).delay(d2).springify()` (`std::time::Duration`s). A `Preset` is one row of
data: its tracks (opacity, x, y, scale), where each starts, the keyframes it passes; `Effects::from(preset)` turns it
into chain rows (`Chain::add_effects` and `Presence` take it directly). Modifiers: `duration` and `delay`
(`BaseAnimationBuilder`, `Duration`s, default `TIMING_DURATION` 300 ms; the layout transitions share it, see
[motion-layout-transitions.md](motion-layout-transitions.md)), and (`AnimationBuilder`) `easing` (default in-out
quad), `springify` (a spring curve sampled once, lasting until the spring rests; `stiffness`, `damping`,
`damping_ratio`, `mass`, `overshoot_clamping`, `energy_threshold`; `springify().duration(d)` is the duration form),
`with_initial_values(Values { opacity, translate_x, … })`.
Presets: `Fade{In,Out}{,Right,Left,Up,Down}`, `Slide{In,Out}{Right,Left,Up,Down}`, `Zoom{In,Out}{,Left,Right,Up,Down}`,
`Bounce{In,Out}{,Down,Up,Left,Right}`. Bounce's keyframes nest as flutter_animate effects (a later scale multiplies
by its ratio, a later move adds its difference), so the composite passes Reanimated's 1.2, 0.9, 1.1, 1. Positions
are offsets from the layout place, a window size for `Slide*`. Not ported (rotation, skew, one-axis scale): see the
ledger.

## `Presence`: keeping a removed child

Moved to [motion-presence.md](motion-presence.md).

## Frames and reduce motion

A chain is one parallax-motion `AnimationController` over the chain's length, in the element's state (no second
ticker): it asks for frames only while it runs, so once every chain ends the window gets none (tested on GPUI's test
platform, and the demo's idle check). Reduce motion is the controller's `Chain` (or `Presence`) row of
[the reduce-motion table](motion-reduce.md): on its first frame a run jumps to where it heads (`target`,
the end, a repeat's upper end) and `on_complete` fires, as Reanimated does.

## Tests

[chain/tests.rs](../crates/motion/src/chain/tests.rs): flutter_animate's tests as rows named after them, the preset
rows (keyframes at their times), the presence `Life` tables, and test-platform runs (custom effect, `Animate.delay`, reduce
motion, `AnimateList` stagger, `Presence` exit). Run: `cargo test -p parallax-motion chain`.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
