# parallax-app-icon

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

What the app's icon can do: long-press actions, a badge number, and progress on the taskbar or Dock.

```rust
use parallax::AppAction;
use parallax_app_icon::{listen, set_actions, set_badge, set_progress};

listen(cx)?;                                                                     // once, at launch (iPhone's taps)
set_actions(&[AppAction::new(NewNote).title("New note").icon("plus")], cx).detach_and_log_err(cx);
set_badge(3, cx).detach_and_log_err(cx);
set_progress(Some(0.4), window, cx).detach_and_log_err(cx);                      // None takes it away
```

A chosen action runs its GPUI action, with the app started if it was closed, and arrives as `OpenedBy::IconAction`.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none; the iPhone's icon shows a badge only where the person allowed badges to `parallax-notifications` |
| Libraries | none; Windows: `ITaskbarList3` (the `windows` crate) |
| Native code | Apple: `AppIcon.swift`, Android: `AppIcon.java` (both ported from Flutter's quick_actions), compiled by `cargo parallax` |
| Where | actions: iPhone, Android, the Mac's Dock menu and Windows' jump list (GPUI's); badge: iPhone, Mac; progress: Windows, Mac |
| Other targets | `Error::NotAvailable`: Linux (a launcher badge needs D-Bus, not here yet) and the web |

## Compatibility

| parallax-app-icon | parallax | Rust |
|---|---|---|
| 0.9.x | 0.9.x | 1.100.0 |
