# parallax-device-and-network-info

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

What device and OS a Parallax app runs on, the person's languages, and whether the device is online. It asks the person
for nothing.

```rust
use parallax_device_and_network_info::{device_info, network_status};

let info = device_info(cx);          // Task<Result<DeviceInfo, Error>>: os, os_version, manufacturer, model, language(s)
let net = network_status(cx);        // Task<Result<NetworkStatus, Error>>: online, and Wi-Fi, cellular or cable
```

The answer is for now; the crate does not watch. Ask again when it matters (before a sync, when the app comes back).

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `ACCESS_NETWORK_STATE`, a normal permission that is never asked |
| Libraries | Mac and iPhone: `system-configuration`, `objc2-foundation`; Windows: `windows`, `windows-registry`; browsers: `web-sys` |
| Model and maker | not in a browser; Linux reads `/sys/class/dmi` (empty on a phone-like board) |
| Online | Android and Windows: the OS has checked the internet; Mac and iPhone: a route exists; Linux: a link is up; browsers: `navigator.onLine`. A captive portal still says yes |
| Native code | Android: one Java class, `DeviceInfo` (the network rule ported from expo-network) |

## Compatibility

| parallax-device-and-network-info | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
