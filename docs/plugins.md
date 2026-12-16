# Plugins

A plugin is a crate that adds to Parallax apps: Rust API, and Java, Kotlin or Swift where the OS has the feature. This is
the contract every plugin keeps, ours (`parallax-system`) and third parties' alike. Versioning rules:
[api-stability.md](api-stability.md).

## The contract

1. **Depend on `parallax = "0.N"` only**, never on `parallax-gpui*`, `gpui*` or the inner `parallax-*` crates. One
   facade version pins a tested set ([compatibility.md](compatibility.md)), and its exact `=` fork pins make cargo
   refuse a plugin built for another line, with a version error rather than type errors. The template's CI checks it.
2. **Use Tier A extension points** (`RootPlugin`, theme presets, behaviour rows) where they exist; code against
   `parallax::gpui` (Tier B) is the plugin's own risk in each new line.
3. **Name it neutrally**: no `parallax-` prefix (that is the project's own namespace, AGENTS.md naming), no Apple,
   Google or Microsoft marks. `cargo parallax new --plugin` refuses `parallax*` names, and Java or Swift keywords
   (the name becomes the Java package segment and the Swift module).
4. **Declare native code** in `[package.metadata.parallax]` (below), nowhere else: no build script copying files.
5. **Keep a compatibility table** in the README: one row per plugin release with its `parallax` line and Rust.
6. **CI on every target** against the facade, plus `cargo-semver-checks` once published (the template's workflow).

## `cargo parallax new --plugin <name>`

Writes `./<name>/` from [templates/plugin/](../crates/cli/templates/plugin/) ([new.rs](../crates/cli/src/new.rs)): a
lib whose `greeting(window)` calls Java on Android (`parallax::android::jni` inside
`parallax::android::with_activity`, both Tier A; `parallax::android::jni_helpers` has the local frame, string and
`String[]` helpers parallax-android's own services use) and Swift on iOS (a `@_cdecl` C symbol), Rust elsewhere; `example/`
(an app: `cd example && cargo parallax run android`); README with the compatibility row; `LICENSE-MIT` and
`LICENSE-APACHE` (`MIT OR Apache-2.0`); `rust-toolchain.toml` at the line's toolchain; `.github/workflows/ci.yml`
(facade-only check, fmt/clippy/test on three desktops, clippy plus `cargo parallax build` for Android, iOS and the
web, semver checks on pull requests). The template's manifests are stored as `Cargo.toml.tmpl` (`cargo package` drops
a directory holding a `Cargo.toml`; a test refuses one under `templates/`) and written as `Cargo.toml`.

## `[package.metadata.parallax]`

Read by [plugin.rs](../crates/cli/src/plugin.rs) from every package the app reaches through normal dependencies
(dev and build dependencies are skipped; the app itself counts and may declare every key), each after the plugins it
depends on. A table with an `android`, `apple`, `ios` or `macos` key is a plugin's, and then unknown keys are errors;
one with none belongs to another tool (the name is generic) and is ignored, so a misspelt platform alone declares
nothing. Paths are relative to the crate's `Cargo.toml` and must exist.

| Key | What cargo parallax does with it |
|---|---|
| `android.java` | A directory added to the Gradle project's `java.srcDirs` |
| `android.kotlin` | The same for Kotlin, compiled by AGP's built-in Kotlin (2.2 with AGP 9.3.1) together with the Java: each sees the other |
| `android.compose` | `true` turns on Jetpack Compose for the app: the compiler plugin, the Compose BOM and `androidx.compose.ui:ui` (`COMPOSE` in [android.rs](../crates/cli/src/android.rs)). The plugin's `dependencies` may then leave out a version the BOM has (`androidx.compose.material3:material3`). No plugin asks: nothing is added |
| `android.resources` | A `res/` directory merged into the app's. `R` has the app's package, so look ids up by name (`getResources().getIdentifier`); prefix the names, two plugins' resources share one space |
| `android.permissions` | `<uses-permission>` lines by their full names (`android.permission.CAMERA`), merged and sorted, each once |
| `android.application` | A file of XML placed inside `<application>` as written (providers, services, receivers, `<meta-data>`). `android.app_widget_provider`: a class cargo parallax subclasses per `[[widgets]]` kind ([home_screen_widgets.rs](../crates/cli/src/home_screen_widgets.rs)) |
| `android.proguard` | Keep rules added to release builds' R8 files: keep every class Rust calls over JNI |
| `android.dependencies` | Maven coordinates (`group:artifact:version`, from `google()` or `mavenCentral()`), merged and sorted, each an `implementation` line in the Gradle project |
| `apple.sources` | A directory of `.swift`, `.m` and `.mm` files, subdirectories included, built for iOS and macOS ([plugins-apple.md](plugins-apple.md)) |
| `apple.frameworks` | `-framework <name>` for the link, merged. Swift's own imports link by themselves |
| `apple.info_plist` | Keys added to the app's Info.plist (TOML strings, booleans, numbers, arrays, tables). Keys cargo parallax sets are refused; two plugins setting one key must agree, except arrays (`UIBackgroundModes`), which join, each item once |
| `apple.requires_info_plist`, `apple.entitlements`, `apple.swift_conditions`, `ios.app_intents` | Reason texts the app must set (the build names a missing one), iOS entitlements merged with the app's, cargo feature → Swift `-D` condition, App Intents metadata into the bundle ([plugins-apple.md](plugins-apple.md)) |
| `ios.*`, `macos.*` | The same keys for one OS, beside `apple`'s. Their `sources` join the same Swift module; the directories must not contain each other |

`parallax-android` declares its own Java this way ([Cargo.toml](../crates/android/Cargo.toml)). Native code is built
only by `cargo parallax`: a plain `cargo build` builds the Rust side, and a binary that calls a plugin's Swift by
symbol then fails to link. Look Objective-C classes up by name at run time (`AnyClass::get`) and it links, with the
class absent.

Not supported: SwiftPM and CocoaPods packages (system frameworks cover the planned plugins; vendor a small library's
sources in `apple.sources` instead), assets, and native code on Windows and Linux (plugins there use Rust crates).

How Apple sources are built, and importing another plugin's Swift module: [plugins-apple.md](plugins-apple.md).
Patterns ported (ledgers): Expo's module config and autolinking ([third_party/expo](../third_party/expo/PORTED.md)),
Flutter's pubspec `flutter: plugin: platforms:`
([third_party/flutter](../third_party/flutter/PORTED.md)), Tauri's mobile plugin folders
([third_party/tauri](../third_party/tauri/PORTED.md)).

## In this repository

[parallax-system](system.md) (`plugins/system`) was the first real plugin: made by `cargo parallax new --plugin
system`, renamed (the CLI refuses `parallax*` names; ours is the project's own), a workspace member with path
dependencies, a `PLUGINS` row in [ci-tiers.py](../scripts/ci-tiers.py) and device jobs; so are [looks](looks.md) and [3d](plugin-3d.md).

## Activity results

Android plugin Java that needs an Activity result or the Activity's end: [plugins-android.md](plugins-android.md).
The sample plugin's check on each target ([examples/plugin-hello](../examples/plugin-hello/)): [plugins-pilot.md](plugins-pilot.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
