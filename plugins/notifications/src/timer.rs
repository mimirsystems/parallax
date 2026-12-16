//! Windows and Linux: a notification for later that waits in the app. It is shown only while the app runs; Windows keeps a
//! `When::At` for itself (windows.rs), so only `When::Every` waits here on Windows.

use std::collections::HashMap;
use std::time::SystemTime;

use parallax::gpui::{App, Global, SharedString, Task};

use crate::{Notification, When, show_now};

/// The waiting notifications by id; dropping a task is cancelling it.
#[derive(Default)]
struct Timers(HashMap<SharedString, Task<()>>);

impl Global for Timers {}

/// Shows `notification` after its wait, and then every interval if it has one. Another with the same id replaces it.
pub(crate) fn start(notification: Notification, cx: &mut App) {
    let (first, every) = match notification.when {
        When::At(time) => (
            time.duration_since(SystemTime::now()).unwrap_or_default(),
            None,
        ),
        When::Every(interval) => (interval, Some(interval)),
        When::Now => return,
    };
    let id = notification.id.clone();
    let task = cx.spawn(async move |cx| {
        let mut wait = first;
        loop {
            cx.background_executor().timer(wait).await;
            cx.update(|cx| show_now(&notification, cx));
            let Some(interval) = every else { break };
            wait = interval;
        }
    });
    cx.default_global::<Timers>().0.insert(id, task);
}

/// Stops the waiting notification `id`, if there is one.
pub(crate) fn stop(id: &str, cx: &mut App) {
    cx.default_global::<Timers>().0.remove(id);
}
