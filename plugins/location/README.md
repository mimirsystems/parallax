# parallax-location

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Where the device is: once, or as it moves while the app is open.

```rust
use parallax_location::{Accuracy, ask_permission, current, watch};

ask_permission(Accuracy::Precise, window, cx);                        // Task<Result<PermissionAnswer, Error>>
current(Accuracy::Precise, cx);                                       // Task<Result<Location, Error>>
watch(Accuracy::Precise, cx, |fix, _cx| println!("{fix:?}"))?;        // until `stop(cx)`
```

Ask where the app is about to need it. A `Blocked` answer is the OS's "no, and I will not ask again":
`parallax_permissions::open_settings` is the way back. When the app is closed, `parallax-background-location` follows the person.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `ACCESS_COARSE_LOCATION`, `ACCESS_FINE_LOCATION`; iPhone: you set `NSLocationWhenInUseUsageDescription` (the build fails naming it if missing); Mac: the Location entitlement |
| Libraries | `CoreLocation`; Windows: WinRT `Geolocator` (the `windows` crate); Linux: `ashpd`'s location portal |
| Native code | Apple: `Location.swift`, Android: `Location.java` (both follow robius-location), compiled by `cargo parallax` |
| Other targets | the web answers `Error::NotAvailable` |

## Compatibility

| parallax-location | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
