# parallax-long-running-tasks

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A job the person started (an export, an upload) that goes on when the app is closed, with its progress shown by the OS.

```rust
use parallax_long_running_tasks::{LongRunningTask, finish, on_stop, set_progress, start};

on_stop(cx, |id, cx| cancel_export(id, cx))?;                                  // once, at launch
start(&LongRunningTask::new("export", "Exporting"), window, cx).detach_and_log_err(cx);   // from the person's tap
set_progress("export", 0.4, Some("40 of 100 pages"), cx).detach_and_log_err(cx);
finish("export", true, cx).detach_and_log_err(cx);
```

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_DATA_SYNC`, `POST_NOTIFICATIONS`, and **Google Play asks for a reason** for the `dataSync` service type in the Console; iPhone: list `<bundle id>.longrunning.*` in `BGTaskSchedulerPermittedIdentifiers` |
| Libraries | `BackgroundTasks` (iOS 26's `BGContinuedProcessingTask`); none on Android |
| Native code | Apple: `LongRunning.swift` (ported from workmanager), Android: `LongRunning.java` (follows expo-location's foreground service), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable`: the Mac, Windows, Linux, the web and iPhones before iOS 26 |

## Compatibility

| parallax-long-running-tasks | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
