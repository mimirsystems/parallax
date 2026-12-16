# Which way round? Parallax and native code

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** Parallax and the operating system's own views can live inside each other, in both directions. Want a
real iPhone map in your Parallax app? That is an **inlay**. Want one Parallax screen in your Swift app? That is an
**island**. Want the system's share sheet? That is a **system call**.

## The story

Picture two teams.

The first is starting fresh. They write the whole app in Rust with Parallax, and it goes well until someone says "we
need a map". Nobody should draw a map by hand. Apple has a lovely one, Google has another. They want to take the
system's map and set it *into* their app, like a stone set into a ring. That is an **inlay**.

The second team has a Swift app, five years old, with customers. Nobody is going to let them rewrite it. But they
would love one new screen that also runs on Android. They want a small piece of Parallax floating in a sea of Swift.
That is an **island**.

Same two ingredients, opposite ways round. Almost all confusion comes from mixing the two up, so ask one question
first: **who owns the app?**

## Find your row

| The app is | You want | Use | Page |
|---|---|---|---|
| Parallax | an OS view on the page: map, video, web page, switch, pay button | an **inlay** | [Inlays](inlays.md) |
| Parallax | an OS view we don't ship yet | your own inlay, in Swift and Kotlin | [Make an inlay](make-an-inlay.md) |
| Parallax | the OS to pop something up: alert, menu, file picker, share sheet | **system UI** | [System UI](system.md) |
| Parallax | people to sign in with their face or finger | **passkeys** | [Passkeys](passkeys.md) |
| Parallax | an OS view object your code already made | a raw `NativeView` | [native views](../docs/native-views-guide.md) |
| Parallax | your own GPU scene | a `Viewport3d` | [3D](3d.md) |
| Swift or Kotlin | a Parallax view on one of its pages | a **native island** | [Native islands](native-islands.md) |
| A website | a Parallax view in the page | a **web island** | [Web islands](islands.md) |

## The two directions, side by side

| | Inlay | Island |
|---|---|---|
| Who owns the app | Parallax | Swift, Kotlin or the web page |
| What goes in | an OS view | a Parallax view |
| You write it in | Rust: `Inlay::new("map", MapView::new(camera))` | Swift: `ParallaxNativeIsland("counter") { … }`, Compose the same, HTML: `<parallax-island>` |
| You build it with | `cargo parallax run ios` | `cargo parallax build ios --native-islands-package`, then Xcode |
| Data goes in as | props (`MapView::new(..)`) | arguments: a piece of text, usually JSON |
| News comes out as | events (`.on_camera_moved_by_user(..)`) | messages (`onMessageFromIsland`) |

They nest. An island can have an inlay inside it: a Parallax settings card, in a SwiftUI page, with a real iOS switch
in the card. [examples/native-islands](../examples/native-islands/) does exactly that.

## Mix-ups worth avoiding

- **"I need SwiftUI in my Parallax app, so I need an island."** No: the app is Parallax's, so it is an inlay. An
  inlay's Swift file can be SwiftUI.
- **"An alert is a native view, so I need an inlay."** No: an alert isn't part of your page, the system shows it over
  everything. Call `parallax_system::alert`.
- **"I'll use inlays so the buttons look native."** You can, and they are the real thing. But on Windows, Linux and the
  web Parallax's own control stands in. If you want *one* look everywhere, use our widgets or
  [make your own](make-a-widget.md).

## Where each one runs

| | iOS | Android | macOS | Windows | Linux | Web |
|---|---|---|---|---|---|---|
| Inlays | yes | yes | yes | compiled, not yet run on a real PC | Wayland | yes |
| System UI | yes | yes | yes | yes | yes | yes |
| Passkeys | iOS 17 | API 28 | macOS 12 | Windows 10 1903 | no | yes |
| Native islands | iOS 17 | API 28 | not yet | no | no | [web islands](islands.md) |

What draws each inlay on each system is on [its page](inlays.md).

Next: [Inlays](inlays.md). Up: [Guide home](README.md).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
