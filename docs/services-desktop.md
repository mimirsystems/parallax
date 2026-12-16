# Desktop services

The 0.10 crates only the three desktops have: tray icon, app lifecycle, updater, global shortcuts and media keys. Each is a plugin on the facade ([plugins.md](plugins.md)), and the plan for the set is the 0.10 crate table. Every function answers `Task<Result<_, Error>>` with the crate's own `Error`; where a target has no such thing the crate still compiles and answers `Error::NotAvailable`, never a panic. Events arrive on the main thread. Each README lists what its crate adds to an app.

## Tray icon

[parallax-tray-icon](../plugins/tray-icon/): `show_tray_icon(config, on_event, cx)` puts an icon and a menu in the tray and keeps it while the returned `Tray` lives; one at a time. [tray-icon](https://github.com/tauri-apps/tray-icon) does the work (a dependency, no port): the OS on Windows and macOS, the StatusNotifier D-Bus service (`ksni`, no GTK) on Linux. The menu is plain items for now; `AppAction` replaces them when it lands. `popup_bounds_beside` places a small window next to the icon from the click's `icon` rectangle (device pixels; Linux gives none). Staying open with no window is GPUI's default.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
