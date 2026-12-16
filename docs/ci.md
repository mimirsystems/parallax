# CI

[ci.yml](../.github/workflows/ci.yml) runs in tiers ([ci-tiers.md](ci-tiers.md)): its `changes` job reads the changed
paths and turns on core (the GPUI fork, platform, backends, accessibility), essentials (motion and widgets), each
plugin, or docs; a core change also runs essentials and plugins, and every change runs docs. `main`, `release/*`, tags and manual runs run
everything. Runs: [GitHub Actions](https://github.com/xuckless/parallax/actions).

Every build job checks out, installs the toolchain from [rust-toolchain.toml](../rust-toolchain.toml), runs
[apply-patches.sh](../scripts/apply-patches.sh) to generate `build/` (patched GPUI and the
[fork crates](gpui-fork-crates.md), never committed), then runs its checks. Cargo output is cached per job, except in
the `gate5-*` jobs, which build from nothing.

## Jobs

The six builds are one matrix, a row per target; a row's core rows (commands) run only with the core tier.
"devices": the job drives an emulator, simulator, compositor or browser, or builds from nothing, so it skips plain
branch pushes (`gh workflow run ci.yml --ref <branch>` starts it). A newer run for the same ref and event cancels the
older one.

| Job | Tier | Runner | Runs |
|---|---|---|---|
| linux | essentials | ubuntu-latest | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; core rows: `parallax-accesskit-atspi-common`'s tests ([accesskit-fork-crates.md](accesskit-fork-crates.md)), `cargo package -p parallax-inlay-code-generator -p cargo-parallax`, `scripts/publish-fork.sh --dry-run`, package of the published libraries |
| windows | essentials | windows-latest | clippy (`-D warnings`), `cargo test --workspace`; the live-accent check ([system-colors.md](system-colors.md)); core rows: patch 0153's backdrop golden rows and GPU timing table and patch 0154's custom material rows on the runner's WARP, then its glass screenshot (artifact `backdrop-windows`) ([material-directx.md](material-directx.md#tests)) |
| macos | essentials | macos-latest | clippy (`-D warnings`), `cargo test --workspace` |
| ios | essentials | macos-latest | `cargo check --workspace` for `aarch64-apple-ios` and `aarch64-apple-ios-sim`; core rows: parallax-ios's clippy, and its tests in a booted simulator ([ios-a11y.md](ios-a11y.md#tests)) |
| android | essentials | ubuntu-latest | `cargo clippy --workspace --all-targets --target aarch64-linux-android -- -D warnings`, package of the published libraries |
| wasm | essentials | ubuntu-latest | `cargo check --workspace --exclude cargo-parallax --exclude parallax-push-sender --target wasm32-unknown-unknown`, package of the published libraries |
| java-tests | core | ubuntu-latest | [`scripts/java-test.sh`](android-tests.md) on JDK 21 and the runner's Android SDK; Gradle and Robolectric jars cached. Its own job (`java-tests`, not a matrix row): no Rust, no `build/` |
| patch-tests | core | ubuntu-latest | [`scripts/patch-test.sh`](../scripts/patch-test.sh): GPUI's own lib tests on the patched fork crate, every patch's tests among them, then the backends' pure modules as host crates (`windows-pure`, `d3d11-pure`, `web-pure`, …), and the Linux backend's ([patch-tests.md](patch-tests.md)); then [`fork-version-order.py`](../scripts/fork-version-order.py) on the computed fork version ([gpui-fork-versions.md](gpui-fork-versions.md)). Its own job, not a matrix row |
| linux-touch | essentials, devices | ubuntu-latest | Weston built from source, then [`record-traces.sh`](traces-desktop.md#linux-weston-headless) `wayland` at scale 2, `trace_replay`, `wayland` and `x11` at scale 1, `trace_replay`, then [`weston-selection-checks.sh`](text-selection-tests.md#live-checks), then [`wayland-native-view-checks.sh`](native-view-wayland-checks.md) in a headless GNOME Shell, then [`a11y-checks.sh`](desktop-a11y.md) `wayland` and `x11` (AT-SPI); the recordings, logs, NativeView screenshots and accessibility dumps are uploaded. Its own job |
| windows-touch | essentials, devices | windows-latest | `scripts/record-traces.sh windows`, `scripts/windows-touch-checks.sh`, then `trace_replay` on the fresh traces, then installs the WebView2 runtime if the image lacks it and runs `scripts/windows-native-view-checks.sh` ([native-view-windows.md](native-view-windows.md), [native-view-webview2.md](native-view-webview2.md)), then [`a11y-checks.sh windows`](desktop-a11y.md) (UI Automation) and `parallax-accesskit-windows`' tests ([accesskit-fork-crates.md](accesskit-fork-crates.md)); the traces, logs, NativeView screenshots and accessibility dumps are the `windows-touch` artifact ([windows-touch-harness.md](windows-touch-harness.md)). Its own job |
| android-smoke | essentials, devices | ubuntu-latest + KVM | [`adb-helpers-test.sh`](android-smoke.md) (its reconnect rows), then [`scripts/android-smoke.sh`](android-smoke.md) on an API 35 `google_apis` x86_64 emulator (Pixel 7 profile). Its own job, not a matrix row |
| api | essentials | ubuntu-latest | the public-API snapshots and cargo-semver-checks on the pinned nightly, the facade-only dependency check ([api-checks.md](api-checks.md)) |
| gate5-* | essentials, devices (release signing: core) | per target | every example through `cargo parallax` from a clean checkout ([ci-gate5.md](ci-gate5.md)) |
| essentials-* | essentials, devices | per target | [motion-idle-check.sh](motion-idle-check.md) and [widgets-checks.sh](widgets-checks.md) on linux (`wayland`, `x11`; first `looks-checks.sh host`, the Gallery's goldens on lavapipe, [looks-checks.md](looks-checks.md)), windows, macos (the demo opens), ios (iPad simulator), web (two parallel jobs on a release build: `essentials-web-chromium` with the motion checks and [web-back-check.mjs](../scripts/web-back-check.mjs), and `essentials-web-firefox`, `firefox` then `firefox-touch`), android (cached emulator), against a cached build |
| looks-winui, -swiftui, -gtk | looks (device; nightly, main, tags, its own paths) | windows-latest, macos-latest, ubuntu-latest (a Fedora container) | build the reference apps ([refapps.md](refapps.md)); gtk also measures its Gallery page. In `tier looks`: blocking where the jobs run, passing when skipped. The Android parity job against Compose was removed on 2026-12-09 ([known-flaky.md](known-flaky.md#removed-checks)); `looks-checks.sh android --ref compose` runs locally |
| system-linux, -windows, -macos, -ios, -android, -web | plugin:system (device) | per target | parallax-system's check table per target ([system-checks.md](system-checks.md)) |
| parallax-3d-linux, -web | plugin:3d (device) | ubuntu-latest | [3d-checks.sh](../scripts/3d-checks.sh) `wayland` (headless GNOME Shell, lavapipe) and `web` (Chrome, WebGL2 then WebGPU) ([plugin-3d-checks.md](plugin-3d-checks.md)) |
| plugins-windows-build | plugin-builds (device) | ubuntu-latest | clippy of `parallax-3d`, the inlay plugins and `parallax-passkeys` for `x86_64-pc-windows-msvc` (llvm-rc from apt `llvm`) |
| plugins-apple-build | plugin-builds (device) | macos-latest | clippy of `parallax-3d` and its example for macOS and `aarch64-apple-ios`; then [inlay-native-code-build.sh](../scripts/inlay-native-code-build.sh) `macos` and `ios`: every inlay plugin's Swift, the [native islands](native-islands.md)' Swift package and its host app, and [examples/inlay-wheel](../examples/inlay-wheel/). No simulator |
| plugin | plugins | ubuntu-latest | one row per plugin, the inlays and passkeys together: the facade-only check, clippy, tests, Android clippy, wasm check, its `ci.sh` with JDK 21 (system: Robolectric, [system-android.md](system-android.md); the inlays: `inlay-native-code-build.sh android`, all their Kotlin, the native islands' AAR and its host app, and examples/inlay-wheel) ([ci-tiers.md](ci-tiers.md#plugins)) |
| docs | every change | ubuntu-latest | [ci-docs-check.py](../scripts/ci-docs-check.py): links, index, lean limit ([ci-tiers.md](ci-tiers.md#docs)) |
| docs site | every change | ubuntu-latest | `cargo test -p guide-demos -p docs-gen` (demos match their pages), `cargo check -p guide-demos --target wasm32-unknown-unknown` (and with `--features gallery`, the local gallery), docs-gen over guide/, then the site built and its islands checked in headless Chrome (`islands-check.sh`, [web-islands.md](web-islands.md)) ([docs-site.md](docs-site.md)) |
| tier core, tier essentials, tier plugins, tier docs | — | ubuntu-latest | the required checks: pass when their tier's jobs passed or were skipped ([ci-tiers.md](ci-tiers.md#required-checks)) |

The Linux system libraries gpui_platform_linux links are listed once, in `LINUX_PACKAGES` at the top of `ci.yml` (a subset of Zed's `script/linux`).

## Android and wasm

Both check the whole workspace, nothing excluded. **Android:** `parallax-platform` depends on upstream `gpui_platform`
only off Android (it has no Android arm), so every crate compiles there ([platform.md](platform.md)). **wasm:**
single-threaded on stable (AGENTS.md "Web threading"): the workspace takes `gpui_platform` without its default
`multithreaded` feature, whose `wasm_thread` needs nightly.

## Published crates

Linux runs `scripts/publish-fork.sh --dry-run` (the fork crates package), and rows with a `package_target` package
`PUBLISHED_LIBS` once their fork version is on crates.io; `cargo-parallax` is packaged on Linux every run. What
each check proves and the publish-first order: [gpui-fork-crates.md](gpui-fork-crates.md#ci).

## Weekly drift report

[upstream-drift.yml](../.github/workflows/upstream-drift.yml), a separate workflow, applies every patch to GPUI main
weekly and reports; it builds no target: [upstream-drift.md](upstream-drift.md).

## Run the same checks locally

The commands, the Android NDK setup and the desktop touch runs: [ci-local.md](ci-local.md).

## Add a target

1. Add its rustup target to [rust-toolchain.toml](../rust-toolchain.toml).
2. Add one row to the `matrix.include` table in [ci.yml](../.github/workflows/ci.yml): `target`, `os`, `checks`, and
   `core` for commands only the core tier needs. Anything a target cannot build yet is an explicit `--exclude` with a
   comment saying why, never `continue-on-error`.
3. Add a row to the table above in the same change.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
