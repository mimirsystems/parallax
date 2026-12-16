# Code ported from Prism

[0xtlt/prismsdk](https://github.com/0xtlt/prismsdk) is `MIT OR Apache-2.0` (`LICENSE` here is its MIT file, shipped as
`LICENSE-PRISM`). Parallax uses it under MIT. One row per file that ports it, with what it left out (AGENTS.md porting
rules 3, 4, 10). Pinned commit: `d8dad480158b9d1a207f745b6b2db30dd6a69bdf`. Its renderers and UI are not taken.

| Prism path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `crates/prism-core/src/storage.rs` (`FileStorage`) | `d8dad48` | `plugins/app-storage/src/settings_files.rs` | port | the `Storage` trait, `MemoryStorage`, the synced `Cloud` store and its handlers, the `App` methods (`data_dir`, `cloud_storage`), `eprintln!` (errors are returned). Changed: methods return `Result`; the key is percent-encoded the same way |
| `crates/prism-cli/platform/android/java/dev/prism/PrismSecurity.java` (Secrets: `file`, `keystore`, `aesKey`, `set` and `get` of kind 0) | `d8dad48` | `plugins/app-storage/android/java/io/github/xuckless/parallax/appstorage/SecureStore.java` | port | the biometric kind (RSA-wrapped key, `BiometricPrompt`: the biometric crate's), the device owner checks, passkeys and web sign-in, `PrismHost.context`, `PrismDevice.reply`/`fail` (values are returned, errors thrown). The stored bytes keep Prism's kind-0 layout (`[0][iv 12][AES-GCM]`) |
| `crates/prism-apple-build/apple/Extension/PrismRenderer.swift` | `d8dad48` | `plugins/live-activities/apple/extension/ParallaxRenderer.swift` | port | nothing; renamed. Added: a link may be a whole URL |
| `crates/prism-apple-build/apple/Extension/PrismWidgetKit.swift` (`PrismLiveActivity`) | `d8dad48` | `plugins/live-activities/apple/extension/ParallaxSurfaces.swift` | port | home-screen widgets: timelines, configuration intents, refresh. Added: the extension's `@main` bundle |
| `crates/prism-apple-build/apple/Shared/PrismActivityAttributes.swift` | `d8dad48` | `plugins/live-activities/apple/app/shared/ParallaxActivityAttributes.swift` | port | decoding a number `id` |
| `crates/prism-apple-build/apple/Shared/PrismWidgetAction.swift` | `d8dad48` | `plugins/live-activities/apple/app/shared/ParallaxSurfaceAction.swift` | port | the App Group queue of actions run in the extension |
| `crates/prism-apple-build/apple/Bridge/PrismBridge.swift` (Live Activities), `Bridge/PrismPush.swift` (Live Activity push tokens) | `d8dad48` | `plugins/live-activities/apple/app/ParallaxLiveActivities.swift` | port | notifications, widgets, background tasks, tvOS and visionOS stubs |
| `crates/prism-core/src/surfaces.rs` (`SNode::write_json` keys, `ActivityContent`, `payload_size`) | `d8dad48` | `plugins/live-activities/src/surface.rs`, `src/lib.rs` | port (keys) | snapshotting GPUI elements (→ our own part tree), drawings, gradients, typography beyond size, weight and tabular digits, fitting by rounding drawings |
| `crates/prism-apple-build/src/lib.rs` (`BridgeFeatures::swift_flags`, the widget-extension build) | `d8dad48` | `crates/cli/src/plugin.rs` (`swift_conditions`), `crates/cli/src/ios_extensions.rs` | pattern | clang runtime and deployment-target clamping (our link goes through the clang driver; `min_ios` sets the target) |
| `crates/prism-apple-build/src/lib.rs` (`INTENTS_PROTOCOLS`), `crates/prism-cli/platform/scripts/ios-run.sh` (step 6b, the app's `Metadata.appintents`) | `d8dad48` | `crates/cli/src/plugin.rs` (`INTENTS_PROTOCOLS`, `app_intents_metadata`) | port (list), pattern | the widget extension's own extraction (Xcode builds ours); `--static-metadata-file-list` and `--bundle-identifier` follow rules_apple's `app_intents.bzl` |
| `crates/prism-cli/platform/android/java/dev/prism/PrismSurface.java` (the renderer) | `d8dad48` | `plugins/live-activities/android/java/io/github/xuckless/parallax/liveactivities/Surface.java` | port | gradients and drawn shapes as bitmaps, text transforms, PrismHost's dark mode. Added: images from the app's assets (`im`) |
| `crates/prism-cli/platform/scripts/android-run.sh` (the `prism_<kind>_<size>.xml` loop) | `d8dad48` | `plugins/live-activities/android/res/layout/parallax_surface_*.xml` | port (generated once) | nothing; renamed |
| `crates/prism-cli/platform/android/java/dev/prism/PrismSurface.java` (`activity`, `open`) | `d8dad48` | `plugins/live-activities/android/java/io/github/xuckless/parallax/liveactivities/LiveUpdates.java`, `Surface.java` (`open`) | port | `PrismDevice.whenAllowed` (→ a result), the `prism:` scheme (→ the link as given, to the launcher Activity) |
| `crates/prism-cli/platform/android/java/dev/prism/PrismWidget.java` (`Action`) | `d8dad48` | `plugins/live-activities/android/java/io/github/xuckless/parallax/liveactivities/SurfacePress.java` | port | the async job and `finished` (→ `ParallaxStartWithoutWindow` and a native call) |

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
