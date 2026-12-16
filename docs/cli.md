# cargo-parallax

`cargo parallax <verb> <target> [flags]` builds the app crate in the current directory for one target, from the
`parallax.toml` next to its `Cargo.toml`. Install: `cargo install --path crates/cli` (or `cargo install cargo-parallax`).

The flags below mirror the `flags` column of `COMMANDS` in [main.rs](../crates/cli/src/main.rs), which also prints
them as the usage text; change both together.

| Command | What it does | Doc |
|---|---|---|
| `run android [--release] [--device <serial>]` | NDK build, generated Gradle project, `adb install`, launch | [cli-android.md](cli-android.md) |
| `build android [--release] [--apk\|--aab\|--native-islands-package]` | The same, no install; `--release`: a signed App Bundle; `--native-islands-package`: the app's islands as an AAR for another app | [cli-android-release.md](cli-android-release.md), [native-islands-android.md](native-islands-android.md) |
| `run ios [--release] [--simulator <name\|udid> \| --device [<name\|udid>]]` | cargo build, generated Xcode project, simulator or device run with its log | [cli-ios.md](cli-ios.md) |
| `build ios [--release] [--native-islands-package]` | Device build, signed when `ios.team` is set; `--native-islands-package`: the app's islands as a Swift package for another app | [cli-ios.md](cli-ios.md), [native-islands-ios.md](native-islands-ios.md) |
| `run web [--release] [--port <n>] [--host <address>] [--open]` | wasm32 build, wasm-bindgen, host page, local server | [cli-web.md](cli-web.md) |
| `build web [--release]` | The deployable site only; `--release` runs wasm-opt when installed | [cli-web.md](cli-web.md) |
| `run\|build macos [--release]` | A real `.app` (Info.plist, icon, ad-hoc or Developer ID signature), run from inside the bundle | [cli-desktop.md](cli-desktop.md) |
| `build macos … [--notarize <keychain profile>] [--dry-run]` | Notarize, staple and check the Developer ID bundle (and dmg); `--dry-run` prints the steps | [cli-macos-signing.md](cli-macos-signing.md) |
| `run\|build linux\|windows [--release]` | `cargo run` / `cargo build` of the app crate | [cli-desktop.md](cli-desktop.md) |
| `run\|build [--release]` | No target: this machine's desktop | [cli-desktop.md](cli-desktop.md) |
| `package windows\|linux\|macos [--format <name>]…`, `publish play\|app-store\|microsoft-store [--file <package>] [--track <name>] [--public] [--dry-run]` | Installers from the release build (NSIS, MSI, deb, AppImage, pacman through cargo-packager 0.11, and MSIX; the Mac's dmg is `build macos`'s own); a built `.aab`, `.ipa` or `.msix` checked and sent to the store's test track, `--public` for a production one | [publishing.md](publishing.md) |
| `new --plugin <name>` | A plugin crate in `./<name>`: lib on the facade, Java and Swift, example app, CI; `new` without `--plugin` points at the app's five files instead of generating them | [plugins.md](plugins.md), [new-app.md](new-app.md) |
| `inlays [--check]` | In a plugin crate: the Rust, Swift and Kotlin of its inlay kinds, from `inlays/*.toml`; `--check` fails when they are stale | [cli-inlays.md](cli-inlays.md) |
| `shot\|record [--release] [--out …] [--crop x,y,w,h] [--weston <dir>] …` | Linux: the app in a private headless Weston, a PNG (`shot`) or frames, mp4, webm or gif (`record`) taken from outside; the app needs no code | [cli-shot.md](cli-shot.md) |
| `--help`, `-h`, `help` | Prints the usage text and exits 0 | this page |
| `run <target> … -- <app args>` | The app's own arguments: desktop `cargo run -- …`, macOS and iOS process arguments, web the URL's query, Android `--name value` pairs as the Intent's string extras | each target's doc |

## Source

