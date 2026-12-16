# Native islands: Parallax inside an app someone else wrote

A SwiftUI, UIKit, Compose or Views app shows parts of a Parallax app as ordinary views in its own pages. Each part is
an *island*: a GPUI window of its own, all of them in one GPUI app. [Web islands](web-islands.md) are the same idea on
an HTML page. iOS and Android; [macOS not yet](native-islands-macos.md).

| | iOS 17 | Android 9 (API 28) |
|---|---|---|
| For a page | `ParallaxNativeIsland("feed")` in SwiftUI, `ParallaxNativeIslandView` in UIKit | `ParallaxNativeIsland(name = "feed")` in Compose, `ParallaxNativeIslandView` in Views |
| Built by | `cargo parallax build ios --native-islands-package`: a Swift package | `cargo parallax build android --native-islands-package`: a Maven repository with an AAR |
| How it works | [native-islands-ios.md](native-islands-ios.md) | [native-islands-android.md](native-islands-android.md) |

## In the Parallax app

One table, in the `lib.rs` of the app's `cdylib` ([native_island.rs](../crates/parallax/src/native_island.rs)):

```rust
parallax::native_islands!({ "feed" => Feed::new, "counter" => Counter::new });

impl Counter {
    fn new(island: NativeIsland, window: &mut Window, cx: &mut Context<Self>) -> Self { … }
}
```

`native_islands!(launch, { … })` runs `launch` first, once, as any app's does; a theme it sets stays, else the islands
wear the neutral one and follow the OS's light and dark. The same crate can keep its `main` or `android_main!`.

| `NativeIsland` | |
|---|---|
| `name()`, `arguments_json()` | What the host asked for. The arguments are text, JSON by convention, empty for none |
| `send_message_to_host(name, payload_json)` | The host's `onMessageFromIsland` hears it, on a later turn of the main thread |
| `on_message_from_host(cx, \|this, message, cx\| …)` | Hears the host, from its first message on. One listener per island |

Plugins work inside an island, inlays included: their Swift, Java and Kotlin are in the library.

## In the host app

```swift
ParallaxNativeIsland("counter", argumentsJSON: #"{"from": 3}"#, messageSender: sender,
                     onMessageFromIsland: { name, payloadJSON in … }) { ProgressView() }
  .frame(height: 160)
```

The trailing view is the `placeholder`, shown until the island draws. `messageSender` is a
`ParallaxNativeIslandMessageSender` the page keeps: `sender.sendMessageToIsland("reset")`. Compose takes the same names
(`argumentsJson`). Give an island a size, as it has none of its own; new arguments are a new island.

## Who gets the pointer

`pointerInput` is one of the three policies Parallax has for every embedded view:

| | Meant | Not settled yet |
|---|---|---|
| `pageOnly` | The island only shows; taps and drags are the page's | Screen readers and the keyboard can still reach into the island |
| `sharedWithPage`, the default | Taps and presses are the island's; a drag the page can scroll with is the page's | The page takes such a drag even over a list in the island that could scroll. Android: a mouse wheel over the island is always the island's. iOS: a wheel or trackpad scroll goes to whichever scroller UIKit picks |
| `islandOnly` | A touch that starts on the island never scrolls the page: a map, a list | iOS: fingers only, a wheel or trackpad scroll as above |

## Life

One table ([visibility_lifecycle.rs](../crates/parallax/src/visibility_lifecycle.rs)), shared with the
[inlays](inlay.md), with the web islands' rows. The host view reports where it is; Rust decides:

| The island is | It has |
|---|---|
| within 120 px of the visible page | a window: it opens, behind its placeholder, which goes with its first frame |
| out of sight | its window, at rest: no frames |
| out of sight the longest, with more than 8 windows open | no window, its placeholder. The Rust view stays, so the window that opens on the way back shows what it showed |
| closed by the app (`remove_window`) | its placeholder, until it is scrolled away and back |
| gone from the page (SwiftUI or Compose dropped it, `closeIsland()`) | nothing: the Rust view is dropped too |

A Rust view moves into a new window when its island comes back. Parallax's widgets follow; what the app took from the
old window itself (focus and window observers, a `Viewport3d`) it must take again. A lazy list drops what scrolls far
off: keep what must survive in the page (pass it back as arguments), or use a plain `VStack` or `Column`.

## Example

[examples/native-islands](../examples/native-islands/): `counter` (arguments, messages both ways) and `settings` (an
OS switch, an inlay, inside), shown among native rows by two small apps. Build the library there first, then open
[hosts/ios](../examples/native-islands/hosts/ios/) in Xcode or [hosts/android](../examples/native-islands/hosts/android/)
in Android Studio. CI builds both ([inlay-native-code-build.sh](../scripts/inlay-native-code-build.sh)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
