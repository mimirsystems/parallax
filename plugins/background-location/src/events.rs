//! What the OS tells the app on its own (a tap, a token, a task to run): held until the app listens, then handed over on the
//! main thread, one at a time.
#![cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    allow(dead_code)
)]

use std::sync::Mutex;

use futures_channel::mpsc;
use futures_util::StreamExt;
use parallax::gpui::{App, Window};

use crate::{Error, backend};

/// Where events go: held while nobody listens, then sent to the one handler.
enum Inbox {
    Holding(Vec<(String, String)>),
    Listening(mpsc::UnboundedSender<(String, String)>),
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox::Holding(Vec::new()));

/// What a native side calls with an event's name and JSON, on the main thread.
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    allow(dead_code)
)]
pub(crate) fn push(name: &str, json: &str) {
    let Ok(mut inbox) = INBOX.lock() else { return };
    let event = (name.to_owned(), json.to_owned());
    match &mut *inbox {
        Inbox::Holding(held) => held.push(event),
        // The handler may be gone with the app.
        Inbox::Listening(send) => {
            send.unbounded_send(event).ok();
        }
    }
}

/// Hands every event, those held first, to `handler`; a second call replaces the handler. Starts the native stream.
pub(crate) fn listen(
    window: Option<&Window>,
    cx: &mut App,
    mut handler: impl FnMut(&str, &str, &mut App) + 'static,
) -> Result<(), Error> {
    let (send, mut events) = mpsc::unbounded::<(String, String)>();
    {
        let mut inbox = INBOX
            .lock()
            .map_err(|_| Error::Failed("the event inbox is poisoned".into()))?;
        if let Inbox::Holding(held) = std::mem::replace(&mut *inbox, Inbox::Holding(Vec::new())) {
            for event in held {
                send.unbounded_send(event).ok();
            }
        }
        *inbox = Inbox::Listening(send);
    }
    cx.spawn(async move |cx| {
        while let Some((name, json)) = events.next().await {
            cx.update(|cx| handler(&name, &json, cx));
        }
    })
    .detach();
    backend::watch(window)
}
