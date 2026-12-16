# Phone services: reaching people, working while closed, ways in

The 0.10 crates that reach the person when the app is not in front, and that wake the app for work. Each is a plugin on the
facade ([plugins.md](plugins.md)); every function answers `Task<Result<_, Error>>` with the crate's own `Error`, and a target
without the thing answers `Error::NotAvailable`. What opens the app (a tapped notification, an icon action) arrives through
[`on_app_opened`](app-opened.md); work that wakes the app with no window is [run-without-a-window.md](run-without-a-window.md).
Others: [services-every-app.md](services-every-app.md), [services-accounts.md](services-accounts.md),
[services-desktop.md](services-desktop.md).

Each crate asks for its own permission and depends only on the services it may (`scripts/check-service-arrows.sh`): push on
notifications on permissions, background location on location on permissions.

## Permissions

[parallax-permissions](../plugins/permissions/): `PermissionAnswer` (`NotAsked`, `Allowed`, `Provisional`, `Limited`, `Refused`,
`Restricted`, `Blocked`; `may_use` is true for `Allowed`, `Provisional` and `Limited`) is the one answer every service crate gives when it asks, and
`open_settings` opens the app's page in the OS's settings, where a `Blocked` is undone. It asks for nothing itself: no
permission's code is here (Apple looks at what an app contains), so notifications and location each ask for their own. On
Android its `Permissions.java` is the helper they ask through, with permission_handler's rule for telling `Refused` from
`Blocked` (the OS does not say; one earlier refusal and no dialog means blocked). Ported from
permission_handler ([ledger](../third_party/permission-handler/PORTED.md)). Windows, Linux and the web answer `NotAvailable`.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
