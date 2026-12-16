# Live Activities and widgets, from Rust

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** a Live Activity on the lock screen, a home-screen widget and a Control Center button are drawn by the OS
while your app is closed. You describe each as a small tree of parts in Rust; Parallax draws it with SwiftUI on the
iPhone and RemoteViews on Android. You write no Swift and no Java.

## The story

These are the one place the OS refuses to run your app's drawing code: a widget is a picture the system keeps and
shows by itself, a timer ticks without you, a button runs when pressed. So they are written as data, a `Surface`: `column`,
`row`, `text`, `symbol`, `timer`, `progress`, `image`. Any part can be a button that runs an `AppAction` in your app
without opening it, or a link that opens it.

The same tree draws a Live Activity ([parallax-live-activities](../plugins/live-activities/README.md)) and a widget
([parallax-home-screen-widgets](../plugins/home-screen-widgets/README.md)); [parallax-os-surfaces](../plugins/os-surfaces/README.md)
holds the parts. Nothing here asks the person for a permission, though Android's Live Activity is a notification.

## A Live Activity

```rust
use parallax_live_activities::{self as live, ActivityContent, column, progress, row, symbol, text, timer};

live::init(cx, |token, cx| say(cx, format!("push token: {token:?}")));
let ends = SystemTime::now() + Duration::from_secs(60);
let content = ActivityContent {
    lock_screen: Some(column().gap(8.0).padding(16.0)
        .child(row().gap(8.0).child(symbol("timer")).child(text("Services demo")).child(timer(ends, "Done")))
        .child(progress(0.4))
        .child(text("Nudge").button(AppAction::new(Nudge).title("Nudge")))),
    compact_leading: Some(symbol("timer")),   // the Dynamic Island
    compact_trailing: Some(timer(ends, "")),
    minimal: Some(symbol("timer")),
    summary: "Services demo, 40% done".into(), // Android's notification title
    ..Default::default()
};
```

`live::start("delivery", &content, false)` answers an `ActivityId` (its last argument is `push_updates`); `update(id, kind, &content)` and `end(id, kind, last, immediately)` take it. With `push_updates` your server
can update it through the push token `init` hands you. The button reaches `on_app_opened` as `AppOpened { by: Widget, page:
<the action's name> }` and then runs.

## A home-screen widget

Declare the kind in `parallax.toml`, give it a drawing function, and reload it when your state changes.

```toml
[[widgets]]
id = "demo"
title = "Services demo"
description = "A counter and a button, drawn from Rust"
ios_families = ["systemSmall", "systemMedium"]
```

```rust
widgets::init(cx);
widgets::register_widget(cx, "demo", |family, at, _| match family {
    WidgetFamily::SystemSmall | WidgetFamily::SystemMedium => Some(
        column().gap(8.0).padding(12.0)
            .child(text(format!("Minute {}", at.duration_since(UNIX_EPOCH).map_or(0, |s| s.as_secs() / 60 % 60))))
            .child(text("Nudge").button(AppAction::new(Nudge).title("Nudge"))),
    ),
    _ => None, // a family it does not draw
});
// Draw now and at the next three minutes; the OS moves between the drawings by itself.
widgets::reload(cx, "demo", &WidgetTimeline { ahead, ..Default::default() })?;
```

`[[controls]]` in the same file make a Control Center button (iOS 18) and a quick-settings tile (Android) that run an
action. `cargo parallax` writes the iPhone extension's widget list and Android's provider for each row; the person adds
the widget from the OS's own gallery.

## Where it works

| | iPhone | Android | Elsewhere |
|---|---|---|---|
| Live Activity | lock screen and Dynamic Island | an ongoing notification; Android 16 Live Update with `progress_track` | `NotAvailable` |
| Widget | home and lock screen families | the `System*` families | `NotAvailable` |
| Control | Control Center (iOS 18) | quick-settings tile | `NotAvailable` |

The whole example, with a log of every `AppOpened`, is [examples/services-demo](../examples/services-demo/src/lib.rs).
The extension and its build: [ios-extensions.md](../docs/ios-extensions.md). Credit: Prism's renderers
([ledger](../third_party/prism/PORTED.md)).

Next: [Ready-made parts](ready-made-parts.md). Up: [Your app, part of the phone and the PC](phone-and-pc.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
