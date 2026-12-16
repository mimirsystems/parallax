# cargo parallax on iOS

`cargo parallax run ios [--release] [--simulator <name|udid> | --device [<name|udid>]]` builds the app crate's binary,
wraps it in a generated Xcode project, installs it and runs it with its log on the terminal.
`cargo parallax build ios [--release]` stops at the device `.app`; with `--native-islands-package` it makes a Swift
package of the app's islands instead ([native-islands-ios.md](native-islands-ios.md)). macOS only (Xcode); elsewhere
`WrongHost`. Source: [ios.rs](../crates/cli/src/ios.rs), [templates/ios/](../crates/cli/templates/ios/), keys in
[config.rs](../crates/cli/src/config.rs). Overview and the shared `[app]` keys: [cli.md](cli.md).

## parallax.toml `[ios]`

Value defaults are one table, `IOS_DEFAULTS` in [config.rs](../crates/cli/src/config.rs); `ios.team` defaults to none.

| Key | Default | Meaning |
|---|---|---|
| `ios.team` | none | Apple team id (ten characters, Membership details on developer.apple.com). Needed for `--device`; `build ios` without it is unsigned. Only the id: Xcode signs with the account signed in under Xcode → Settings → Accounts. Never put credentials here |
| `ios.min_ios` | `"17.0"` | `IPHONEOS_DEPLOYMENT_TARGET` for cargo and Xcode; below 17 is an error ([AGENTS.md](../AGENTS.md), Minimum OS) |

`app.name` is the home-screen name, `app.id` the bundle id (iOS refuses `_`, which Android allows), `app.icon` is
rendered with `resvg` to every file of the AppIcon set, opaque over the SVG's tile colour (white if none);
`[app.icon]` and `[app.splash]`: [cli-icon-splash.md](cli-icon-splash.md). The bundle
versions are `app.version` (else the crate's) through Flutter's build-name / build-number rules ([version.rs](../crates/cli/src/version.rs)).

## What `run ios` does

1. `cargo metadata`: the app package, its bin target (the only one, or the one named like the package) and
   the target directory. iOS runs the binary (`fn main` calling `parallax::run`), like desktop.
2. Picks before the long build, through the destination's row (`SIMULATOR`, `DEVICE`: SDK, Rust targets, signing,
   how to list and launch): `--simulator` matches an available iOS simulator's name or udid (`simctl list`); a name
   in two iOS runtimes is `IosTargetAmbiguous`, listing each udid with its runtime. Without a name exactly one must be
   booted. `--device` takes the only connected, paired physical iOS device (`devicectl list devices`): paired, and its
   `transportType` one Flutter's `IOSCoreDevice.connectionInterface` knows (`wired`, `localNetwork`; the
   `CONNECTION_INTERFACES` table), so a device devicectl only remembers is never picked unnamed; or the one named.
   `--device` needs `ios.team`.
3. Plugins' `apple` and `ios` sources (`.swift`, `.m`, `.mm`: [plugins-apple.md](plugins-apple.md)) compiled for `<t>` by `xcrun swiftc` / `clang` / `clang++`,
   then `cargo build --bin <bin> --target <t>` (`cargo rustc` with the objects, Swift runtime paths and frameworks as
   link arguments when a plugin has any) with `IPHONEOS_DEPLOYMENT_TARGET`; host CPU → Rust target is the row's
   `rust_targets` (`aarch64-apple-ios-sim`, `x86_64-apple-ios` on Intel, `aarch64-apple-ios`).
4. Writes the project to `<target dir>/parallax/ios/<package>/`: `Runner/` is deleted and every `PROJECT_FILES` row is
   rewritten, plus `Parallax/Generated.xcconfig` (binary path per SDK, versions, `DEVELOPMENT_TEAM`). `build/` stays.
   It opens in Xcode as is; after a Rust change rerun cargo parallax (Xcode only copies the binary in).
