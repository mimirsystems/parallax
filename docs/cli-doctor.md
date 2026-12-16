# cargo parallax doctor

Up: [cli.md](cli.md)

`cargo parallax doctor` prints one row per tool the targets need: whether it is found, what was found, the version
wanted and, when it is not met, the command that fixes it. Rows for another OS are left out (Xcode on Linux). In an app
directory the wasm-bindgen row wants the version of the app's `Cargo.lock`. It exits 1 when a row some target needs
is not met; a row no target fails without (wasm-opt, adb, the iOS simulators) is only marked `optional`.

`run` and `build` check the same rows for their target before the long build ([doctor.rs](../crates/cli/src/doctor.rs),
`require`), and list every unmet row with its fix, not the first only.

| Tool | Found by | Wanted | Needed by |
|---|---|---|---|
| Rust targets | `rustc --print sysroot`, `lib/rustlib/<triple>` | the build's triples (below) | android, ios, macos, web |
| Android SDK | `$ANDROID_HOME` | a directory | android |
| Android NDK | `$ANDROID_NDK_HOME`, else the only one in `$ANDROID_HOME/ndk` | any one, complete | android |
| adb | `$ANDROID_HOME/platform-tools` | any | `run android` fails on it |
| JDK | `$JAVA_HOME/bin/java`, else `java` | 17 or newer | android |
| Xcode | `xcodebuild -version` | any | ios, macos |
| iOS simulators | `xcrun simctl list devices available` | an iOS runtime | |
| Metal Toolchain | `xcrun metal --version` | any | ios, macos |
| wasm-bindgen | `wasm-bindgen --version` | the `wasm-bindgen` crate's version in `Cargo.lock` | web |
| wasm-opt | `wasm-opt --version` | any (release web builds skip it without) | |
| Linux packages | `pkg-config --exists` per library | fontconfig, freetype2, wayland-client, x11-xcb, xkbcommon-x11 | linux |

To check another tool: add a row to `ROWS` in [doctor.rs](../crates/cli/src/doctor.rs): its probe, how it is found, what
is wanted, the fix (`{{have}}` is what the probe reported) and the targets that need it. This table repeats it.

The Rust targets each build passes to cargo, `TRIPLES` in [doctor.rs](../crates/cli/src/doctor.rs). `doctor` checks
the targets this host builds, for the app's `parallax.toml` (outside an app, its defaults). linux and windows build for
the host itself, with no `--target`.

| Target | Host | Triples |
|---|---|---|
| android | any | each of `android.abis`: `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android` (default: the first and last) |
| ios | macOS | simulator and device for this Mac's CPU: `aarch64-apple-ios-sim` and `aarch64-apple-ios` (Apple silicon), `x86_64-apple-ios` and `aarch64-apple-ios` (Intel) |
| macos | macOS | each of `macos.archs`: `aarch64-apple-darwin`, `x86_64-apple-darwin` (default: arm64) |
| web | any | `wasm32-unknown-unknown` |

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
