# parallax-live-activities

Live Activities for Parallax apps: what the app is doing right now, on the iPhone's lock screen and in its Dynamic
Island, drawn by the OS while the app is closed. Each region is a small tree of our own parts, described in Rust and
drawn by this crate's renderer extension; the app writes no Swift.

```rust
use parallax_live_activities::{self as live, ActivityContent, column, row, symbol, text, timer};

live::init(cx, |token, _cx| log::info!("send this to the server: {token:?}"));
let content = ActivityContent {
    lock_screen: Some(row().gap(8.0).padding(16.0)
        .child(symbol("bicycle").font_size(24.0))
        .child(column().child(text("Rider on the way")).child(timer(arrives, "Arrived")))),
    compact_leading: Some(symbol("bicycle")),
    compact_trailing: Some(timer(arrives, "")),
    minimal: Some(symbol("bicycle")),
    summary: "Your order arrives soon".into(),
    ..Default::default()
};
let id = live::start("delivery", &content, false)?;
```

- Parts: `column`, `row`, `text`, `symbol` (an SF Symbol), `timer` (a countdown the OS ticks), `progress`, `image`
  (a file of the app's `app.assets`, read by the extension from the app's bundle, on Android from the APK); any of them
  is a button with `.button(AppAction)`, which runs in the app without opening it, and opens on a URL with
  `.link(url)`. A press reaches `on_app_opened` as `AppOpened { by: Widget, page: <the action's name> }`, then the
  action is dispatched. A closed app starts without a window for it ([run-without-a-window.md](../../docs/run-without-a-window.md));
  presses before `init` wait for it. Their keys are Prism's compact JSON; content over ActivityKit's 4 KB is `Error::TooLarge`.
- `start`, `update` and `end` from the app; with `push_updates` the activity's push token reaches `init`'s handler,
  and from iOS 17.2 a push-to-start token too, so the app's server can start, update and end activities.
- The crate declares its renderer as an iPhone extension (`ParallaxSurfaces`, [ios-extensions.md](../../docs/ios-extensions.md))
  and `NSSupportsLiveActivities`.
- Android: an activity is an ongoing notification drawing `lock_screen` (RemoteViews, android/java/.../Surface.java;
  an SF Symbol shows as a dot), titled `summary`. With a `progress_track` it is instead an Android 16 Live Update,
  promoted to the status bar and lock screen (`Error::NotAvailable` below Android 16). Buttons broadcast to the app,
  which starts without a window. Calls need an Activity of the app alive (`Error::Os` otherwise): a press that comes
  to a closed app is heard once one shows. Needs the notification permission, which the app asks for.
- Elsewhere every call answers `Error::NotAvailable`.

Credits: the Swift (apple/), the Java (android/) and the JSON keys are ported from [Prism](https://github.com/0xtlt/prismsdk)
(MIT, LICENSE-PRISM); the progress track from [flutter_local_notifications](https://github.com/MaikuB/flutter_local_notifications)
(BSD-3-Clause, LICENSE-FLUTTER-LOCAL-NOTIFICATIONS); see [third_party/prism](../../third_party/prism/PORTED.md).
