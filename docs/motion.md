# parallax-motion

[`parallax-motion`](../crates/motion) is Parallax's motion library,
re-exported by the `parallax` facade. It is built on GPUI's own animation pieces, never beside them: GPUI's
`SpringConfig` is its only spring, patch 0012's Flutter simulations its friction and bounce, `App::reduce_motion` (set
from the OS by patches 0039–0043) its reduce-motion switch, and `Window::request_animation_frame` its frame clock, as
upstream's `AnimationElement` uses them.

| Module | What it is | Doc |
|---|---|---|
| [`curves`](../crates/motion/src/curves.rs) | Every Flutter curve, `Lerp` for GPUI's types, tweens | [motion-curves.md](motion-curves.md) |
| [`motion`](../crates/motion/src/motion.rs) | `Motion<T>` (retargetable, keeps velocity), drivers (timed, spring, decay, gesture, any simulation, the app's own), Flutter's `AnimationController`, ticking, reduce motion | [motion-values.md](motion-values.md) |
| [`implicit`](../crates/motion/src/implicit.rs) | Values that animate when their target changes (Flutter's implicit animations), layout transitions (Reanimated's presets), `animate_size` (Flutter's `AnimatedSize`) | [motion-implicit.md](motion-implicit.md), [motion-layout-transitions.md](motion-layout-transitions.md) |
| [`hero`](../crates/motion/src/hero.rs) | Shared-element transitions between a navigator's routes: Flutter's `Hero`, `HeroController`, Material's arc paths | [motion-hero.md](motion-hero.md) |
| [`navigator`](../crates/motion/src/navigator.rs) | The page stack: Flutter's `Navigator` core, routes on `AnimationController`, back keys and gestures | [motion-navigator.md](motion-navigator.md) |
| [`chain`](../crates/motion/src/chain.rs) | flutter_animate's chains as data (`.animate(id).fade_in().then().scale(..)`, `AnimateList`), Reanimated's entering and exiting presets, `Presence` (keeps a removed child while it exits) | [motion-chains.md](motion-chains.md) |
| [`transitions`](../crates/motion/src/transitions.rs) | Per-platform page transitions (Cupertino, Zoom, fade forwards and upwards, predictive back) from the behaviour table | [motion-page-transitions.md](motion-page-transitions.md) |
| [`arrive`](../crates/motion/src/arrive.rs) | Glass that materialises by its optics, not a fade: the owner's `arrive` and `settle` as pure functions of `k` | [motion-arrive.md](motion-arrive.md) |
| [`span`](../crates/motion/src/span.rs) | A span moving by its two edges: the edge leading the travel on one transition, the trailing one on another (`span::trailing`: 15% slower, a spring's bounce kept), the owner's sliding-pill rule; used by the tab bar's pill and parallax-style's layout morphs | [plugin-style-motion.md](plugin-style-motion.md) |

Rules every module keeps:

- **No idle frames.** Something animating asks for the next frame while it renders; once everything rests, the window
  gets no frames. [element.rs](../crates/motion/src/motion/element.rs)'s test checks it with GPUI's test platform.
- **Reduce motion is obeyed** through one table ([reduce.rs](../crates/motion/src/motion/reduce.rs)), default: follow
  the OS.
- **Ported, credited.** Sources: Flutter 3.50.1, React Native Reanimated 4.8.0, flutter_animate 4.5.2. Ledgers:
  [Flutter](../third_party/flutter/PORTED.md), [Reanimated](../third_party/reanimated/PORTED.md),
  [flutter_animate](../third_party/flutter_animate/PORTED.md).
- **One error enum**, `parallax::motion::Error`.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
