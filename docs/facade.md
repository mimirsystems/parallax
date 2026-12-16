# The facade: `parallax`

Apps and plugins depend on **one crate, `parallax`** ([crates/parallax](../crates/parallax/src/lib.rs)), and never
name `parallax-gpui*` or a crate behind the facade. One `parallax` version pins a tested set: the GPUI fork, widgets,
motion, the platform tables and the backends. Why, and what stays stable within a line:
[api-stability.md](api-stability.md).

```toml
[dependencies]
parallax = "0.10"

[dev-dependencies]
parallax = { version = "0.10", features = ["test-support"] } # GPUI's test platform, `#[parallax::gpui::test]`
```

## What it holds

| Path | What | Targets |
|---|---|---|
| `parallax::gpui` | our GPUI fork, whole and not wrapped (Tier B) | all |
| `parallax::widgets` | the widget library and theme ([widgets.md](widgets.md)) | all |
| `parallax::motion` | curves, springs, transitions, navigator, heroes ([motion.md](motion.md)) | all |
| `parallax::platform` | target and behaviour tables ([behaviour.md](behaviour.md)) | all |
| `parallax::ext` | extension traits on GPUI elements ([text-selection.md](text-selection.md)) | all |
| `parallax::android` | `jni` (Tier A, for plugins), surfaces, sharing ([android.md](android.md)) | Android |
| `parallax::web` | the semantics tree switch ([web-a11y.md](web-a11y.md)) | web |
| `parallax::linux` | `NativeViewBuffers`, `Committed` ([native-view-wayland.md](native-view-wayland.md)) | Linux |
| `parallax::windows` | `composition_device`, `on_composition_device_changed`, `set_native_view_automation_provider` ([native-view-webview2.md](native-view-webview2.md)) | Windows |
| `parallax::prelude` | GPUI's prelude and core types, common widgets and theme, the extension traits apps call daily (widgets, motion, ext), `run` | all |
| `parallax::run`, `android_main!`, `set_gesture_tuning`, `Error` | entry points and their error ([platform-feel.md](platform-feel.md)); on the web `run` also makes the browser's fetch GPUI's HTTP client, so `img("https://…")` loads (an app's own `set_http_client` in `launch` wins) | all |
| `parallax::run_with_window_when_shown` | `launch` and `open_window` apart, so the app runs without a window ([run-without-a-window.md](run-without-a-window.md)) | all but Android (`android_main!`) |
| `parallax::on_app_opened`, `AppOpened`, `AppAction` | the one way in and the one list of actions ([app-opened.md](app-opened.md)) | all |
| `parallax::app`, `android_app!` | the ten-line app: one window, the neutral look, a Scaffold ([facade-app.md](facade-app.md)) | all |

iOS has no module: `parallax-ios` is wired by `parallax::platform`, and apps call nothing in it. A backend item an
example or plugin needs is added to its target module by name, not as the whole backend crate.

## GPUI's macros without `use parallax::gpui`

GPUI's macros (`actions!`, `#[derive(IntoElement)]`, `#[derive(Action)]`, `#[parallax::gpui::test]`) emit `gpui::`
paths. Fork patch [0123](../patches/0123-macros-parallax-facade.patch) adds gpui-kit's facade rewrite
(`facade_paths.rs`, which official GPUI does not carry) with a row for `parallax`: when the calling
crate depends on `parallax`, those paths (`::gpui::` included, after a keyword or an arrow too) become `parallax::gpui::`. [tests/macros.rs](../crates/parallax/tests/macros.rs) checks
it. Caveat: the lookup reads the calling crate's Cargo.toml, dev-dependencies included, so a crate with `parallax`
only in `[dev-dependencies]` must not use GPUI's macros in its library code.

## The check

[check-facade-deps.sh](../scripts/check-facade-deps.sh) reads `cargo metadata` and fails when a workspace member
other than the facade and, in this repository, the crates under `crates/` depends on `parallax-gpui*`, on any
`parallax-*` crate the facade itself depends on, or on `parallax-ios` (every dependency kind and target). A crate added
to the facade is covered with no edit to the script. An out-of-workspace plugin: `--manifest-path its/Cargo.toml`,
which checks every member there, its `example/` app included. `--test` runs its rows.

## Old paths (before 0.4.0)

`parallax::parallax_widgets`, `::parallax_motion`, `::parallax_platform`, `::parallax_ext`, `::parallax_android`
and `::parallax_web` stay as `#[deprecated]` modules for at least two lines. rustc warns only when a `use` names
the module itself (`use parallax::parallax_widgets;`); a path through it compiles silently, so search for
`parallax::parallax_` when migrating. A direct `gpui = { package = "parallax-gpui", .. }` dependency still builds,
but the check above rejects it in examples and plugins.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
