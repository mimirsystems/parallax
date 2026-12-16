# Desktop services

The 0.10 crates the desktops have: tray icon, app lifecycle, updater, global shortcuts and media keys (which the iPhone has too). Each is a plugin on the facade ([plugins.md](plugins.md)), and the plan for the set is the 0.10 crate table. The arrows between service crates (push on notifications on permissions, and the others) are checked by [check-service-arrows.sh](../scripts/check-service-arrows.sh): a crate is added to an app only for what it does, so none may drag in another that asks for more. Every function answers `Task<Result<_, Error>>` with the crate's own `Error`; where a target has no such thing the crate still compiles and answers `Error::NotAvailable`, never a panic. Events arrive on the main thread. Each README lists what its crate adds to an app.

## Tray icon

[parallax-tray-icon](../plugins/tray-icon/): `show_tray_icon(config, on_event, cx)` puts an icon and a menu in the tray and keeps it while the returned `Tray` lives; one at a time. [tray-icon](https://github.com/tauri-apps/tray-icon) does the work (a dependency, no port): the OS on Windows and macOS, the StatusNotifier D-Bus service (`ksni`, no GTK) on Linux. A menu row is a plain item (`TrayEvent::MenuItemChosen`) or an `AppAction`: choosing that one tells the app it was opened by the tray (`AppOpened` with `OpenedBy::Tray`, the action's name as the page) and dispatches the action. `popup_bounds_beside` places a small window next to the icon from the click's `icon` rectangle (device pixels; Linux gives none). Staying open with no window is GPUI's default.

## App lifecycle

[parallax-desktop-app-lifecycle](../plugins/desktop-app-lifecycle/): `claim_single_instance` (the second copy gets `AnotherCopyIsRunning` and the app quits it; nothing exits by itself), `set_start_at_login` (`auto-launch`, a dependency), `restored_window_bounds` and `remember_window_bounds` (a text file per app), and `register_link_scheme` (the registry, `.desktop` and `xdg-mime`). The first and the last are ported from Tauri's single-instance and deep-link plugins ([ledger](../third_party/tauri/PORTED.md)); a Linux copy talks over a Unix socket, not D-Bus.

## Updater

[parallax-desktop-app-updater](../plugins/desktop-app-updater/): `check_for_update`, `download_update` (progress on the main thread; the minisign signature is checked here) and `install_update`, over [cargo-packager-updater](https://github.com/crabnebula-dev/cargo-packager) (a dependency, blocking calls run on the background pool). Releases and signatures come from `cargo packager`; Windows' installer ends the process.

## Global shortcuts

[parallax-global-keyboard-shortcuts](../plugins/global-keyboard-shortcuts/): `register_global_shortcut("CmdOrCtrl+Shift+K", description, on_pressed, cx)` answers a `GlobalShortcut` that holds the shortcut while it lives. [global-hotkey](https://github.com/tauri-apps/global-hotkey) (a dependency) on Windows, macOS and X11; on Wayland the GlobalShortcuts portal through `ashpd`, where the compositor asks the person and may pick another key. One pump on the main thread calls the callbacks.

## Media keys

[parallax-media-keys](../plugins/media-keys/): `start_media_controls` answers a `MediaControls` with `set_now_playing` and `set_playback`; presses (`MediaKey`) arrive on the main thread. Windows' overlay, the Mac's and iPhone's now-playing and MPRIS all come from the souvlaki dependency (the port that lived in `parallax-inlay-video` is gone; it uses this crate). Android and the web answer `NotAvailable` until their media sessions are written.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
