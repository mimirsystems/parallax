// Ported from Prism's crates/prism-windows/src/push.rs (`renew_after_ms`, `register`'s channel and the received handler's
// raw payload, `unregister`) @ d8dad48. Copyright (c) 2026 Prism contributors. MIT, see LICENSE-PRISM. The channel itself
// follows Choochmeque/tauri-plugin-notifications src/windows.rs (`open_push_channel`, `close_push_channel`) @ c542e20.
// Copyright Choochmeque. MIT, see LICENSE-TAURI-NOTIFICATIONS.
//
// Dropped (the ledger says more): Prism's Windows App SDK `PushNotificationManager` and its remote id, the COM server that
// starts a closed app for a push, the renewal timer, the deferral. Changed: the system's own channel
// (`Windows.Networking.PushNotifications`), which delivers while the app runs.

//! Windows: a WNS channel for the app (`PushNotificationChannelManager`), whose URI is the token; a raw notification that
//! reaches the app is a message. WNS needs the app packaged for the Store. A channel lasts 30 days, so register at each launch.

use std::sync::Mutex;

use parallax::gpui::Window;
use serde_json::json;
use windows::Foundation::TypedEventHandler;
use windows::Networking::PushNotifications::{
    PushNotificationChannel, PushNotificationChannelManager, PushNotificationReceivedEventArgs,
    PushNotificationType,
};

use crate::{Error, bridge::Answer, events, message_json};

/// Nothing to close.
pub(crate) struct Open;

/// The channel the app got, kept so `unregister` can close it.
static CHANNEL: Mutex<Option<PushNotificationChannel>> = Mutex::new(None);

fn failed(error: windows::core::Error) -> Error {
    Error::Failed(error.message())
}

/// A raw notification's content as a message event.
fn received(args: &PushNotificationReceivedEventArgs) -> windows::core::Result<()> {
    if args.NotificationType()? == PushNotificationType::Raw
        && let Some(event) = message_json(&args.RawNotification()?.Content()?.to_string())
    {
        events::push("message", &event);
    }
    Ok(())
}

/// Opens a channel and answers its URI.
fn register() -> Result<String, Error> {
    let channel =
        PushNotificationChannelManager::CreatePushNotificationChannelForApplicationAsync()
            .and_then(|operation| operation.join())
            .map_err(failed)?;
    channel
        .PushNotificationReceived(&TypedEventHandler::<
            PushNotificationChannel,
            PushNotificationReceivedEventArgs,
        >::new(|_, args| {
            args.as_ref().map_or(Ok(()), received)
        }))
        .map_err(failed)?;
    let token = channel.Uri().map_err(failed)?.to_string();
    if let Some(old) = CHANNEL
        .lock()
        .map_err(|_| Error::Failed("the channel is poisoned".into()))?
        .replace(channel)
    {
        old.Close().ok();
    }
    Ok(json!({ "service": "wns", "token": token }).to_string())
}

fn unregister() -> Result<String, Error> {
    let channel = CHANNEL
        .lock()
        .map_err(|_| Error::Failed("the channel is poisoned".into()))?
        .take();
    if let Some(channel) = channel {
        channel.Close().map_err(failed)?;
    }
    Ok("done".into())
}

pub(crate) fn call(
    name: &str,
    _argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let work: fn() -> Result<String, Error> = match name {
        "register" => register,
        "unregister" => unregister,
        _ => return Err(Error::NotAvailable),
    };
    // The channel call blocks until WNS answers.
    std::thread::spawn(move || {
        send.send(work()).ok();
    });
    Ok(Open)
}

/// Messages arrive through the channel `register` opened.
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Ok(())
}
