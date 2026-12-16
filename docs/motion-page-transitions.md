# Page transitions

`parallax::motion::transitions` ports Flutter 3.50.1's route transitions; a [navigator](motion-navigator.md) route
draws one from its `RouteContext`. Code: [transitions.rs](../crates/motion/src/transitions.rs) and
[transitions/](../crates/motion/src/transitions/). Ledger rows: [PORTED.md](../third_party/flutter/PORTED.md).

## Per platform

Each row of the [behaviour table](behaviour.md) has `page_transitions` (Flutter's `PageTransitionsTheme`
defaults). `parallax::run` and `android_main!` set it as the `PageTransitions` global before app code, and bind the
navigator's back keys (the platform's Back key, not Escape). Every navigator created afterwards starts with it.
`PageTransitions::with_transition(transition, platform_swipes_back)` is the one rule for a transition's edge drag:
Cupertino's brings it unless the platform swipes back itself (iOS, Android); the web's rows and the demo's picker use it.

| Target | `PageTransition` | Back gesture | Edge drag |
|---|---|---|---|
| Android | `PredictiveBack` (fade forwards; a system back gesture shrinks the page) | `Predictive` | off |
| iOS | `Cupertino` | `Follow` | off (UIKit's edge swipe drives it) |
| macOS | `Cupertino` (Flutter's choice, kept) | `Follow` | `Cupertino` (touch) |
| Windows, Linux | `Zoom` | `Follow` | off |
| Web | the host's row; Cupertino brings its edge drag (a browser has no UIKit swipe) | host's | host's / `Cupertino` |

When nothing sets the global (GPUI without the facade, tests), navigators use `PageTransitions::FALLBACK`: Zoom,
Flutter's fallback builder. Overrides: `Navigator::set_page_transitions` (later pushes), `Route::page_transition`,
`Route::back_gesture`, `Route::transition_duration`, or the app's own `Route::transitions`.

## The transitions

| `PageTransition` | Flutter source | Push / pop | Own page | Page below |
|---|---|---|---|---|
| `Cupertino` | `CupertinoPageTransition` | 500 ms | slides in from the end edge (`fastEaseInToSlowEaseOut`, flipped on pop), start-edge shadow | slides a third out (`linearToEaseOut` / `easeInToLinear`); barrier `0x18000000` |
| `Zoom` | `ZoomPageTransitionsBuilder` | 300 ms | zooms 0.85 → 1 and fades in over a surface scrim; pops to 0.9, fading | zooms to 1.05; back from 1.1 |
| `FadeForwards` | `FadeForwardsPageTransitionsBuilder` | 450 ms | slides a quarter in and fades | slides a quarter out and fades, surface behind |
| `FadeUpwards` | `FadeUpwardsPageTransitionsBuilder` | 300 ms | slides up a quarter, fades in | stays |
| `PredictiveBack` | `PredictiveBackPageTransitionsBuilder` | 450 ms | fade forwards; during a system gesture shrinks to 90% and shifts `width / 20 - 8` toward the swipe's edge, then slides off and fades on commit | stays during a gesture |

A back gesture (`user_gesture_in_progress`) makes Cupertino linear, so the page follows the finger. The route below
moves by the transition of the route above (Flutter's `delegatedTransition`), so mixed transitions stay in step.

## How it works

- Each transition is a row of `SPECS` (durations, barrier, a `primary` and a `secondary` function): pure functions
  from the `RouteContext` and the page size to a `PageFrame` (translation, scale about the centre, opacity, backdrop,
  edge shadow). `RouteAnimation` carries value, status and the latched direction, which picks Flutter's
  `CurvedAnimation` reverse curves and `DualTransitionBuilder` halves (`curve_value`, `latch_direction` in
  [curved.rs](../crates/motion/src/motion/curved.rs), the one copy).
- `PageTransitionElement` paints the page through the frame with patches 0097 (opacity) and 0098 (paint transform):
  layout-transparent, hitboxes unmoved.
- Input ([element.rs](../crates/motion/src/navigator/element.rs), `page_input`): a route's modal barrier blocks
  routes below while it heads forward or rests (`occlude`); a popping route, or any while a back gesture runs, gets
  an occluding layer on top (Flutter's `IgnorePointer`; GPUI cannot pass input through a subtree, so routes below
  are blocked too). Back buttons and gestures use the navigator's own hitbox above the pages.
- Reduce motion: routes run at 5% of the duration (Flutter's `AnimationBehavior.normal`, "most animations to a
  single frame"), so a push or pop ends within two 60 Hz frames.

## Not ported

Snapshotting, theme colours (`SURFACE` is Material 3's baseline surface), predictive back's vertical shift (GPUI's
`BackGestureEvent` has no current finger position) and rounded clip, fullscreen dialogs, `OpenUpwards`,
`PredictiveBackFullscreen`. GPUI has no layout direction: a navigator follows `TextDirection::global` (parallax-widgets sets it from the language, docs/i18n.md), or an app calls `Navigator::set_text_direction(Rtl)` for one navigator.

## Tests

[transitions/tests.rs](../crates/motion/src/transitions/tests.rs) (page_transitions_theme_test.dart,
predictive_back_page_transitions_builder_test.dart rows), [tests/transition_rows.rs](../crates/motion/src/navigator/tests/transition_rows.rs)
(cupertino/route_test.dart geometry at given times, durations, which back starts are claimed) and
[tests/transition_shell.rs](../crates/motion/src/navigator/tests/transition_shell.rs) (GPUI test platform: input
blocking, no frames after each transition, reduce motion, right-to-left edge drag). The demo:
[examples-motion.md](examples-motion.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
