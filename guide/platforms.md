# Platforms

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** one app, one folder, one command per place it runs. You don't open Xcode or Android Studio to get
started, and each platform still feels like itself under a finger.

## The story

"Write once, run anywhere" has a bad name, and it earned it. The app ran anywhere and felt at home nowhere: lists that
stop dead on an iPhone, a back gesture that does nothing on Android.

The feel is in details nobody can name. How far a finger may wander before a tap becomes a scroll. Whether a list
bounces at its end or stretches. Flutter's team has spent years getting those right for each system, so Parallax took their
numbers, put them in one table, and looks up the right row before your first line of code runs. You write one list. On
an iPhone it bounces, on Android it stretches.

The same goes for the boring part. Each system wants its own project, icons, permissions and signing. You describe the
app once in `parallax.toml` and the tool writes those projects for you.

## Run it

`cargo parallax <verb> <target>` builds the app crate in the current directory.

| Target | Run | Build | Needs | Minimum |
|---|---|---|---|---|
| This desktop | `cargo parallax run` | `cargo parallax build` | Rust | |
| Android | `cargo parallax run android` | `cargo parallax build android [--apk\|--aab]` | NDK, Android SDK, `adb` | API 28 (Android 9) |
| iOS | `cargo parallax run ios` | `cargo parallax build ios` | macOS with Xcode | iOS 17 |
| Web | `cargo parallax run web --open` | `cargo parallax build web` | wasm32 target | WebGPU or WebGL2 browser |
| macOS | `cargo parallax run macos` | `cargo parallax build macos` | macOS | macOS 12 |
| Windows | `cargo parallax run windows` | `cargo parallax build windows` | Windows | Windows 10 |
| Linux | `cargo parallax run linux` | `cargo parallax build linux` | Linux | Wayland or X11 |

Add `--release` to any of them. App arguments go after `--`.

| Command | Does |
|---|---|
| `cargo parallax new --plugin <name>` | a plugin crate with Java, Swift, an example app and CI |
| `cargo parallax build ios --native-islands-package`, the same for `android` | your views as a library for a Swift or Kotlin app ([native islands](native-islands.md)) |
| `cargo parallax inlays` | the Rust, Swift and Kotlin ends of [your own inlays](make-an-inlay.md) |
| `cargo parallax run ios --simulator <name>` | a simulator; `--device` runs on a phone |
| `cargo parallax build macos --notarize <profile>` | notarize and staple a Developer ID app |

## Same app, platform feel

Every entry point applies the platform's touch and scroll feel (Flutter's per-platform values) before your code.
`parallax::platform::behaviour::current_behaviour()` is this target's row. Override gesture values with
`parallax::set_gesture_tuning(cx, …)`. Touch acts as a mouse by default; `.on_touch` on an element opts out.

## The web needs fonts

A browser gives GPUI no system fonts: embed every font you draw with and add it with `cx.text_system().add_fonts`.

Setup per target: [Android](../docs/getting-started-android.md), [iOS](../docs/getting-started-ios.md),
[Web](../docs/getting-started-web.md), [macOS](../docs/getting-started-macos.md),
[Windows](../docs/getting-started-windows.md), [Linux](../docs/getting-started-linux.md).
Tool: [docs.rs/cargo-parallax](https://docs.rs/cargo-parallax). Platform tables: [docs.rs/parallax-platform](https://docs.rs/parallax-platform). All flags: [docs/cli.md](../docs/cli.md). Lines and OS floors: [docs/compatibility.md](../docs/compatibility.md).

Next: [Accessibility](accessibility.md). Up: [Install](install.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
