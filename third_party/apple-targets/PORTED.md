# Ported from apple-targets

apple-targets ([EvanBacon/expo-apple-targets](https://github.com/EvanBacon/expo-apple-targets)) is MIT (see `LICENSE`
here). It writes iOS extension targets into an Xcode project; cargo parallax takes its table of extension kinds and
their build settings for the targets plugins declare ([ios-extensions.md](../../docs/ios-extensions.md)). Pinned
commit: `8aa4c95`.

| apple-targets path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `packages/apple-targets/src/target.ts` (`TARGET_REGISTRY`, `getTargetInfoPlistForType`) | `8aa4c95` | `crates/cli/src/ios_extensions.rs` (`KINDS`, `files`) | port (TypeScript → Rust) | every kind but widget, notification service, notification content and share; frameworks per kind (Swift links them itself); App Clips, watch apps and Safari extensions; the asset-catalog and colour keys |
| `packages/apple-targets/src/configuration-list.ts` (`createDefaultConfigurationList`) | `8aa4c95` | `crates/cli/src/ios_extensions.rs` (`project_vars`) | port | per-kind deployment targets (→ the app's `min_ios`), `GENERATE_INFOPLIST_FILE`, asset catalog and accent colour settings, `MARKETING_VERSION` (→ the app's versions through Debug.xcconfig and Release.xcconfig). Writing the pbxproj objects themselves is ours (apple-targets uses the `xcode` npm package) |
| `apps/widget-demo/targets/widget/WidgetControl.swift` | `see header` | `plugins/os-surfaces/apple/extension/ParallaxControls.swift` | pattern | the demo's intent and icon; ours runs an `AppAction` through the surface button's intent |

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
