# iOS accessibility: how parallax-ios is wired into gpui_platform_ios

GPUI's core builds the AccessKit tree and calls `PlatformWindow::a11y_init`, `a11y_tree_update` and
`a11y_native_views` ([platform.rs](../upstream/gpui/src/platform.rs); the last added by
[patch 0076](../patches/0076-a11y-native-views.patch)). `gpui_platform_ios` may not depend on
`parallax-ios` (patch rule 2), so [patch 0082](../patches/0082-ios-a11y-host.patch) gives it a host to hand them to,
as [0077](../patches/0077-web-a11y-host.patch) does on the web. The adapter itself: [ios-a11y.md](ios-a11y.md).

## The hook (patch 0082, gpui_platform_ios)

- `a11y_host.rs`: `A11yHost` (one per window: `tree_update`, `native_views`, and GPUI's view's
  `is_accessibility_element`, `accessibility_elements`, `hit_test`, `view_did_appear`), `A11yHostWindow` (GPUI's
  view, the text input view, GPUI's `A11yCallbacks`) and `A11yHostFactory`. `IosPlatform::set_a11y_host` installs it.
- `window/a11y.rs`: the window's `WindowA11y` enum, `Off` (no host: UIKit's own answers), `Ready(factory)` until
  `a11y_init`, `Hosted(host)` after. `a11y_init` makes the host and, since GPUI's view joined its window before GPUI
  asked, calls `view_did_appear` at once (VoiceOver already running at launch gets the tree).
- GPUI's view (`GPUIMetalView`) forwards `isAccessibilityElement`, `accessibilityElements`, `accessibilityHitTest:`
  and `didMoveToWindow`; the host is cloned out of its cell first, so nothing is borrowed while it runs: AccessKit's
  events post UIKit notifications, and UIKit may ask the view again at once.
- The host view (GPUI's view's superview, where native views sit beneath it, [rotation.rs](native-view-apple.md))
  gets `accessibilityElements = [GPUI's view]`: native views are read at their placeholder nodes, not twice.

The facade installs Parallax's host: [parallax-platform](../crates/platform/src/lib.rs) builds the iOS platform
itself (`IosPlatform::new()` + `set_a11y_host(parallax_ios::host_factory())`), so `parallax::run` apps get VoiceOver
with no code. The low-level `Adapter`, not `SubclassingAdapter`: gpui_platform_ios defines GPUI's view, so four forwards are the
whole change and no key-value observing hazard (#839) arises.

## The host ([host.rs](../crates/ios/src/host.rs))

`host_factory()` makes one `Adapter` per window on GPUI's view; GPUI's three callbacks become AccessKit's activation,
action and deactivation handlers (as gpui_platform_macos's). An `Adapter::new` error is logged and the window runs without
VoiceOver. Bounds: AccessKit's are GPUI's device pixels; the adapter divides by the view's `contentScaleFactor`, GPUI's
scale factor, and converts to screen space when VoiceOver asks, so `a11y_update_window_bounds` stays a no-op.

## What parallax-ios adds on AccessKit's adapter

Each is listed in [PORTED.md](../third_party/accesskit/PORTED.md) and marked in the code.

| Addition | Source | Where |
|---|---|---|
| Text fields answer `UITextInput` through a surrogate: GPUI's text input view while focused, an inactive stand-in with the value otherwise | Flutter `TextInputSemanticsObject.mm` | [text_input.rs](../crates/ios/src/text_input.rs) |
| A native view's container stands at its placeholder node, in order, and is what hit testing returns there | Flutter `FlutterPlatformViewSemanticsContainer` (`SemanticsObject.mm`) | `Embedded`, `Context::element` / `filter` ([context.rs](../crates/ios/src/context.rs)), `Adapter::hit_test` |
| VoiceOver moving onto an element (`accessibilityScrollToVisible`, `…WithChild:`) or focusing a heading sends `ScrollIntoView` (core 0075) | Flutter `showOnScreen` | [node.rs](../crates/ios/src/node.rs) |
| Radio buttons, sliders, labelled leaves, hit-test misses | Flutter oracle rows | [ios-a11y-oracle.md](ios-a11y-oracle.md) |

Text fields edit through GPUI's own text input view (patches 0028–0038, `UITextInteraction`), so VoiceOver's rotor
and typing reach the same `EntityInputHandler` as the keyboard; `parallax-ext`'s `text_field_a11y` gives the node its
role, value and selection.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
