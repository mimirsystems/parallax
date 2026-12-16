# parallax-tray-icon

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A tray icon in a Parallax app: the menu bar on a Mac, the notification area on Windows and Linux. An icon, a menu, and a
small window beside it. Built on [tray-icon](https://github.com/tauri-apps/tray-icon) (Tauri's, MIT OR Apache-2.0; no
Tauri code comes with it).

```rust
use parallax_tray_icon::{TrayConfig, TrayEvent, TrayMenuItem, show_tray_icon};

let tray = show_tray_icon(
    TrayConfig {
        image,                       // RGBA pixels; `is_template` for a Mac's menu bar
        tooltip: Some("Notes".into()),
        menu: vec![TrayMenuItem::item("new", "New note"), TrayMenuItem::Separator, TrayMenuItem::item("quit", "Quit")],
    },
    |event, cx| match event {
        TrayEvent::MenuItemChosen { id } if id == "quit" => cx.quit(),
        TrayEvent::Clicked { icon: Some(icon), .. } => { /* parallax_tray_icon::popup_bounds_beside(icon, scale, size, cx) */ }
        _ => {}
    },
    cx,
);
```

A row made with `TrayMenuItem::action(AppAction::new(NewNote).title("New note"))` is the same action shown in other places: choosing it
delivers `AppOpened` (`OpenedBy::Tray`, page = the action's name) to `on_app_opened` and dispatches the action.

Keep the `Tray` you get from the task: dropping it removes the icon. Events arrive on the main thread.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | tray-icon; on Linux `ksni` (the StatusNotifier D-Bus service), no GTK |
| Mac | an icon in the menu bar; give a template image (`is_template`) so it follows light and dark |
| Linux | the desktop must show StatusNotifier icons: KDE, Xfce and others do; GNOME needs its AppIndicator extension. No click position (`icon` is `None`), no right click event |
| Windows | the icon may sit in the overflow area until the person drags it out |
| Phones, the web | every call answers `Error::NotAvailable` |

Staying open with no window is GPUI's default: closing the last window does not quit unless the app says `cx.quit()`.

## Compatibility

| parallax-tray-icon | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
