# Phone services: working while the app is closed

The 0.10 crates that run work or follow the person when the app is not in front. Each is a plugin on the facade
([plugins.md](plugins.md)); every function answers `Task<Result<_, Error>>` with the crate's own `Error`, and a target without the
thing answers `Error::NotAvailable`. The OS starts the app's Rust side with no window
([run-without-a-window.md](run-without-a-window.md)); what opens the app arrives through [`on_app_opened`](app-opened.md).
Reaching people: [services-phone.md](services-phone.md). Others: [services-every-app.md](services-every-app.md).

Each crate asks for its own permission and depends only on the services it may (`scripts/check-service-arrows.sh`): background
location on location on permissions.

## Background tasks

[parallax-background-tasks](../plugins/background-tasks/): `schedule(&BackgroundTask::refresh("sync").every(..))` (or `overnight`, with `needs_network`
and `needs_power`), `cancel` and `on_run(cx, |id, cx| -> Task<bool>)`: the OS starts the app with no window
([run-without-a-window.md](run-without-a-window.md)), the handler's task is the work, `true` ends it well and `false` asks the OS to try
again. If the OS runs out of time first, the task is dropped. Call `on_run` and `schedule` in `launch`.

- iPhone: `BGAppRefreshTaskRequest` and `BGProcessingTaskRequest` ([BackgroundTasks.swift](../plugins/background-tasks/apple/BackgroundTasks.swift),
  after expo-background-task). Apple wants the handlers registered before launching ends, and each identifier
  (`<bundle id>.<task id>`) listed in `BGTaskSchedulerPermittedIdentifiers`; the crate sets `UIBackgroundModes`. Apple decides when,
  and not at all on the simulator.
- Mac: `NSBackgroundActivityScheduler`. Android: `JobScheduler`, a persisted periodic job of at least 15 minutes
  ([BackgroundTasks.java](../plugins/background-tasks/android/java/io/github/xuckless/parallax/background/BackgroundTasks.java), from Prism's `PrismJob`).
- Windows, Linux and the web answer `NotAvailable`. Ledgers: [expo](../third_party/expo/PORTED.md), [prism](../third_party/prism/PORTED.md).

## Long-running tasks

[parallax-long-running-tasks](../plugins/long-running-tasks/): `start(&LongRunningTask::new(id, title), window, cx)` from what the person did,
`set_progress(id, fraction, text)`, `finish(id, ok)` and `on_stop(cx, handler)` for the OS's or the person's stop.

- iPhone (iOS 26): `BGContinuedProcessingTaskRequest` under the wildcard `<bundle id>.longrunning.*`, which the app lists in
  `BGTaskSchedulerPermittedIdentifiers`; the system shows the progress. Submitted from the foreground only. Ported from workmanager.
  Earlier iOS, the Mac and the PCs answer `NotAvailable`.
- Android: a foreground service of type `dataSync` with a progress notification and a Stop action, following expo-location's foreground
  service. Google Play asks for a reason for that type in the Console, which is why this is its own crate.
- Ledgers: [workmanager](../third_party/workmanager/PORTED.md), [expo](../third_party/expo/PORTED.md).

## Location

[parallax-location](../plugins/location/): `ask_permission(accuracy, window, cx)` and `permission` answer a
`parallax_permissions::PermissionAnswer` (`Limited` when the person gave approximate for precise); `current(accuracy, cx)`
answers a `Location` (latitude, longitude, accuracy, altitude, speed, heading, time) and `watch(accuracy, cx, handler)` streams
fixes until `stop(cx)`. Each crate asks for its own permission, so this one asks for the location question only while the app is open.

- iPhone and Mac: `CLLocationManager` ([Location.swift](../plugins/location/apple/Location.swift)); the app sets
  `NSLocationWhenInUseUsageDescription` (the build names it if missing). Android: `LocationManager`, GPS or the network's provider.
- Windows: the WinRT `Geolocator`, ported from robius-location. Linux: the desktop's location portal through `ashpd`
  (its one question comes with the first fix, so `permission` says `NotAsked`). The web answers `NotAvailable`.
- Ledger: [robius](../third_party/robius/PORTED.md).

## Background location

[parallax-background-location](../plugins/background-location/): `ask_permission(window, cx)` (location all the time; ask
`parallax-location` first) and `start(&Options, cx, handler)`, which the app calls in `launch` each time it starts, so the OS can
restart the app (with no window) for a fix and the handler hears it; `stop`. It depends on `parallax-location` for the `Location` type.

- iPhone: `allowsBackgroundLocationUpdates`, with significant-change monitoring so iOS relaunches the app after a move; the app sets the
  two location reasons and the crate sets the `location` background mode. Ported from expo-location's task consumer.
- Android: a foreground service of type `location` with a notification the person sees; Google's Play Console asks for a form and a
  video for `ACCESS_BACKGROUND_LOCATION`, which is why this is its own crate. On Android 11 and later "all the time" is given in the app's settings.
- Ledger: [expo](../third_party/expo/PORTED.md). The Mac, Windows, Linux and the web answer `NotAvailable`.

## App icon

[parallax-app-icon](../plugins/app-icon/): `set_actions(&[AppAction], cx)` (and `clear_actions`) for what a long press offers: an
action runs when picked, with the app started if it was closed, as an `OpenedBy::IconAction` whose page is the action's name.
`set_badge(count, cx)`; `set_progress(Some(fraction) | None, window, cx)`; `listen(cx)` at launch for the iPhone's taps.

- iPhone: `UIApplicationShortcutItem`s ([AppIcon.swift](../plugins/app-icon/apple/AppIcon.swift), ported from Flutter's quick_actions). GPUI owns
  the delegates, which call the shortcut hooks of patch [0224](../patches/0224-apple-app-delegate-hooks.patch), the launching shortcut included. The badge shows only where the person allowed badges to `parallax-notifications`.
- Android: dynamic shortcuts of the framework's `ShortcutManager`; each opens the Activity with a `parallax-icon-action:<name>` link,
  which the facade turns into the `AppOpened` and runs ([app-opened.md](app-opened.md)).
- Mac: GPUI's Dock menu, the Dock badge and a progress bar on the Dock icon. Windows: GPUI's jump list and the taskbar button's
  progress (`ITaskbarList3`). Linux: the badge and progress by the Unity LauncherEntry D-Bus signal ([linux.rs](../plugins/app-icon/src/linux.rs), over zbus), drawn by Ubuntu Dock, Dash to Dock and KDE; the entry is the desktop file the app was launched from, else `<executable>.desktop`. The web answers `NotAvailable`. Ledger: [flutter](../third_party/flutter/PORTED.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
