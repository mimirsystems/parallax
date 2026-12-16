# parallax-os-surfaces

What [Live Activities](../live-activities/README.md) and [home-screen widgets](../home-screen-widgets/README.md) share: a `Surface`, a small tree of our
own parts described in Rust, which the OS draws outside the app. Apps use it through those crates, which re-export its
parts.

- Parts: `column`, `row`, `text`, `symbol` (an SF Symbol; a dot or its `gl` text on Android), `timer` (a countdown
  the OS ticks), `progress`, `image` (a file of the app's `app.assets`); any of them is a button with
  `.button(AppAction)`, which runs in the app without opening it, and opens on a URL with `.link(url)`. The JSON keys
  are Prism's compact ones.
- Buttons: a press reaches `on_app_opened` as `AppOpened { by: Widget, page: <the action's name> }`, then the action is
  dispatched. A closed app starts without a window for it ([run-without-a-window.md](../../docs/run-without-a-window.md));
  presses before `listen_for_buttons` (which the crates' `init` calls) wait for it. iOS runs the buttons' App Intent
  in the app's process; Android broadcasts to `SurfacePress`.
- It adds the second iPhone program: the `ParallaxSurfaces` widget extension ([ios-extensions.md](../../docs/ios-extensions.md)),
  Swift only, with the SwiftUI renderer, the Live Activity and the home-screen widgets' timeline; cargo parallax
  writes its widget list (`widget_bundle`). On Android the renderer is RemoteViews (android/java/.../Surface.java).
- It asks the person, a store or Apple for nothing: no permission, Info.plist key or entitlement.

Credits: the Swift (apple/), the Java (android/) and the JSON keys are ported from [Prism](https://github.com/0xtlt/prismsdk)
(MIT, LICENSE-PRISM); see [third_party/prism](../../third_party/prism/PORTED.md).
