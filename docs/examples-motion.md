# Examples: motion

Part of [examples.md](examples.md). [examples/motion](../examples/motion/) is the motion library's demo
([motion.md](motion.md)) and the app of the "no frames while idle" check
([motion-idle-check.md](motion-idle-check.md)). One crate, every target, entry points as hello's
([examples.md](examples.md#hello)): `main.rs` on desktop and iOS, `android_main!` on Android, `start` on the web
(hello's Noto Sans, since a browser gives GPUI no fonts).

## Screens

A tab per row of `SCREENS` in [screens.rs](../examples/motion/src/screens.rs); a screen is one function that draws
from the demo's state, on parallax-motion ([motion.md](motion.md)) and GPUI's animation element.

| Screen | What it shows |
|---|---|
| Curves | a dot per row of `CURVES` (every Flutter `Curves` constant) crossing its track in 4 s; "Play" replays |
| Springs | a ball (`Motion<Pixels>`) dragged along a track; let go and the drag's velocity (`track` / `release`) goes to `SPRING` (`Spring::WIGGLY`) back to the middle or, toggled, a rubber-banded decay ("fling") |
| Chains | a chain as data (fade in, then slide, then grow; "Play" replays it), a list staggering in 80 ms apart, and "Add" / "Remove" items entering with `FadeInRight.springify()` and leaving with `ZoomOut` through a `Presence` ([motion-chains.md](motion-chains.md)) |
| Implicit | "Toggle": implicit width (spring), colour and corner radius (timed), a label in `animate_size`; a list whose rows move with a layout transition on "Insert", "Rotate" or a tap (removes it); "Moves:" cycles Reanimated's presets (`LAYOUTS`) ([motion-implicit.md](motion-implicit.md)) |
| Hero | its own `Navigator`: tap a tile and a detail page is pushed while the tile flies there (a `Hero`, Material's arc path); tap it, Escape (the demo binds it) or the mouse back button, and it flies back; it too reaches the window's sides, so the platform's back reaches it ([motion-hero.md](motion-hero.md)) |
| Pages | the `Navigator`, out to the window's sides, with the platform's page transition or one picked from `TRANSITIONS` (any target): "Push" pushes a page, "Back" / Escape (bound by the demo) / the mouse back button / the platform's back gesture (Android's back and predictive back, iOS's swipe) / the browser's back button / a start-edge touch swipe (Cupertino) pops it; navigator events go to the log (`motion: navigator …`) ([motion-page-transitions.md](motion-page-transitions.md), [android-predictive-back.md](android-predictive-back.md), [web-history.md](web-history.md)) |

| Glass | backdrop materials over stripes: glass, clear, frost and a lens ([glass.rs](../examples/motion/src/glass.rs)'s `PANES`), and a glass pill that slides while "Move" is on, so every frame captures again; meanwhile it logs `motion: glass N panes moving, X ms per frame` every 240 frames ([material-wgpu.md](material-wgpu.md)) |

To add a screen: a row in `SCREENS`, its function, and its state in `Screens`.

## The idle meter

[lib.rs](../examples/motion/src/lib.rs) counts the frames GPUI paints with a zero-size canvas in the root (it paints
whenever the window draws, as [native-view's counter](examples-native-view.md#the-shared-side) does). The window
opens on Curves, so its first frames are an animation. Every pointer press or release restarts the meter: it waits
`SETTLE` (6 s, longer than any animation here runs), logs `motion: idle window starts, F frames so far`, counts over
`IDLE` (2 s) and logs `motion: idle frames N over 2000 ms`. Logging and reading the counter never notify, so the meter
itself draws nothing.

Why not an upstream counter: GPUI's own frame statistics (`Window::frame_duration_snapshot`, the debug frame
overlay's frame count) exist only with gpui's `profiler` feature, which would turn on for the whole workspace build.
The canvas counts draws; a frame presented without a draw (`needs_present`: scene animations, high-rate input) is
not counted, so the Wayland and web checks also count frames outside the app ([motion-idle-check.md](motion-idle-check.md)).

## Running it

As hello ([examples-run.md](examples-run.md)), from `examples/motion`: `cargo run -p motion` or `cargo parallax run
[linux|macos|windows|web|android|ios]`. Logs: stderr on desktop and iOS (`info` from motion), logcat tag `parallax`
on Android, the console on the web.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
