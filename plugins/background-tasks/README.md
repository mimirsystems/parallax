# parallax-background-tasks

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Work the OS runs while the app is closed: a refresh every so often, an overnight job.

```rust
use std::time::Duration;
use parallax_background_tasks::{BackgroundTask, on_run, schedule};

on_run(cx, |id, cx| cx.spawn(async move |cx| sync(&cx).await.is_ok()))?;     // once, at launch: true = done, false = retry later
schedule(&BackgroundTask::refresh("sync").every(Duration::from_secs(30 * 60)), cx).detach_and_log_err(cx);
```

The OS decides when. It starts the app's Rust side with no window (`launch` runs, your entities and tasks work as always), runs the
handler, and ends the job when the task you return ends. Call both in `launch`: iPhone wants the handler registered before launching ends.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `RECEIVE_BOOT_COMPLETED`; iPhone: `UIBackgroundModes` `fetch` and `processing`, and you list each identifier (`<bundle id>.<task id>`) in `BGTaskSchedulerPermittedIdentifiers` |
| Libraries | `BackgroundTasks`; none on Android (framework `JobScheduler`) |
| Native code | Apple: `BackgroundTasks.swift` (follows expo-background-task), Android: `BackgroundTasks.java` (ported from Prism), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` on Windows, Linux and the web (a timer while the app runs is the app's own) |
| Not here | long jobs the person started (`parallax-long-running-tasks`), start at login (`parallax-desktop-app-lifecycle`) |

## Compatibility

| parallax-background-tasks | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
