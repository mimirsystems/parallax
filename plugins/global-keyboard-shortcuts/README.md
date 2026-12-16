# parallax-global-keyboard-shortcuts

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Keyboard shortcuts that work while another app is in front, on Windows, macOS and Linux. Built on
[global-hotkey](https://github.com/tauri-apps/global-hotkey) (a dependency; Apache-2.0 OR MIT), and on Wayland on the
desktop portal's GlobalShortcuts through [ashpd](https://github.com/bilelmoussaoui/ashpd).

```rust
use parallax_global_keyboard_shortcuts::register_global_shortcut;

let task = register_global_shortcut("CmdOrCtrl+Shift+K", "Open quick capture", |cx| show_capture(cx), cx);
// Keep the GlobalShortcut it answers with, in your app's state. Dropping it lets the shortcut go.
```

Phones and browsers answer `Error::NotAvailable`.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none on Windows and macOS (a Mac does not ask: Carbon hotkeys need no Accessibility permission) |
| Libraries | global-hotkey (`x11rb` on Linux, no system libraries); ashpd and zbus on Linux |
| X11 | the key is grabbed for the app |
| Wayland | no app may grab keys: the compositor asks the person the first time, and may bind another key than the one asked for. The shortcut stays bound until the app ends; dropping it only stops the callback. GNOME 48 and KDE have the portal; wlroots compositors may not (`Error::Failed`) |
| Taken | a key another app already holds is `Error::TakenByAnotherApp` |

## Compatibility

| parallax-global-keyboard-shortcuts | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
