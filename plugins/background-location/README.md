# parallax-background-location

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Follow the person when the app is closed.

```rust
use parallax_background_location::{Options, ask_permission, start};

ask_permission(window, cx).detach_and_log_err(cx);                  // after parallax_location::ask_permission
start(&Options::default().notification("Tracking your run", "Tap to open"), cx, |fix, _cx| save(fix))?;   // in `launch`, every time
```

Add this crate only for an app that needs it: **Google reviews every app that declares `ACCESS_BACKGROUND_LOCATION`** (a form and a video in
the Play Console), and Apple asks why the app wants `location` as a background mode. An app that shows "near me" needs only
`parallax-location`.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, and a notification the person sees while it follows; iPhone: `UIBackgroundModes` `location`, and you set `NSLocationAlwaysAndWhenInUseUsageDescription` and `NSLocationWhenInUseUsageDescription` |
| Libraries | `CoreLocation`; none on Android (framework `LocationManager`) |
| Native code | Apple: `BackgroundLocation.swift`, Android: `BackgroundLocation.java` (both ported from expo-location's task consumers), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` on the Mac, Windows, Linux and the web |

## Compatibility

| parallax-background-location | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
