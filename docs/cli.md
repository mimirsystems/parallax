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
| `package windows\|linux\|macos [--format <name>]…`, `publish play\|app-store\|microsoft-store\|flathub [--file <package>] [--track <name>] [--url <https url>] [--public] [--dry-run]` | Installers from the release build (NSIS, MSI, deb, AppImage, pacman through cargo-packager 0.11, and MSIX; the Mac's dmg is `build macos`'s own); a built `.aab`, `.ipa` or `.msix` checked and sent to the store's test track, `--public` for a production one | [publishing.md](publishing.md) |
| `doctor` | Every tool the targets need as one table: how it is found, the version wanted, the command that fixes it; `run` and `build` check the same rows | [cli-doctor.md](cli-doctor.md) |
| `new <name>`, `new --plugin <name>` | An app crate in `./<name>` (the five files of new-app.md); a plugin crate: lib on the facade, Java and Swift, example app, CI | [new-app.md](new-app.md), [plugins.md](plugins.md) |
| `inlays [--check]` | In a plugin crate: the Rust, Swift and Kotlin of its inlay kinds, from `inlays/*.toml`; `--check` fails when they are stale | [cli-inlays.md](cli-inlays.md) |
| `shot\|record [--release] [--out …] [--crop x,y,w,h] [--weston <dir>] …` | Linux: the app in a private headless Weston, a PNG (`shot`) or frames, mp4, webm or gif (`record`) taken from outside; the app needs no code | [cli-shot.md](cli-shot.md) |
| `--help`, `-h`, `help` | Prints the usage text and exits 0 | this page |
| `run <target> … -- <app args>` | The app's own arguments: desktop `cargo run -- …`, macOS and iOS process arguments, web the URL's query, Android `--name value` pairs as the Intent's string extras | each target's doc |

## More

- Which file holds what, and how to add a target: [cli-source.md](cli-source.md).
- `parallax.toml`, every shared key and each target's table: [cli-toml.md](cli-toml.md).

CI runs every command from a clean checkout: [ci.md](ci.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
