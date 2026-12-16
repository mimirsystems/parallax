# cargo-parallax source

Up: [cli.md](cli.md)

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

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
