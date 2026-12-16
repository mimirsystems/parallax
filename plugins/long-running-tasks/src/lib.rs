//! Long-running tasks: a job the person started that goes on when the app is closed, with its progress shown by the OS.
//! [`start`] one, [`set_progress`], [`finish`], and hear [`on_stop`] when the OS or the person ends it. iPhone (iOS 26's
//! continued processing) and Android (a foreground service); the others answer [`Error::NotAvailable`]. Per target: README.md.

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

use parallax::gpui::{App, Task, Window};
use serde_json::{Value, json};

pub use error::Error;

/// A job to show: what the OS prints on its progress notification (Android) or its Live Activity (iPhone).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LongRunningTask {
    /// Names it: one job per id.
    pub id: String,
    /// The headline.
    pub title: String,
    /// The line under it.
    pub text: String,
}

impl LongRunningTask {
    /// A job with a headline.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            text: String::new(),
        }
    }

    /// The line under the headline.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }
}

/// Starts `task`: the OS keeps the app running for it and shows its progress. Call it from what the person did (a tap on
/// "Export"): iOS accepts it only from the foreground, and Android only from the foreground or a person's tap. iPhone needs
/// iOS 26; earlier ones answer [`Error::NotAvailable`].
pub fn start(task: &LongRunningTask, window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    let argument = json!({ "id": task.id, "title": task.title, "text": task.text }).to_string();
    let done = bridge::call("start", Some(argument), Some(window), cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Tells the OS how far `id` is, from 0 to 1, and optionally the new line under the headline.
pub fn set_progress(
    id: &str,
    fraction: f32,
    text: Option<&str>,
    cx: &mut App,
) -> Task<Result<(), Error>> {
    // NaN (done/total with total 0) would serialize as null: report no progress instead.
    let fraction = if fraction.is_nan() {
        0.
    } else {
        fraction.clamp(0., 1.)
    };
    let argument = json!({ "id": id, "fraction": fraction, "text": text }).to_string();
    let done = bridge::call("progress", Some(argument), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Ends `id`: `ok` false tells the OS it failed.
pub fn finish(id: &str, ok: bool, cx: &mut App) -> Task<Result<(), Error>> {
    let argument = json!({ "id": id, "ok": ok }).to_string();
    let done = bridge::call("finish", Some(argument), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Hears the OS or the person end a job (the "stop" on its notification, or its time ran out): `handler` gets the id and
/// should stop the work. Call it once at launch, with or without a window.
pub fn on_stop(
    cx: &mut App,
    mut handler: impl FnMut(&str, &mut App) + 'static,
) -> Result<(), Error> {
    events::listen(None, cx, move |name, json, cx| {
        if name != "stop" {
            return;
        }
        if let Some(id) = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|value| value.get("id")?.as_str().map(str::to_owned))
        {
            handler(&id, cx);
        }
    })
}
