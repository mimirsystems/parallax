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

/// Where events go: held while nobody listens, then sent to the one handler. Each `listen` takes the next generation;
/// a handler is called only while its generation still owns the inbox, so events still queued for a handler that a later
/// `listen` replaced are dropped, not delivered to the old one.
enum Inbox {
    Holding(Vec<(String, String)>),
    Listening {
        generation: u64,
        send: mpsc::UnboundedSender<(String, String)>,
    },
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox::Holding(Vec::new()));

/// What a native side calls with an event's name and JSON, on the main thread.
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    allow(dead_code)
)]
pub(crate) fn push(name: &str, json: &str) {
    let Ok(mut inbox) = INBOX.lock() else { return };
    match &mut *inbox {
        Inbox::Holding(held) => held.push((name.to_owned(), json.to_owned())),
        // The handler may be gone with the app.
        Inbox::Listening { send, .. } => {
            send.unbounded_send((name.to_owned(), json.to_owned())).ok();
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
    let generation;
    {
        let mut inbox = INBOX
            .lock()
            .map_err(|_| Error::Failed("the event inbox is poisoned".into()))?;
        generation = match &*inbox {
            Inbox::Listening { generation, .. } => generation.saturating_add(1),
            Inbox::Holding(_) => 1,
        };
        if let Inbox::Holding(held) = std::mem::replace(&mut *inbox, Inbox::Holding(Vec::new())) {
            for (name, json) in held {
                send.unbounded_send((name, json)).ok();
            }
        }
        *inbox = Inbox::Listening { generation, send };
    }
    cx.spawn(async move |cx| {
        while let Some((name, json)) = events.next().await {
            // Only while this listen still owns the inbox; the lock is let go before the handler, which may listen again.
            let owns = INBOX.lock().is_ok_and(|inbox| {
                matches!(&*inbox, Inbox::Listening { generation: owner, .. } if *owner == generation)
            });
            if !owns {
                break;
            }
            cx.update(|cx| handler(&name, &json, cx));
        }
    })
    .detach();
    backend::watch(window)
}
