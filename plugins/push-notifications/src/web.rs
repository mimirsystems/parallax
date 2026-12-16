// Ported from Prism's crates/prism-web/src/client.js (`pushRegister`, `pushUnregister`, the service worker's `message` listener)
// @ d8dad48. Copyright (c) 2026 Prism contributors. MIT, see LICENSE-PRISM.
//
// Dropped (the ledger says more): Prism's socket to its server and the queue that waits for it. Changed: Rust over
// `web-sys`; a message goes to the app's listener by the event inbox.

//! The web: the Push API with a VAPID key, through a service worker the app serves ([`crate::WEB_PUSH_WORKER`]).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use js_sys::{Function, JSON, Reflect, Uint8Array};
use parallax::gpui::Window;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{MessageEvent, Notification, PushSubscriptionOptionsInit, ServiceWorkerRegistration};

use crate::{Error, bridge::Answer, events, message_json};

/// Nothing to close.
pub(crate) struct Open;

fn js_error(error: JsValue) -> Error {
    Error::Failed(
        error
            .as_string()
            .or_else(|| {
                Reflect::get(&error, &"message".into())
                    .ok()
                    .and_then(|message| message.as_string())
            })
            .unwrap_or_else(|| "the browser refused".into()),
    )
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let Some(window) = web_sys::window() else {
        return Err(Error::NotAvailable);
    };
    if !Reflect::has(&window, &"PushManager".into()).unwrap_or(false) {
        return Err(Error::NotAvailable);
    }
    match name {
        "register" => {
            let request: Value = serde_json::from_str(argument.ok_or(Error::NotConfigured)?)
                .map_err(|_| Error::NotConfigured)?;
            let text = |key: &str| request.get(key).and_then(Value::as_str).map(str::to_owned);
            let (Some(key), Some(worker)) = (text("vapid_key"), text("worker_url")) else {
                return Err(Error::NotConfigured);
            };
            // Asked here, not in the future: Safari wants the person's click still on the stack.
            let permission = Notification::request_permission().map_err(js_error)?;
            spawn_local(async move {
                send.send(register(&key, &worker, permission).await).ok();
            });
        }
        "unregister" => spawn_local(async move {
            send.send(unregister().await).ok();
        }),
        _ => return Err(Error::NotAvailable),
    }
    Ok(Open)
}

async fn register(
    vapid_key: &str,
    worker_url: &str,
    permission: js_sys::Promise,
) -> Result<String, Error> {
    if JsFuture::from(permission)
        .await
        .map_err(js_error)?
        .as_string()
        .as_deref()
        != Some("granted")
    {
        return Err(Error::Failed(
            "the person did not allow notifications".into(),
        ));
    }
    let key = URL_SAFE_NO_PAD
        .decode(vapid_key.trim_end_matches('='))
        .map_err(|_| Error::Failed("the VAPID key is not base64url".into()))?;
    let container = web_sys::window()
        .ok_or(Error::NotAvailable)?
        .navigator()
        .service_worker();
    let registration: ServiceWorkerRegistration = JsFuture::from(container.register(worker_url))
        .await
        .map_err(js_error)?
        .unchecked_into();
    JsFuture::from(container.ready().map_err(js_error)?)
        .await
        .map_err(js_error)?;
    let manager = registration.push_manager().map_err(js_error)?;
    // A subscription made with another VAPID key cannot be reused.
    let current = JsFuture::from(manager.get_subscription().map_err(js_error)?)
        .await
        .map_err(js_error)?;
    if !current.is_null() {
        let subscription: web_sys::PushSubscription = current.unchecked_into();
        let same = subscription
            .options()
            .application_server_key()
            .ok()
            .flatten()
            .is_some_and(|current| {
                URL_SAFE_NO_PAD.encode(Uint8Array::new(&current).to_vec())
                    == vapid_key.trim_end_matches('=')
            });
        if same {
            return answer(&subscription);
        }
        JsFuture::from(subscription.unsubscribe().map_err(js_error)?)
            .await
            .map_err(js_error)?;
    }
    let options = PushSubscriptionOptionsInit::new();
    options.set_user_visible_only(true);
    options.set_application_server_key(&Uint8Array::from(key.as_slice()));
    let subscription: web_sys::PushSubscription =
        JsFuture::from(manager.subscribe_with_options(&options).map_err(js_error)?)
            .await
            .map_err(js_error)?
            .unchecked_into();
    answer(&subscription)
}

/// The subscription as the answer: its JSON (`endpoint`, `keys`) is the token.
fn answer(subscription: &web_sys::PushSubscription) -> Result<String, Error> {
    // `JSON.stringify` calls the subscription's own `toJSON`.
    let token = JSON::stringify(subscription.as_ref())
        .map_err(js_error)?
        .as_string()
        .unwrap_or_default();
    Ok(json!({ "service": "webpush", "token": token }).to_string())
}

async fn unregister() -> Result<String, Error> {
    let container = web_sys::window()
        .ok_or(Error::NotAvailable)?
        .navigator()
        .service_worker();
    let registrations = JsFuture::from(container.get_registrations())
        .await
        .map_err(js_error)?;
    for registration in js_sys::Array::from(&registrations) {
        let registration: ServiceWorkerRegistration = registration.unchecked_into();
        let manager = registration.push_manager().map_err(js_error)?;
        let subscription = JsFuture::from(manager.get_subscription().map_err(js_error)?)
            .await
            .map_err(js_error)?;
        if !subscription.is_null() {
            let subscription: web_sys::PushSubscription = subscription.unchecked_into();
            JsFuture::from(subscription.unsubscribe().map_err(js_error)?)
                .await
                .map_err(js_error)?;
        }
    }
    Ok("done".into())
}

/// Hears the service worker's messages to the app's pages.
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    // `listen` may be called again to replace the handler; the page listener is registered once
    // (it forwards into the event inbox, which is what replacement swaps).
    static HEARING: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    {
        let Ok(hearing) = HEARING.lock() else {
            return Err(Error::Failed("the push listener lock is poisoned".into()));
        };
        if *hearing {
            return Ok(());
        }
    }
    let container = web_sys::window()
        .ok_or(Error::NotAvailable)?
        .navigator()
        .service_worker();
    let listener = Closure::<dyn FnMut(MessageEvent)>::new(|event: MessageEvent| {
        let Ok(payload) = Reflect::get(&event.data(), &"parallaxPush".into()) else {
            return;
        };
        if let Some(payload) = JSON::stringify(&payload)
            .ok()
            .and_then(|text| text.as_string())
            && let Some(message) = message_json(&payload)
        {
            events::push("message", &message);
        }
    });
    let function: &Function = listener.as_ref().unchecked_ref();
    container
        .add_event_listener_with_callback("message", function)
        .map_err(js_error)?;
    // The page keeps hearing for as long as it lives.
    listener.forget();
    if let Ok(mut hearing) = HEARING.lock() {
        *hearing = true;
    }
    Ok(())
}
