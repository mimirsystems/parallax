//! Ask for a rating with the store's own prompt: StoreKit's on iPhone and Mac, Google Play's in-app review on Android.
//! Other targets answer [`Error::NotAvailable`]. Per target: README.md.

mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    path = "unsupported.rs"
)]
mod backend;

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

pub use error::Error;

/// A native call's answer: the text it gave.
pub(crate) type Answer = oneshot::Sender<Result<String, Error>>;

fn call(name: &str, window: &Window, cx: &mut App) -> Task<Result<String, Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::call(name, None, send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the store never answered".into())))
    })
}

/// Whether the store's prompt can show: `false` for a TestFlight build and a phone without Google Play.
pub fn is_available(window: &Window, cx: &mut App) -> Task<Result<bool, Error>> {
    let read = call("is_available", window, cx);
    cx.spawn(async move |_| Ok(read.await? == "true"))
}

/// Asks the store to show its rating prompt. The store decides whether it appears (Apple shows it at most three times a
/// year, Google throttles it too), and tells the app nothing about what the person did: the task ends when the flow does.
pub fn request_review(window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    let read = call("request_review", window, cx);
    cx.spawn(async move |_| read.await.map(drop))
}
