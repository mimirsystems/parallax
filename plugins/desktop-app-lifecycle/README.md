# parallax-desktop-app-lifecycle

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A desktop app's life, on Windows, macOS and Linux: one running copy, start at login, windows where you left them, link
schemes. Every call on another target answers `Error::NotAvailable`.

```rust
use parallax_desktop_app_lifecycle::{claim_single_instance, restored_window_bounds, set_start_at_login, Error};

// First thing at launch: the second copy hands its arguments over, then quits.
let claim = claim_single_instance("com.example.notes", |other, cx| open_link(other.arguments, cx), cx);
cx.spawn(async move |cx| match claim.await {
    Err(Error::AnotherCopyIsRunning) => cx.update(|cx| cx.quit()),
    other => { /* keep the SingleInstance for as long as the app runs */ }
}).detach();

let bounds = restored_window_bounds("com.example.notes", "main")?;   // before opening the window
set_start_at_login("Notes", true, cx);                               // after asking the person
```

`remember_window_bounds` keeps the file current while a window moves. `register_link_scheme` makes the app the handler for
`notes:` links on Windows (the registry) and Linux (a `.desktop` file and `xdg-mime`); a Mac's schemes are `Info.plist`
keys `cargo parallax` writes. A link arrives as an argument of the other launch.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | `auto-launch` (start at login); `windows-registry`, `windows-sys` on Windows; `rust-ini` on Linux |
| Files | `window-bounds.txt` in the person's local data folder, under the app id |
| Start at login | the person's login items change: ask first |
| One copy | a Unix socket (`0600`, in `$XDG_RUNTIME_DIR`) on Linux and macOS, a named mutex and a hidden window on Windows |

Staying open with no window is GPUI's default: closing the last window does not quit unless the app says `cx.quit()`.

## Compatibility

| parallax-desktop-app-lifecycle | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