5. `xcodebuild` with Flutter's arguments (`buildXcodeProject` in flutter_tools' `mac.dart`): `-quiet`,
   `BUILD_DIR=<project>/build`, `-sdk`, `-destination id=<udid>`; simulators and unsigned builds get
   `CODE_SIGNING_ALLOWED=NO`, a team gets `-allowProvisioningUpdates -allowProvisioningDeviceRegistration`.
6. Simulator: `simctl bootstatus -b` (boots it and waits), `simctl install`, `simctl launch --console-pty`. The
   window is Xcode's own app (Simulator; DeviceHub in Xcode 27), which you open; the app runs without it.
   Device: `devicectl device install app`, `devicectl device process launch --console`. The app's stdout and stderr
   (env_logger) stream until it exits; Ctrl-C stops it. Env for the app: `SIMCTL_CHILD_RUST_LOG=debug` (simulator),
   `DEVICECTL_CHILD_RUST_LOG=debug` (device). App arguments after `--` follow the bundle id on the launch line.

`--release` builds Rust with `--release` and Xcode's Release configuration. `build ios` prints the `.app` path,
`build/<Configuration>-iphoneos/Runner.app`.

## Generated project

Ported from Flutter's `packages/flutter_tools/templates/app/ios.tmpl` @ 3.50.1 (ledger:
[PORTED.md](../third_party/flutter/PORTED.md)). Flutter's object ids are kept, so later template fixes diff in.

| File | Notes |
|---|---|
| [project.pbxproj](../crates/cli/templates/ios/Runner.xcodeproj/project.pbxproj) | One `Runner` target: "Run Script" copies `$PARALLAX_BINARY` in as the executable, then Resources. Xcode embeds the Swift libraries the plugins' Swift needs and iOS lacks (device builds). `TARGETED_DEVICE_FAMILY = "1,2"`: iPads run natively, not scaled |
| [Info.plist](../crates/cli/templates/ios/Runner/Info.plist) | GPUI's scene delegate `GPUIIosSceneDelegate` under "Default Configuration", Flutter's orientations, 120 Hz on ProMotion phones; plugins' `info_plist` keys last |
| [LaunchScreen.storyboard](../crates/cli/templates/ios/Runner/Base.lproj/LaunchScreen.storyboard) | White until GPUI's first frame; with `[app.splash]` MAUI's storyboard replaces it ([cli-icon-splash.md](cli-icon-splash.md)) |
| [AppIcon Contents.json](../crates/cli/templates/ios/Runner/Assets.xcassets/AppIcon.appiconset/Contents.json) | Flutter's set, verbatim; its `images` are the table of PNGs `app.icon` is rendered to (no `app.icon`: no PNGs, iOS's blank icon) |
| [Debug/Release.xcconfig](../crates/cli/templates/ios/Parallax/) | Include `Generated.xcconfig` |
| [Runner.xcscheme](../crates/cli/templates/ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme) | Shared scheme for `xcodebuild -scheme Runner` and Xcode |

## Requirements

| Need | If missing |
|---|---|
| Xcode (`xcrun xcodebuild`, `simctl`, `devicectl`) | Install it, open it once, `sudo xcode-select -s /Applications/Xcode.app` |
| Rust iOS targets | `rustup target add aarch64-apple-ios-sim aarch64-apple-ios` |
| An iOS simulator runtime | Xcode → Settings → Components |
| For `--device`: `ios.team`, a paired, unlocked device, the team's account in Xcode | First run: trust the developer on the device (Settings → General → VPN & Device Management) |

`run ios --simulator` also signs the app and each extension ad hoc (`codesign --sign -`) after the build, with their
entitlements, `$(PARALLAX_APP_ID)` expanded to the app id ([ios.rs](../crates/cli/src/ios.rs) `adhoc_sign`): a simulator
reads an App Group from the signature, so a widget draws what the app wrote for it instead of "Open the app to set up
this widget". `build ios` without a team stays unsigned.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
