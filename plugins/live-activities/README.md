# parallax-live-activities

Live Activities for Parallax apps: what the app is doing right now, on the iPhone's lock screen and in its Dynamic
Island, drawn by the OS while the app is closed. Each region is a small tree of our own parts, described in Rust and
drawn by [parallax-os-surfaces](../os-surfaces/README.md)' renderer extension; the app writes no Swift.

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

- Parts and buttons are parallax-os-surfaces' (re-exported here): `column`, `row`, `text`, `symbol`, `timer`,
  `progress`, `image`; `.button(AppAction)` runs in the app without opening it and reaches `on_app_opened` as
  `AppOpened { by: Widget, page: <the action's name> }`; presses before `init` wait for it. Content over ActivityKit's
  4 KB is `Error::TooLarge`.
- `start`, `update` and `end` from the app; with `push_updates` the activity's push token reaches `init`'s handler,
  and from iOS 17.2 a push-to-start token too, so the app's server can start, update and end activities.
- `running()` lists the live activities with their ids and kinds, so an app that was killed and relaunched can update or
  end the ones it started (and the ones a push started): iOS reads `Activity<…>.activities` and adopts each one the
  app does not hold. Android reads `NotificationManager.getActiveNotifications()` for the plugin's ongoing notifications, whose id and kind are kept in their extras, and `init` starts new ids past the highest found. Call it after `init`, on the main thread. The rest answer `Error::NotAvailable`.
- The crate declares `NSSupportsLiveActivities`; the renderer, an iPhone extension (`ParallaxSurfaces`,
  [ios-extensions.md](../../docs/ios-extensions.md)), comes with parallax-os-surfaces.
- Android: an activity is an ongoing notification drawing `lock_screen` (parallax-os-surfaces' RemoteViews renderer;
  an SF Symbol shows as a dot), titled `summary`. With a `progress_track` it is instead an Android 16 Live Update,
  promoted to the status bar and lock screen (`Error::NotAvailable` below Android 16). Buttons broadcast to the app,
  which starts without a window; calls work with no Activity shown. Needs the notification permission, which the app asks for.
- Elsewhere every call answers `Error::NotAvailable`.

Credits: the Swift (apple/), the Java (android/) and the ActivityKit JSON keys are ported from [Prism](https://github.com/0xtlt/prismsdk)
(MIT, LICENSE-PRISM); the progress track from [flutter_local_notifications](https://github.com/MaikuB/flutter_local_notifications)
(BSD-3-Clause, LICENSE-FLUTTER-LOCAL-NOTIFICATIONS); see [third_party/prism](../../third_party/prism/PORTED.md).
