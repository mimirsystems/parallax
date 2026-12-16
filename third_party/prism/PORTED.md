# Ported from Prism

Prism ([0xtlt/prismsdk](https://github.com/0xtlt/prismsdk)) is MIT or Apache-2.0 (both texts here); Parallax takes
it under MIT. A crate carrying a port declares `MIT` and ships `LICENSE-PRISM`. Rows follow AGENTS.md porting rules 4
and 10 so later Prism changes can be compared. Pinned commit: `d8dad48`.

| Prism path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `crates/prism-apple-build/apple/Extension/PrismRenderer.swift` | `d8dad48` | `plugins/live-activities/apple/extension/ParallaxRenderer.swift` | port | nothing; renamed. Added: a link may be a whole URL |
| `crates/prism-apple-build/apple/Extension/PrismWidgetKit.swift` (`PrismLiveActivity`) | `d8dad48` | `plugins/live-activities/apple/extension/ParallaxSurfaces.swift` | port | home-screen widgets: timelines, configuration intents, refresh. Added: the extension's `@main` bundle |
| `crates/prism-apple-build/apple/Shared/PrismActivityAttributes.swift` | `d8dad48` | `plugins/live-activities/apple/app/shared/ParallaxActivityAttributes.swift` | port | decoding a number `id` |
| `crates/prism-apple-build/apple/Shared/PrismWidgetAction.swift` | `d8dad48` | `plugins/live-activities/apple/app/shared/ParallaxSurfaceAction.swift` | port | the App Group queue of actions run in the extension |
| `crates/prism-apple-build/apple/Bridge/PrismBridge.swift` (Live Activities), `Bridge/PrismPush.swift` (Live Activity push tokens) | `d8dad48` | `plugins/live-activities/apple/app/ParallaxLiveActivities.swift` | port | notifications, widgets, background tasks, tvOS and visionOS stubs |
| `crates/prism-core/src/surfaces.rs` (`SNode::write_json` keys, `ActivityContent`, `payload_size`) | `d8dad48` | `plugins/live-activities/src/surface.rs`, `src/lib.rs` | port (keys) | snapshotting GPUI elements (→ our own part tree), drawings, gradients, typography beyond size, weight and tabular digits, fitting by rounding drawings |
| `crates/prism-apple-build/src/lib.rs` (`BridgeFeatures::swift_flags`, the widget-extension build) | `d8dad48` | `crates/cli/src/plugin.rs` (`swift_conditions`), `crates/cli/src/ios_extensions.rs` | pattern | clang runtime and deployment-target clamping (our link goes through the clang driver; `min_ios` sets the target) |

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
