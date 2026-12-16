# Inlays on iOS and macOS

The Swift side of [inlays](inlay.md), one source for UIKit and AppKit. Generated bases and the contract:
[inlay-generated.md](inlay-generated.md). Where the views go: [native-view-apple.md](native-view-apple.md).

| File | What it holds |
|---|---|
| [host/apple.rs](../plugins/inlay/src/host/apple.rs) | The Rust end. Finds `PLXInlayHost` and each kind's `PLXMake_<kind>` by Objective-C name at run time |
| [Host.swift](../plugins/inlay/apple/Host.swift) | `PLXInlayHost`: the live views by id, the batch's decoder, the measuring instances |
| [Runtime.swift](../plugins/inlay/apple/Runtime.swift) | `InlayObject`, `InlayView`, `InlayFactory`, `SizeLimits`, `ScreenProximity`, and how events leave |
| [Wire.swift](../plugins/inlay/apple/Wire.swift) | `WireReader` and `WireWriter`, byte for byte [value.rs](../plugins/inlay/src/value.rs) |
| [Platform.swift](../plugins/inlay/apple/Platform.swift) | `PlatformView`, `PlatformColor` and the other names both toolkits share |
| [CoreAnimationLayerView.swift](../plugins/inlay/apple/CoreAnimationLayerView.swift) | A view one Core Animation layer fills: a video, a camera preview |
| [PictureForGlass.swift](../plugins/inlay/apple/PictureForGlass.swift) | What Parallax's glass over an inlay refracts: [inlay-apple-glass.md](inlay-apple-glass.md) |
| [SwiftUIInlayView.swift](../plugins/inlay/apple/SwiftUIInlayView.swift) | The host for a kind drawn by SwiftUI (`apple = "swiftui"`) |
| [Glass.swift](../plugins/inlay/apple/Glass.swift), [Material.swift](../plugins/inlay/apple/Material.swift) | `GlassView` and the material table |

The kinds are one file each: [controls](../plugins/inlay-controls/apple/), [chrome](../plugins/inlay-app-bars/apple/),
and web, video, map, camera, PDF and pay ([inlay-media.md](inlay-media.md)).

## How it works

- **Without the Swift, it still links.** `cargo run` on macOS builds no Swift: the class lookups find nothing,
  `supports` is false, and the kinds' Parallax fallbacks draw. `cargo parallax run` compiles `apple/` in.
- **One message per frame.** The batch crosses as a pointer and a length and is borrowed. Bytes that don't decode are
  logged, and the rest of that batch is dropped.
- **Events** go through one C function, from any thread. `sendEvent` takes the view's id and generation as it is called.
- **Measuring** uses one hidden instance per kind, given all the props. It has no route, so nothing it sends arrives.
  Sizes are rounded up to device pixels, so a label is never cut a fraction short.

## Writing a kind

Subclass the generated base, override `view` and the setters, and use these (beyond the contract's members):

| Member | Use |
|---|---|
| `listen(to:_:)` (`for:` on UIKit) | Target and action on a control, released by `willBeDestroyed`. `stopListening(to:)` releases one early |
| `isVisible` | Pass it as `animated:`. A pooled view takes its next inlay's props while out of sight, so only a change the person sees moves |
| `measure` | The default is the intrinsic size within the limits; an axis without one takes what it is offered (a slider's width) |
| `resetForNextInlay` | The default drops focus and highlights: call `super`, then clear what else the kind keeps. `props` stay until the next inlay sends all of its own, right after this |

- Set a control only when it shows something else. The base keeps `props` in step with the events that update them, so
  compare with `props`.
- A range and its value belong in `propsChanged()`, the range first: controls clamp to the range they have. `UIStepper`
  throws when its minimum reaches its maximum, or on a step of 0.
- SwiftUI content is measured like any view. Content that grows later resizes its inlay on the axes in
  `axesSizedByContent` (vertical by default), never back along the axis it was offered.

A kind of yours may be SwiftUI (`apple = "swiftui"` in its spec). Parallax's own are UIKit and AppKit; the host is here
for plugin authors, and gives the body each props change:

```swift
final class ProgressInlay: ProgressInlayBase {        // import SwiftUI, parallax_inlay
  override var body: AnyView { AnyView(ProgressView(props.title, value: props.value)) }
}
```

## Glass

`GlassView(.glass)` is `UIGlassEffect` or `NSGlassEffectView` on iOS 26, macOS 26 and later, and the row's blur before.
To add a material, add its row. On iOS it makes the effect at layout and only where it can be seen: UIKit drops for good
an effect made near opacity 0. So never fade one in.

## What differs from the specs

| Kind | Where | What |
|---|---|---|
| `switch` | macOS | No tint: `NSSwitch` has the person's accent |
| `menu_button` | macOS | Destructive items look like the others |
| `tab_bar` | iOS | A real `UITabBar`. UIKit only minimizes a `UITabBarController`'s bar, so `minimized` leaves the selected tab's icon alone in it, on iOS 26 and later; tapping it sends `selected_item_pressed_again` |
| `tab_bar` | macOS | A segmented control with the tabs role. No `minimized`, no `bottom_inset`; badges follow the title |
| `toolbar` | both | Glass capsules of plain buttons, not `UIToolbar`, which spans the window and would take its touches |
| icons | both | The symbol only; an icon with only an `svg_path` draws nothing |

Measured sizes are kept per props: text size changed in Settings while the app runs shows once the props change or the
app restarts.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
