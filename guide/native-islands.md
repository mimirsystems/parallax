# Native islands: Parallax in an app you already have

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** you have a Swift or Kotlin app and want one Parallax view on one of its pages. Build your Parallax crate
as a library, add it to the app, and write `ParallaxNativeIsland("name")` like any other SwiftUI or Compose view.

## The story

Nobody rewrites a working app to try a new toolkit, and nobody should have to. You have customers, a release on
Thursday, and one screen everyone agrees is painful because it is built twice, once in Swift and once in Kotlin.

So start with that screen. Build it once, in Parallax, and let the app you have show it. The navigation bar, the tabs
and the rows around it stay exactly as they are. If it works out, make a second one. If it doesn't, delete one line.

Each view is an *island*: a small Parallax world of its own in a native page. The page tells it things, it tells the
page things, and both scroll as one. The people using your app see one app.

(Going the other way, a Swift view inside a Parallax app, is an [inlay](inlays.md).
[Which way round?](which-way-round.md) has the two side by side.)

## 1. The Parallax side

An ordinary library crate with a table of names. `crate-type = ["cdylib", "rlib"]` in its Cargo.toml.

```rust
use parallax::{native_island::{NativeIsland, NativeIslandMessage}, prelude::*};

parallax::native_islands!({ "counter" => Counter::new });

struct Counter { island: NativeIsland, count: i64 }

impl Counter {
    fn new(island: NativeIsland, _: &mut Window, cx: &mut Context<Self>) -> Self {
        island.on_message_from_host(cx, |this, message: &NativeIslandMessage, cx| {   // the page speaks
            if message.name == "reset" { this.count = 0; cx.notify(); }
        });
        Self { count: island.arguments_json().parse().unwrap_or(0), island }   // what the page passed
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        self.count += 1;
        self.island.send_message_to_host("count", &self.count.to_string());   // the island speaks
        cx.notify();
    }
}
```

`Counter` draws itself with `Render`, like any Parallax view.

## 2. Build the library

| | Command | You get |
|---|---|---|
| iOS 17 | `cargo parallax build ios --native-islands-package` | a Swift package in `target/parallax/ios-native-islands/<crate>/` |
| Android 9 (API 28) | `cargo parallax build android --native-islands-package` | a Maven repository in `target/parallax/android-native-islands/<crate>/repo` |

In Xcode: File, Add Package Dependencies, Add Local. In Gradle: the repository in `settings.gradle`, then
`implementation '<app.id>:<crate>:<version>'`. Add `--release` for the one you ship.

## 3. The app's side

```swift
import ParallaxNativeIslands

ParallaxNativeIsland("counter", argumentsJSON: "3", messageSender: sender,
                     onMessageFromIsland: { name, value in counted = value }) {
  ProgressView()                     // shows until the island has drawn
}
.frame(height: 160)                  // an island has no size of its own

Button("Reset") { sender.sendMessageToIsland("reset") }   // a ParallaxNativeIslandMessageSender your page keeps
```

```kotlin
ParallaxNativeIsland(
    name = "counter",
    modifier = Modifier.fillMaxWidth().height(160.dp),
    argumentsJson = "3",
    messageSender = sender,          // remember { ParallaxNativeIslandMessageSender() }
    onMessageFromIsland = { name, value -> counted = value },
) { CircularProgressIndicator() }
```

In UIKit and in Android's Views it is `ParallaxNativeIslandView`. An Android host also sets three lines in its manifest
([which](../docs/native-islands-android.md)).

## Good to know

- **Islands are cheap to have and rest when unseen.** One near the screen is live, one out of sight draws nothing, and
  past eight open ones the longest unseen gives its window back and keeps its state.
- **A lazy list throws away what scrolls far off**, islands too. Keep what matters in the page and pass it back in as
  arguments.
- **New arguments make a new island.** For news while it lives, send a message.
- **A drag over an island scrolls the page**; taps are the island's. For a map or a list inside, pass
  `pointerInput: .islandOnly`.
- **One Parallax library per app.** Put all your islands in it.
- macOS can't do this yet ([why](../docs/native-islands-macos.md)). For a website, see [web islands](islands.md).

Reference: [native islands](../docs/native-islands.md), [iOS](../docs/native-islands-ios.md),
[Android](../docs/native-islands-android.md). Working apps: [examples/native-islands](../examples/native-islands/).

Next: [Web islands](islands.md). Up: [Which way round?](which-way-round.md).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
