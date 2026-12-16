# Phone services: reaching people

The 0.10 crates that reach the person when the app is not in front. Each is a plugin on the
facade ([plugins.md](plugins.md)); every function answers `Task<Result<_, Error>>` with the crate's own `Error`, and a target
without the thing answers `Error::NotAvailable`. What opens the app (a tapped notification, an icon action) arrives through
[`on_app_opened`](app-opened.md); work that wakes the app with no window is [run-without-a-window.md](run-without-a-window.md).
Working while closed: [services-background.md](services-background.md). Others: [services-every-app.md](services-every-app.md), [services-accounts.md](services-accounts.md),
[services-desktop.md](services-desktop.md).

Each crate asks for its own permission and depends only on the services it may (`scripts/check-service-arrows.sh`): push on
notifications on permissions.

## Permissions

[parallax-permissions](../plugins/permissions/): `PermissionAnswer` (`NotAsked`, `Allowed`, `Provisional`, `Limited`, `Refused`,
`Restricted`, `Blocked`; `may_use` is true for `Allowed`, `Provisional` and `Limited`) is the one answer every service crate gives when it asks, and
`open_settings` opens the app's page in the OS's settings, where a `Blocked` is undone. It asks for nothing itself: no
permission's code is here (Apple looks at what an app contains), so notifications and location each ask for their own. On
Android its `Permissions.java` is the helper they ask through, with permission_handler's rule for telling `Refused` from
`Blocked` (the OS does not say; one earlier refusal and no dialog means blocked). Ported from
permission_handler ([ledger](../third_party/permission-handler/PORTED.md)). Windows, Linux and the web answer `NotAvailable`.

## Notifications

[parallax-notifications](../plugins/notifications/): `Notification::new(id, title)` with `body`, `at`, `every`, `button(AppAction)` and
`reply(label)`; `show`, `cancel`, `permission`, `ask_permission` (answers `parallax_permissions::PermissionAnswer`), `set_badge` and
`listen`, which the app calls once at launch (with or without a window) so that a tap, a button or a reply is heard. A tap is an
`AppOpened` by `OpenedBy::Notification` with the notification's id as `page`; a reply's text is the `payload`; a button also
dispatches its action (found by `cx.build_action(name)`).

- Windows, Linux and the Mac: GPUI's `show_system_notification` for what is for now. Windows hands `at` to the OS as a
  `ScheduledToastNotification` ([windows.rs](../plugins/notifications/src/windows.rs)), which shows even after the app
  closed (plain text: no buttons, a tap starts the app). Linux, and `every` on Windows, wait in the app
  ([timer.rs](../plugins/notifications/src/timer.rs)): shown only while the app runs. The Mac's buttons on a scheduled
  one are not here.
- iPhone: `UNUserNotificationCenter` ([Notifications.swift](../plugins/notifications/apple/Notifications.swift)): time-interval triggers,
  categories for buttons, a text-input action for a reply, the badge. Follows GPUI's `system_notifications.rs` and tauri-plugin-notifications.
- Android: Notification.Builder, channels, an alarm for `at` and `every`, buttons as broadcasts (they run with no window,
  [run-without-a-window.md](run-without-a-window.md)). A tap opens the Activity with a `parallax-notification:<id>` link
  ([app-opened.md](app-opened.md)). Scheduled ones are kept in SharedPreferences and scheduled again after a restart (`LocalNotificationRestoreReceiver`, as in the Tauri plugin; one missed while the device was off shows 15 seconds after it starts). No badge number (`NotAvailable`).
- The web answers `NotAvailable`. Ledger: [tauri-notifications](../third_party/tauri-notifications/PORTED.md).

## Push notifications

[parallax-push-notifications](../plugins/push-notifications/): `register(Option<Firebase>, window, cx)` answers the device's `PushSubscription` (service and token; the
token prints hidden), `unregister`, and `listen` (once at launch, with or without a window) tells each `PushEvent`: a new `Token`, a
`Message` (title, body, link, `silent`, data) and `Failed`. It depends on `parallax-notifications`, so a tapped push is an `AppOpened`
by `OpenedBy::Notification`, and `register` asks the person to allow notifications first (a refusal still registers: a silent push needs
no yes).

- iPhone and Mac: APNs. GPUI's app delegate calls the three callbacks through hooks the backend registers for
  (patch [0224](../patches/0224-apple-app-delegate-hooks.patch)), where tauri-plugin-notifications swizzles. The iPhone gets `UIBackgroundModes: remote-notification` and the `aps-environment` entitlement from
  the crate; the Mac's entitlement is the app's.
- Android: Firebase (`firebase-messaging` 26.0.3), started from the four ids of `google-services.json`: `[android.firebase]` in `parallax.toml`
  ([cli-android.md](cli-android.md)) puts them in the manifest, or the app gives them to `Firebase::new`, which keeps them on the device. Either way a message can start the
  app before Rust ran; no Google Gradle plugin. Without them UnifiedPush (ported from Prism) is used when a distributor app is installed;
  its endpoint is the token. Pushes start the app with no window ([run-without-a-window.md](run-without-a-window.md)).
- A tap on a notification Firebase drew itself while the app was closed arrives as `AppOpened { by: Notification }`: `page` is the message's `link`
  data key, else its id; `payload` its data as a JSON object (`FirebaseTapReader`, [app-opened.md](app-opened.md)).
- Windows: WNS, through the Windows App SDK's `PushNotificationManager` ([windows.rs](../plugins/push-notifications/src/windows.rs)); the channel's URI is the token (`PushService::Wns`) and a raw notification is a `Message`, read from Prism's payload shape. The app is an MSIX with the Windows App Runtime as a package dependency (`[windows] wns_app_id` and `wns_remote_id`, [publishing.md](publishing.md)); the manifest's COM server starts a closed app for a push, `started_by_push()` tells it to open no window ([run-without-a-window.md](run-without-a-window.md)), and a channel renews itself a day before its 30 days end. Not run on a PC yet.
- The web: Web Push. `register_web_push(vapid_public_key, worker_url, cx)`, from a click, starts the service worker the app serves (`WEB_PUSH_WORKER`, ported from Prism's `sw.js`) and subscribes; the token (`PushService::WebPush`) is the subscription as JSON. The worker shows a push as a notification while no page is visible and tells open pages, which `listen` hears.
- Sending: [parallax-push-sender](../plugins/push-sender/) is the server side, a library with no GPUI in it (APNs token JWT over HTTP/2, FCM v1, Web
  Push with VAPID, WNS, UnifiedPush). One `Push` (title, subtitle, body, link, data, silent, badge) becomes each service's body with the
  keys this crate reads, so a tap opens `link` everywhere. A `Subscription` is the JSON the app got from `PushSubscription`. A
  `Gone` answer means delete the subscription. Keys come from the caller and are never logged or shown in `Debug`.
- Linux answers `NotAvailable`; Ledgers:
  [tauri-notifications](../third_party/tauri-notifications/PORTED.md), [prism](../third_party/prism/PORTED.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