| File | Holds |
|---|---|
| [main.rs](../crates/cli/src/main.rs) | One `Verb` enum (`run`, `build`) and the `COMMANDS` table, one row per target: name, `Kind` (`Mobile` or `Desktop`, with the host OS it builds on), handler, and the flags of each verb, from which the usage text is generated. Every handler takes the verb and parses its own flags. To add a target: a row there and its lines in the table above |
| [cargo.rs](../crates/cli/src/cargo.rs) | What every target shares: `Profile` and its `ProfileRow` (`--release`, Cargo's dir, Gradle's and Xcode's build type, wasm-bindgen's flags, wasm-opt), `App` (the app crate from `cargo metadata`: its package, `cdylib` and bin; `build` with the target's triples and env, `artifact`, the `generated` directory), running tools (`capture`, `step`) |
| [template.rs](../crates/cli/src/template.rs) | `{{key}}` templates, XML escaping, reading and writing files, clearing a generated tree |
| [config.rs](../crates/cli/src/config.rs) | `parallax.toml`: one `*_DEFAULTS` table per section with value defaults (`ANDROID_`, `IOS_`, `WEB_`, `MACOS_`; a default of none is a field comment and a doc row), every value checked, password keys refused |
| [icon.rs](../crates/cli/src/icon.rs), [splash.rs](../crates/cli/src/splash.rs) | `app.icon` rendered for each target: Android launcher icon, iOS AppIcon set, macOS `AppIcon.icns`, web PNGs for `[app.icon]`; `[app.splash]` as Android theme and drawables, iOS launch storyboard ([cli-icon-splash.md](cli-icon-splash.md)) |
| [version.rs](../crates/cli/src/version.rs) | Flutter's build-name / build-number rules: `app.version` → Android `versionName` and `versionCode`, Apple `CFBundleShortVersionString` / `CFBundleVersion` |
| [android.rs](../crates/cli/src/android.rs), [ios.rs](../crates/cli/src/ios.rs), [web.rs](../crates/cli/src/web.rs), [macos.rs](../crates/cli/src/macos.rs), [desktop.rs](../crates/cli/src/desktop.rs) | One module per target; templates in [templates/\<target\>/](../crates/cli/templates/) |
| [plugin.rs](../crates/cli/src/plugin.rs), [new.rs](../crates/cli/src/new.rs) | Plugins' `[package.metadata.parallax]`, read from every dependency and merged into the Gradle and Xcode projects; `new --plugin` and its [templates/plugin/](../crates/cli/templates/plugin/) ([plugins.md](plugins.md)) |
| [shot.rs](../crates/cli/src/shot.rs) | `shot` and `record`: parsed before the target commands, own flags, the headless Weston session ([cli-shot.md](cli-shot.md)) |
| [error.rs](../crates/cli/src/error.rs) | Every failure, each naming what to set or install |

A target with a host (iOS and macOS: macOS; Linux; Windows) is never cross-built: on another OS the command fails
with `WrongHost` before anything runs.

## parallax.toml

Unknown keys and tables are errors. The `[app]` table is shared by every target; each target's own table is in its
doc: `[android]` [cli-android.md](cli-android.md), `[android.release]` [cli-android-release.md](cli-android-release.md), `[[app.file_types]]` [cli-file-types.md](cli-file-types.md),
`[ios]` [cli-ios.md](cli-ios.md), `[web]` [cli-web.md](cli-web.md), `[macos]` [cli-desktop.md](cli-desktop.md), `[shot]` [cli-shot.md](cli-shot.md).

| Key | Required | Default | Meaning |
|---|---|---|---|
| `app.name` | yes | | Launcher label, `CFBundleName`, the web page's title unless `web.title` |
| `app.id` | yes | | Android application id and Gradle namespace; Apple bundle id (no `_` on iOS), e.g. `io.github.xuckless.parallax.hello` |
| `app.icon` | no | none: each platform's default icon | SVG path relative to `parallax.toml`, rendered fresh each run ([icon.rs](../crates/cli/src/icon.rs)); or the `[app.icon]` table, .NET MAUI's MauiIcon (`file`, `foreground`, `foreground_scale`, `color`, `tint`): [cli-icon-splash.md](cli-icon-splash.md) |
| `app.splash` | no | none: plain launch screens | The `[app.splash]` table, MAUI's MauiSplashScreen (`file`, `color`, `base_size`, `tint`) on Android, iOS and the web: [cli-icon-splash.md](cli-icon-splash.md) |
| `app.version` | no | the Cargo package version | Flutter's `1.2.3+4` form: build name `1.2.3` (`versionName`, `CFBundleShortVersionString`), build number `4` (`versionCode` unless `android.version_code`, `CFBundleVersion`) ([version.rs](../crates/cli/src/version.rs)) |
| `[[widgets]]` | no | none | The app's home-screen widget kinds: `id`, `title`, `description`, `ios_families` (default `["systemSmall"]`), `android_min_size` (dp, default the smallest family's), `android_resize` (`none`, `horizontal`, `vertical`, `both`: the default). Needs [parallax-home-screen-widgets](../plugins/home-screen-widgets/README.md) ([home_screen_widgets.rs](../crates/cli/src/home_screen_widgets.rs)) |
| `[[controls]]` | no | none | Control Center buttons (iOS 18) and quick-settings tiles (Android): `id`, `title`, `action` (an `AppAction`'s name), `symbol` (SF Symbol), `android_icon` (a drawable), `opens_app` (default `false`). Needs [parallax-home-screen-widgets](../plugins/home-screen-widgets/README.md) |
| `app.assets` | no | none: no files | A directory, relative to `parallax.toml`, copied as-is into each build: the iOS `.app`, the APK's `assets/`, the web site, macOS `Contents/Resources`, next to the Linux and Windows binary ([cli-assets.md](cli-assets.md)) |

There is no `lib` or `bin` key: names come from the crate's targets in `cargo metadata`, so they cannot drift from
`Cargo.toml`.

```toml
[app]
name = "Hello"
id = "io.github.xuckless.parallax.hello"
icon = "../../assets/brand/parallax-app-icon.svg"

[app.splash]          # optional: cli-icon-splash.md
file = "splash.svg"
color = "#512BD4"

[android]
abis = ["x86_64"]
```

CI runs every command from a clean checkout: [ci.md](ci.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
