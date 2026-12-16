//! Background location: keep following the person when the app is closed. [`ask_permission`] for location all the time,
//! then [`start`] with a handler; the OS wakes the app's Rust side with no window (docs/run-without-a-window.md) for fixes.
//! iPhone (background updates and significant-change relaunch) and Android (a foreground service); the others answer
//! [`Error::NotAvailable`]. It is its own crate because Google reviews every app that has it. Per target: README.md.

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
use parallax_location::{Accuracy, Location};
use parallax_permissions::PermissionAnswer;
use serde_json::json;

pub use error::Error;

/// How to follow the person. Built with the methods below.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Options {
    /// How exact.
    pub accuracy: Accuracy,
    /// Tell only after the device moved this many metres.
    pub distance_filter: f64,
    /// Android: the notification the foreground service must show while it follows (the person can see it).
    pub notification_title: String,
    /// Android: its second line.
    pub notification_text: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            accuracy: Accuracy::Precise,
            distance_filter: 10.,
            notification_title: "Using your location".into(),
            notification_text: "Tap to open the app".into(),
        }
    }
}

impl Options {
    /// How exact.
    pub fn accuracy(mut self, accuracy: Accuracy) -> Self {
        self.accuracy = accuracy;
        self
    }

    /// Tell only after the device moved this many metres.
    pub fn distance_filter(mut self, metres: f64) -> Self {
        self.distance_filter = metres;
        self
    }

    /// Android's notification.
    pub fn notification(mut self, title: impl Into<String>, text: impl Into<String>) -> Self {
        self.notification_title = title.into();
        self.notification_text = text.into();
        self
    }
}

fn answer(name: &str, window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    let read = bridge::call(name, None, Some(window), cx);
    cx.spawn(async move |_| {
        let word = read.await?;
        PermissionAnswer::from_word(&word)
            .ok_or_else(|| Error::Failed(format!("the OS answered {word:?}")))
    })
}

/// What the person has said to location all the time, without asking.
pub fn permission(window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    answer("permission", window, cx)
}

/// Asks for location all the time. Ask `parallax_location::ask_permission` first: iPhone and Android 11 and later only offer
/// "always" after "while using". On Android 11 and later the OS sends the person to the app's settings page to give it.
pub fn ask_permission(window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    answer("ask_permission", window, cx)
}

/// Starts following, and calls `handler` with each fix, in the app's launch or after it, with or without a window. Call it in
/// `launch` each time the app starts: the OS restarts the app for a fix (iPhone: after a significant move; Android: the service),
/// and that is how its handler hears it. A second call replaces the first.
pub fn start(
    options: &Options,
    cx: &mut App,
    mut handler: impl FnMut(Result<Location, Error>, &mut App) + 'static,
) -> Result<(), Error> {
    events::listen(None, cx, move |name, json, cx| match name {
        "location" => handler(
            parallax_location::location_from_json(json).map_err(|e| Error::Failed(e.to_string())),
            cx,
        ),
        "failed" => {
            let error = match json.split_once('\n') {
                Some((name, words)) => Error::from_native(name, words.to_owned()),
                None => Error::from_native("failed", json.to_owned()),
            };
            handler(Err(error), cx)
        }
        _ => {}
    })?;
    let argument = json!({
        "precise": options.accuracy == Accuracy::Precise,
        "distance": options.distance_filter,
        "title": options.notification_title,
        "text": options.notification_text,
    })
    .to_string();
    // A failed start (permission gone) reaches the handler as `failed`, with its variant.
    let started = bridge::call("start", Some(argument), None, cx);
    cx.spawn(async move |_| {
        if let Err(error) = started.await {
            let (name, words) = error.native_name();
            events::push("failed", &format!("{name}\n{words}"));
        }
    })
    .detach();
    Ok(())
}

/// Stops following.
pub fn stop(cx: &mut App) -> Task<Result<(), Error>> {
    let done = bridge::call("stop", None, None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}
