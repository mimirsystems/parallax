# Android app entry point

How an app starts on [the Android backend](android.md), and how to run it on the emulator.

## The entry point

An app is a `cdylib` crate depending on `parallax`. It writes two functions and one macro line:

```rust
fn launch(cx: &mut parallax::gpui::App) { /* bind keys, set globals */ }
fn open_window(cx: &mut parallax::gpui::App) { /* cx.open_window(...) */ }
parallax::android_main!(launch, open_window);
```

`android_main!` defines `JNI_OnLoad` on Android (logging to logcat, tag `parallax`; panics logged there too) and
nothing elsewhere. Both functions are required, so no Activity is left without a window by default. `launch` runs
once per process, when the first Activity's first surface exists (GPUI needs one to open a window); `open_window`
runs on every Activity's first surface, the first one's right after `launch`
([android-multi-window.md](android-multi-window.md)).
Apps that pick a platform themselves call `parallax_platform::current_platform`, which routes Android to
`parallax_android::current_platform` (hidden, [platform.md](platform.md)).

This crate's own `android_main!`, `on_load` and `Hooks` (slop, layout direction, links, locales) are `#[doc(hidden)]`: apps write the facade's
macro. `Error` is `#[non_exhaustive]` since 0.4.0 (the deprecated `OneWindow` and `AddFonts` are gone), so new
variants are not breaking changes ([api-surface-core.md](api-surface-core.md)).

What GPUI asks of a platform that Android does not do yet: [android-stubs.md](android-stubs.md).

## Run it on the emulator

`cargo parallax run android --device <serial>` ([cli-android.md](cli-android.md)) on an emulator started with `-gpu host`; then `adb logcat -s parallax` shows the font and renderer load times, the renderer backend, surface events, insets and `parallax: first frame drawn on a WxH portrait|landscape surface` (once per surface, when its first scene reaches the screen).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
