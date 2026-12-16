# parallax-home-screen-widgets

Home-screen widgets for Parallax apps: the app's surfaces on the iPhone's home and lock screens and on Android's home
screen, drawn by the OS while the app is closed. Each is a small tree of our own parts, described in Rust and drawn by
[parallax-os-surfaces](../os-surfaces/README.md)' renderers; the app writes no Swift or Java.

```toml
# parallax.toml
[[widgets]]
id = "orders"
title = "Orders"
description = "Your next delivery"
ios_families = ["systemSmall", "systemMedium", "accessoryRectangular"]
android_min_size = [110, 110]   # dp
android_resize = "both"
```

```rust
use parallax_home_screen_widgets::{self as widgets, WidgetFamily, WidgetTimeline, column, text, timer};

widgets::init(cx);
widgets::register_widget(cx, "orders", |family, _at, _cx| match family {
    WidgetFamily::SystemSmall | WidgetFamily::SystemMedium => {
        Some(column().padding(12.0).child(text("Rider on the way")).child(timer(arrives, "Arrived")))
    }
    _ => None,
});
widgets::reload(cx, "orders", &WidgetTimeline::default())?;
```

- Kinds are declared in `parallax.toml` ([cli.md](../../docs/cli.md)). `cargo parallax` writes them into the iPhone
  extension's widget list ([ios-extensions.md](../../docs/ios-extensions.md)) and, on Android, one
  `AppWidgetProvider` subclass per kind with its size and receiver. A kind with no `[[widgets]]` row is never shown.
- `register_widget(cx, id, |family, at, cx| …)` gives a kind its render function: a surface per family, or `None` for
  one it does not draw. `at` is the moment drawn: now, or a moment ahead.
- `reload(cx, id, &timeline)` draws the kind now and at each of `timeline.ahead` (at most `MAX_AHEAD`), writes the
  drawings and has the OS redraw every placed widget of the kind (`WidgetCenter.reloadTimelines`,
  `AppWidgetManager.updateAppWidget`). Call it when the app's state changes; the OS moves between the drawings ahead
  by itself, and a timer ticks by itself. `timeline.reload` is WidgetKit's reload policy.
- Parts and buttons are parallax-os-surfaces': `.button(AppAction)` runs the action in the app without opening it
  and reaches `on_app_opened` as `AppOpened { by: Widget, page: <the action's name> }`. A tap elsewhere opens the app
  on `timeline.link`, by default `parallax-widget:<kind>`, which reaches `on_app_opened` as
  `AppOpened { by: Widget, page: <kind> }`.
- iPhone: the drawings go into the App Group `group.<app id>`, which the app and the extension share; the crate
  declares it, and the App ID needs the App Groups capability. Android draws the `System*` families, picked by the size
  the person gave the widget; the lock screen's families are iPhone only.
- Controls: `[[controls]]` (`id`, `title`, `action` the `AppAction`'s name, `symbol` an SF Symbol, `android_icon` a
  drawable, `opens_app`) are a Control Center button on iOS 18 and a quick-settings tile on Android. A press runs the
  action in the app, without a window unless `opens_app` (then through the Activity's intent alone), and reaches `on_app_opened` as
  `AppOpened { by: Widget, page: <the action's name> }`. Neither is a toggle.
- Elsewhere `reload` answers `Error::NotAvailable`.

Credits: the timeline, the widget view (in parallax-os-surfaces' extension), the Android provider (android/java) and
the build's widget loop are ported from [Prism](https://github.com/0xtlt/prismsdk) (MIT, LICENSE-PRISM); see
[third_party/prism](../../third_party/prism/PORTED.md).
