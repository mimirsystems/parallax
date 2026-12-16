# parallax-notifications

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Show a notification now or at a time, with buttons that run your actions and a reply field, and set the number on the app's icon.

```rust
use parallax::AppAction;
use parallax_notifications::{Notification, ask_permission, listen, show};

listen(cx)?;                                                                  // once, at launch
ask_permission(window, cx).detach_and_log_err(cx);                            // Task<Result<PermissionAnswer, Error>>
let draft = Notification::new("draft", "You left a draft").button(AppAction::new(OpenDraft).title("Open"));
show(draft, cx).detach_and_log_err(cx);
```

A tap, a button and a reply come back through `parallax::on_app_opened` (`OpenedBy::Notification`, the id as `page`, a reply's text
as `payload`), also when the app was closed.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `POST_NOTIFICATIONS`, `RECEIVE_BOOT_COMPLETED`; iOS and macOS: the notification question, asked by `ask_permission` |
| Libraries | `UserNotifications`; none on Android |
| Native code | Apple: `Notifications.swift`, Android: `Notifications.kt` (ported from tauri-plugin-notifications), compiled by `cargo parallax` |
| Other targets | Windows, Linux and the Mac show through GPUI's own notifications. Windows keeps a `Notification::at` in its own schedule (shown with the app closed; plain text); Linux and `every` on Windows wait in the app, so they show only while it runs. The web answers `Error::NotAvailable` |
| Not here yet | sounds, attachments, groups |

## Compatibility

| parallax-notifications | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
