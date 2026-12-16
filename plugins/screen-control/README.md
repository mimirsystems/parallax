# parallax-screen-control

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Lock the rotation, hide the window from screenshots, keep the screen on.

```rust
use parallax_screen_control::{Orientation, hide_from_capture, keep_screen_on, lock_orientation};

lock_orientation(Orientation::Portrait, window, cx).detach_and_log_err(cx);
hide_from_capture(true, window, cx).detach_and_log_err(cx);   // Task<Result<(), Error>>
```

| | Android | iPhone | Mac | Windows |
|---|---|---|---|---|
| `lock_orientation` | yes | no | no | no |
| `hide_from_capture` | yes | no | yes | yes |
| `keep_screen_on` | yes | yes | no | no |

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Native code | Apple: `ScreenControl.swift`, Android: `ScreenControl.java` (both after Expo), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` |

## Compatibility

| parallax-screen-control | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
