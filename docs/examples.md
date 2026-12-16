# Examples

[`examples/`](../examples/) holds one app built for every target ([AGENTS.md](../AGENTS.md), Repo layout). Each
example is a workspace member, so [CI](ci.md) checks it on all six targets.

## hello

[examples/hello](../examples/hello/): one window with three text fields (prose, an email field with an autofill
hint, and a secure password field drawn in the clear), a line in several scripts (`SCRIPTS`: Latin, CJK, Arabic, emoji) and a box. Each click or tap moves the box to
the next colour of `COLOURS` in [lib.rs](../examples/hello/src/lib.rs), and the log line says whether the click came
from a mouse, a tap or a key; a tap outside a field blurs it. A two-finger or trackpad pinch resizes the box within
`ZOOM` and its label shows the zoom and the pinch's rotation; `hello: pinch end: …` logs each end
([pinch.md](pinch.md)). Hovering or long-pressing the box shows its colour as a tooltip; the long press plays the
platform's long-press haptic ([haptics.md](haptics.md)) with no app code. It was the app of the 0.1.1 skeleton: it opens, draws and reacts to a tap on desktop, web and Android. A dim line under the
box or grid (`Shown::guide`, in `GUIDE_TEXT`, a colour no check looks for) and one on the trace pad say what to try.

Two Android checks ride along: 直骨 in `SCRIPTS` change glyph form with the app's language
([android-fonts.md](android-fonts.md#locale-changes)), and "Show emoji" swaps the box for 100 distinct emoji
(`EMOJI_GRID`) and logs `hello: emoji grid: frame …`, the cost of drawing them ([android-emoji.md](android-emoji.md#cost)).
The grid scrolls in a box shorter than its rows, so a swipe past an edge shows the platform's overscroll (stretch on
Android, bounce on iOS and macOS: [overscroll.md](overscroll.md)); tapping a row logs `hello: emoji row N tapped`,
and a swipe, sideways too, never does ([touch-drag.md](touch-drag.md)). Ctrl-W closes the window 3 s later (Android
finishes its Activity: [android-multi-window-check.md](android-multi-window-check.md)). "Record touches" swaps the window for a trace pad
that logs every touch in the trace format ([traces.md](traces.md)). `hello: lifecycle …` logs each app lifecycle
phase and `hello: keyboard inset …` each change of the keyboard's inset ([web-lifecycle.md](web-lifecycle.md)).
`hello: text field selection: base..extent` logs each selection change of a field, offsets only
([text-selection-tests.md](text-selection-tests.md#live-checks)).
"Accessibility", last on the main screen, opens a screen with one of each control a screen reader reads, every node
with a stable id, and the tables every adapter checks against ([examples-a11y.md](examples-a11y.md)).

The fields are parallax-widgets' [`TextField`](../crates/widgets/src/text_field.rs) ([widgets-text-field.md](widgets-text-field.md)), each
with its name as id, label and placeholder; `watch_field` logs their selections and submits (also for
examples/native-view). On Android the field drives the IME ([android-text-input.md](android-text-input.md)); on
the web its caret moves the IME mirror ([web-text-input.md](web-text-input.md)). The password field draws masked.

What it shows: one shared `launch(cx)` (setup, once per process) and `open_window(cx)` (one window), and a thin entry
point per target, all through the `parallax` facade.

| Target | Entry point | How it starts |
|---|---|---|
| Desktop | [main.rs](../examples/hello/src/main.rs) | `parallax::run`, then `launch` and `open_window`: the platform ([platform.md](platform.md)) with its behaviour row ([behaviour.md](behaviour.md)) |
| Android | `parallax::android_main!(launch, open_window)` in lib.rs: `open_window` per Activity | `ParallaxActivity` loads the `cdylib` ([android-entry-point.md](android-entry-point.md)) |
| Web | `start` (`#[wasm_bindgen(start)]`) in lib.rs: `parallax::run` | `cargo parallax run web`: cargo-parallax's [host page](../crates/cli/templates/web/index.html) imports the wasm-bindgen module; `app.icon` (the brand icon in [assets/brand/](../assets/brand/)) is its favicon ([cli-web.md](cli-web.md)) |
| iOS | [main.rs](../examples/hello/src/main.rs), the desktop one: `parallax::run` on UIKit | `cargo parallax run ios`: the bin inside a generated Xcode project's `Runner.app`, launched by `simctl` or `devicectl` ([cli-ios.md](cli-ios.md)) |

How to build and run it on each target: [examples-run.md](examples-run.md).

## Widgets

[examples/widgets](../examples/widgets/): a screen per widget group of parallax-widgets and a light/dark theme
switch, the app of the per-widget checks ([examples-widgets.md](examples-widgets.md)).

## Native views

The `native-view` example shows an OS-native view through GPUI's hole, one crate for every target:
[examples-native-view.md](examples-native-view.md).

## Motion

The `motion` example is the motion library's demo and the no-idle-frames check's app:
[examples-motion.md](examples-motion.md).

## Inlay wheel

[examples/inlay-wheel](../examples/inlay-wheel/): an app with an inlay of its own, the OS's wheel picker, from the spec
to the SwiftUI, Kotlin and fallback. The guide walks through it: [make-an-inlay.md](../guide/make-an-inlay.md).

## Islands

The `island` example is a Parallax app shown inside a SwiftUI and a Compose app:
[native-islands.md](native-islands.md#example).

## Demo

[examples/demo](../examples/demo/), Paraphrase: a fake X-style social app that uses nearly every Parallax feature in
one product-like app ([examples-demo.md](examples-demo.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
