# Platform table

[`parallax-platform`](../crates/platform/src/lib.rs) picks the GPUI platform for the target an app is built for.
Rules it follows: [AGENTS.md](../AGENTS.md) (Caveman Code, errors).

## The table

`TABLE` in [lib.rs](../crates/platform/src/lib.rs) (crate-private since 0.4.0; apps see `Target`, `CURRENT_TARGET`
and `current_platform`) has one row per target: the crate that provides its backend and that backend's `Status`.

| Target | Backend crate (`backend` string in `TABLE`) | Status |
|---|---|---|
| macOS | `gpui_platform_macos` (`gpui_macos`) | `Upstream` |
| Windows | `gpui_platform_windows` (`gpui_windows`) | `Upstream` |
| Linux | `gpui_platform_linux` (`gpui_linux`) | `Upstream` |
| Web (wasm) | `gpui_platform_web` (`gpui_web`) | `UpstreamWithHost { host: "parallax-web" }` |
| iOS | `gpui_platform_ios` (`gpui_ios`) | `UpstreamWithHost { host: "parallax-ios" }` |
| Android | `parallax-android` | `Parallax` |

The short names are the backends' pre-0.7.1 crate names. The [workspace](../Cargo.toml) keeps them as dependency keys
for the fork crates Parallax uses directly (`gpui_web`, `gpui_ios`, `gpui_linux`, `gpui_windows`, `gpui_wgpu`), so
Parallax code writes `gpui_web::…` and `gpui_ios::…`.

`Upstream`: upstream `gpui_platform` builds it. `UpstreamWithHost`: upstream's backend, built here with the
arguments `gpui_platform::current_platform` gives it, plus a Parallax crate as its accessibility host. `Parallax`: a
Parallax crate builds it. `CURRENT_TARGET` is the only place that reads `cfg` to pick a target. `lookup(target)` is
pure: it returns the row, or a typed `Error`, so the table is tested on any host.

## How an app gets its platform

```rust
parallax::run(|cx| { /* open windows */ })?; // the platform plus its behaviour row (behaviour.md)
```

`parallax::run` is `current_platform(false)` and `gpui::Application::with_platform(platform).run(..)`, with the
[behaviour table](behaviour.md)'s row applied before the closure.

On the web, call `parallax::platform::web_init()` first (upstream's panic hook and console logger, re-exported on
wasm only), as upstream's web examples do; [hello](../examples/hello/src/lib.rs) shows it. The web row's platform is
built here rather than by `gpui_platform` (`web_platform`, hidden: the facade's): the same `WebPlatform`, with parallax-web's semantics
tree as its accessibility host; `parallax::run` makes it with the app's switch ([web-a11y.md](web-a11y.md)). The
iOS row's platform is built here too (both are `UpstreamWithHost` rows): `gpui_ios::IosPlatform::new()` with parallax-ios as its accessibility host, so
VoiceOver reads GPUI's tree ([ios-a11y-wiring.md](ios-a11y-wiring.md)); `gpui_platform` is not a dependency on iOS.

`current_platform(headless)` looks up the current row. For `Upstream` rows it calls upstream
[`gpui_platform::current_platform`](../upstream/gpui_platform/src/gpui_platform.rs), which builds the backend
itself. Parallax does not build upstream backends a second way. For the `Parallax` row (Android) it calls
[`parallax_android::current_platform`](../crates/android/src/lib.rs) (`headless` is ignored: the Activity owns the
window). On Android an app does not call it directly: `android_main!` starts GPUI ([android-entry-point.md](android-entry-point.md)).

## Unsupported and unbuilt targets

`current_platform` never panics. It returns:

- `Error::NotYet { target, backend }` for a row whose backend is not built for this target (an `Upstream` row on
  Android or iOS).
- `Error::Android(..)` on Android when the backend cannot start (e.g. called before `JNI_OnLoad` or off the main thread).
- `Error::UnsupportedTarget` when the target has no row (`CURRENT_TARGET` is `None`, e.g. FreeBSD, which upstream
  supports but Parallax does not list).

The crate compiles on every target in the table. Upstream `gpui_platform` has no Android arm and fails to compile
there, so [Cargo.toml](../crates/platform/Cargo.toml) depends on it only off Android, and on `parallax-android` only on
Android. On wasm it runs
single-threaded on stable Rust: the [workspace](../Cargo.toml) turns off `gpui_platform`'s default `multithreaded`
feature, which needs nightly (AGENTS.md "Web threading"). It turns on `wayland` and `x11`, which upstream leaves
off: without them Linux finds no display server, starts headless and draws nothing, with no error. It turns on
`font-kit` for the same reason: without it `gpui_platform_macos` uses GPUI's `NoopTextSystem` and macOS draws no text, only a
`log::warn!` (iOS and Linux turn it on themselves).

Per-target behaviour (slops, scroll physics, haptics) is a second table in the same crate: [behaviour.md](behaviour.md).

## Adding a target or backend

1. Add a `Target` variant, a row in `TABLE`, and its arm in `CURRENT_TARGET`.
2. Add a named row to the `lookup_table` test.
3. Update the table above, and add the target's row to the [behaviour table](behaviour.md).

A new Parallax backend: make its crate a target-only dependency, set its row to `Status::Parallax`, and add its
`cfg_select!` arm to `current_platform`'s `Status::Parallax` branch.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
