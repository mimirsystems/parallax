//! Background tasks: work the OS runs while the app is closed. [`schedule`] a [`BackgroundTask`] and [`on_run`] to do it; the
//! OS starts the app's Rust side with no window (docs/run-without-a-window.md), calls the handler, and the task ends when the
//! handler's task does. iPhone (`BGTaskScheduler`), Mac (`NSBackgroundActivityScheduler`) and Android (`JobScheduler`); the
//! others answer [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    path = "unsupported.rs"
)]
mod backend;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{App, Task};
use serde_json::{Value, json};

pub use error::Error;

/// How much the OS may be asked for. Apple tells them apart, Android has one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A short run (about 30 seconds on iPhone): refresh what the app shows.
    Refresh,
    /// A long run, when the device is idle, often charging: clean-ups, big syncs.
    Overnight,
}

/// Work to schedule, named so the OS keeps one of each. Built with the methods below.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundTask {
    /// Short name (`sync`). On Apple the OS's identifier is `<bundle id>.<id>`, which the app lists in
    /// `BGTaskSchedulerPermittedIdentifiers`.
    pub id: String,
    /// Short or long.
    pub kind: Kind,
    /// The earliest between runs; the OS may wait longer (Android: at least 15 minutes).
    pub every: Duration,
    /// Run only with a network.
    pub needs_network: bool,
    /// Run only while charging.
    pub needs_power: bool,
}

impl BackgroundTask {
    /// A refresh every 15 minutes at the earliest.
    pub fn refresh(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: Kind::Refresh,
            every: Duration::from_secs(15 * 60),
            needs_network: false,
            needs_power: false,
        }
    }

    /// An overnight job, daily at the earliest.
    pub fn overnight(id: impl Into<String>) -> Self {
        Self {
            kind: Kind::Overnight,
            every: Duration::from_secs(24 * 3600),
            ..Self::refresh(id)
        }
    }

    /// The earliest between runs.
    pub fn every(mut self, every: Duration) -> Self {
        self.every = every;
        self
    }

    /// Run only with a network.
    pub fn needs_network(mut self) -> Self {
        self.needs_network = true;
        self
    }

    /// Run only while charging.
    pub fn needs_power(mut self) -> Self {
        self.needs_power = true;
        self
    }
}

/// Asks the OS to run `task` on its schedule. Scheduling again changes it; the OS keeps one per id. On iPhone call it in
/// the app's launch (before the first window), as Apple wants handlers registered before launching ends.
pub fn schedule(task: &BackgroundTask, cx: &mut App) -> Task<Result<(), Error>> {
    let argument = json!({
        "id": task.id,
        "overnight": task.kind == Kind::Overnight,
        "every": task.every.as_secs(),
        "network": task.needs_network,
        "power": task.needs_power,
    })
    .to_string();
    let done = bridge::call("schedule", Some(argument), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Takes `id` off the OS's schedule.
pub fn cancel(id: &str, cx: &mut App) -> Task<Result<(), Error>> {
    let done = bridge::call("cancel", Some(id.to_owned()), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Does the work when the OS runs a task: `handler` gets the task's id and returns the work as a [`Task`]. When that task
/// ends, `true` tells the OS it went well and `false` that it should try again later. If the OS runs out of time first, the
/// task is dropped (GPUI cancels it). Call it once at launch, with or without a window: the OS may start the app only for this.
pub fn on_run(
    cx: &mut App,
    handler: impl Fn(&str, &mut App) -> Task<bool> + 'static,
) -> Result<(), Error> {
    let running: Rc<RefCell<HashMap<String, Task<()>>>> = Rc::default();
    events::listen(None, cx, move |name, json, cx| {
        let Some(id) = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|value| value.get("id")?.as_str().map(str::to_owned))
        else {
            return;
        };
        match name {
            "run" => {
                let work = handler(&id, cx);
                let finished = id.clone();
                let done = Rc::clone(&running);
                let task = cx.spawn(async move |cx| {
                    let ok = work.await;
                    done.borrow_mut().remove(&finished);
                    // The call's own answer carries nothing to act on.
                    cx.update(|cx| {
                        bridge::call("finished", Some(format!("{finished}\n{ok}")), None, cx)
                            .detach()
                    });
                });
                running.borrow_mut().insert(id, task);
            }
            // The OS's time is up: the work stops, and the OS is told so. A run that already
            // finished took itself off the map and told the OS already: nothing to say twice.
            "expired" => {
                if running.borrow_mut().remove(&id).is_some() {
                    bridge::call("finished", Some(format!("{id}\nfalse")), None, cx).detach();
                }
            }
            _ => {}
        }
    })
}
