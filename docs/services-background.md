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

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
