# parallax-permissions

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The one answer to "may the app" that every service crate gives, and a way to open the app's settings page.

```rust
use parallax_permissions::{PermissionAnswer, open_settings};

match parallax_notifications::ask_permission(window, cx).await? {
    PermissionAnswer::Allowed | PermissionAnswer::Provisional | PermissionAnswer::Limited => schedule(cx),
    PermissionAnswer::Blocked => open_settings(cx).detach_and_log_err(cx),   // the OS will not ask again
    _ => {}
}
```

This crate asks for nothing. Each service crate asks for its own permission (`parallax-notifications`, `parallax-location`), so an
app carries only the questions it uses, and Apple finds no reason text for something the app never does.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | none |
| Native code | Apple: `Permissions.swift`; Android: `Permissions.java`, which the other service crates also ask through (ported from flutter-permission-handler) |
| Other targets | `open_settings` answers `Error::NotAvailable` on Windows, Linux and the web (no page of the app's own) |

## Compatibility

| parallax-permissions | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
