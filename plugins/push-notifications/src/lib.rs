//! Push notifications: [`register`] for the device's token (APNs on Apple, Firebase or UnifiedPush on Android), [`unregister`],
//! and [`listen`] for new tokens and for each push that reaches the app, silent ones too. A tapped push is an
//! [`parallax::AppOpened`] (`OpenedBy::Notification`) through `parallax-notifications`. Windows is WNS, the web is Web Push
//! ([`register_web_push`]); Linux answers [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        windows,
        target_family = "wasm"
    )),
    path = "unsupported.rs"
)]
mod backend;

use parallax::gpui::{App, Task, Window};
use parallax_permissions::PermissionAnswer;
use serde_json::{Value, json};

pub use error::Error;

/// The push service behind a token. More may come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PushService {
    /// Apple's push service: an iPhone or a Mac.
    Apns,
    /// Firebase Cloud Messaging: an Android phone with Google's services.
    Fcm,
    /// UnifiedPush: an Android phone with a distributor app, no Google needed. The token is the endpoint to post to.
    UnifiedPush,
    /// Web Push (VAPID): a browser. The token is the browser's subscription as JSON (`endpoint` and `keys`), which a Web Push
    /// library on the app's server takes whole.
    WebPush,
    /// Windows Push Notification Services: a Windows app packaged for the Store. The token is the channel's URI.
    Wns,
}

impl PushService {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "apns" => Self::Apns,
            "fcm" => Self::Fcm,
            "unifiedpush" => Self::UnifiedPush,
            "webpush" => Self::WebPush,
            "wns" => Self::Wns,
            _ => return None,
        })
    }
}

/// Where the app's server sends a push for this device.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PushSubscription {
    /// The service the token belongs to.
    pub service: PushService,
    /// The device token (UnifiedPush: the endpoint). It lets whoever holds it push to this device.
    pub token: String,
}

/// The token shows hidden.
impl std::fmt::Debug for PushSubscription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushSubscription")
            .field("service", &self.service)
            .field("token", &"<hidden>")
            .finish()
    }
}

/// A push that reached the app.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PushMessage {
    /// The service's id for it, where it gives one.
    pub id: Option<String>,
    /// The headline, for one the person sees.
    pub title: Option<String>,
    /// The text under it.
    pub body: Option<String>,
    /// A link the push carries (`link` in its data): where a tap goes.
    pub link: Option<String>,
    /// Nothing for the person to see: only data (`content-available` on Apple, a data message on Firebase).
    pub silent: bool,
    /// The rest of its data, key and value.
    pub data: Vec<(String, String)>,
}

/// What [`listen`] tells.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushEvent {
    /// The token is new or changed: send it to the app's server.
    Token(PushSubscription),
    /// A push arrived, with the app open or not.
    Message(PushMessage),
    /// Registering failed, in the service's words.
    Failed(String),
}

/// Android's Firebase project, as `google-services.json` names it. Google's Gradle plugin is not used: the app gives these in
/// code. They are kept on the device, so Firebase can wake the app before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Firebase {
    /// `mobilesdk_app_id`: `1:123456789:android:abcdef`.
    pub app_id: String,
    /// `current_key` of `api_key`.
    pub api_key: String,
    /// `project_id`.
    pub project_id: String,
    /// `project_number`: the sender id.
    pub sender_id: String,
}

impl Firebase {
    /// The four values of `google-services.json`.
    pub fn new(
        app_id: impl Into<String>,
        api_key: impl Into<String>,
        project_id: impl Into<String>,
        sender_id: impl Into<String>,
    ) -> Self {
        Self {
            app_id: app_id.into(),
            api_key: api_key.into(),
            project_id: project_id.into(),
            sender_id: sender_id.into(),
        }
    }
}

fn subscription(json: &str) -> Result<PushSubscription, Error> {
    let value: Value = serde_json::from_str(json).map_err(|e| Error::Failed(e.to_string()))?;
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    Ok(PushSubscription {
        service: text("service")
            .and_then(PushService::from_name)
            .ok_or_else(|| Error::Failed("the push service is unknown".into()))?,
        token: text("token")
            .ok_or_else(|| Error::Failed("the push service gave no token".into()))?
            .to_owned(),
    })
}

/// Registers with the push service and answers the device token. On iPhone and Mac it asks the person to allow notifications
/// first (a silent push needs no yes: a refusal still registers). On Android `firebase` is the project's options; without them
/// UnifiedPush is used when a distributor app is installed, else [`Error::NotConfigured`]. Call [`listen`] at launch too, for the
/// token's later changes and the pushes.
pub fn register(
    firebase: Option<Firebase>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<PushSubscription, Error>> {
    let argument = firebase.map(|firebase| {
        json!({
            "app_id": firebase.app_id,
            "api_key": firebase.api_key,
            "project_id": firebase.project_id,
            "sender_id": firebase.sender_id,
        })
        .to_string()
    });
    let asked = parallax_notifications::ask_permission(window, cx);
    let registered = bridge::call("register", argument, Some(window), cx);
    cx.spawn(async move |_| {
        // A refusal still registers: a silent push needs no yes. Only a target that cannot ask at all says so below.
        let _: Result<PermissionAnswer, _> = asked.await;
        subscription(&registered.await?)
    })
}

/// The text of the service worker the web needs (`web/push-worker.js`): serve it from the app's own origin and give its URL to
/// [`register_web_push`]. It shows a push as a notification while no page of the app is visible, and tells the open pages.
#[cfg(target_family = "wasm")]
pub const WEB_PUSH_WORKER: &str = include_str!("../web/push-worker.js");

/// The web's [`register`]: asks the person to allow notifications (call it from a click), starts the service worker served at
/// `worker_url` ([`WEB_PUSH_WORKER`]) and subscribes to Web Push with `vapid_public_key` (base64url, the public half of the key
/// the app's server signs with). The answer's token is the subscription as JSON, which a Web Push library takes whole. Call
/// [`listen`] at launch for the pushes that reach an open page.
#[cfg(target_family = "wasm")]
pub fn register_web_push(
    vapid_public_key: &str,
    worker_url: &str,
    cx: &mut App,
) -> Task<Result<PushSubscription, Error>> {
    let argument = json!({ "vapid_key": vapid_public_key, "worker_url": worker_url }).to_string();
    let registered = bridge::call("register", Some(argument), None, cx);
    cx.spawn(async move |_| subscription(&registered.await?))
}

/// Forgets the token with the push service: the server's copy goes stale.
pub fn unregister(cx: &mut App) -> Task<Result<(), Error>> {
    let done = bridge::call("unregister", None, None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Starts hearing the push service: `handler` gets each token change, push and failure, on the main thread, those that came
/// before the app ran first. Call it once at launch, with or without a window (a push can start the app with none,
/// docs/run-without-a-window.md). It also starts `parallax_notifications::listen`, for taps.
pub fn listen(
    cx: &mut App,
    mut handler: impl FnMut(PushEvent, &mut App) + 'static,
) -> Result<(), Error> {
    parallax_notifications::listen(cx).map_err(|e| Error::Failed(e.to_string()))?;
    // Windows starts the app for a push only while it is unregistered from the manager, which quitting does.
    #[cfg(windows)]
    cx.on_app_quit(|_| async { backend::quit() }).detach();
    events::listen(None, cx, move |name, json, cx| {
        if let Some(event) = event(name, json) {
            handler(event, cx);
        }
        #[cfg(windows)]
        backend::finish_launch(cx);
    })
}

/// Whether Windows started this process only to deliver a push (the app was closed): open no window, as
/// docs/run-without-a-window.md says; the process ends once [`listen`]'s handler has the push. Always false elsewhere.
pub fn started_by_push() -> bool {
    #[cfg(windows)]
    return backend::started_by_push();
    #[cfg(not(windows))]
    false
}

/// A push in Prism's payload shape (what the app's server sends to Web Push and WNS: `title`, `subtitle`, `body`, `link`, `id`,
/// `silent`, `data`, and any other key as data) as the message event the native sides give.
#[cfg(any(windows, target_family = "wasm"))]
pub(crate) fn message_json(payload: &str) -> Option<String> {
    let Value::Object(fields) = serde_json::from_str(payload).ok()? else {
        return None;
    };
    let mut message = serde_json::Map::new();
    let mut data = serde_json::Map::new();
    let (mut subtitle, mut body, mut silent) = (None, None, false);
    for (key, value) in fields {
        match (key.as_str(), value) {
            ("title" | "link" | "id", value @ Value::String(_)) => {
                message.insert(key, value);
            }
            ("subtitle", Value::String(text)) => subtitle = Some(text),
            ("body", Value::String(text)) => body = Some(text),
            ("silent", Value::Bool(flag)) => silent = flag,
            ("data", Value::Object(items)) => data.extend(items),
            (_, value) => {
                data.insert(key, value);
            }
        }
    }
    // The subtitle is a first line of the body: no push service here has a field for it.
    let body = match (subtitle, body) {
        (Some(subtitle), Some(body)) => Some(format!("{subtitle}\n{body}")),
        (subtitle, body) => subtitle.or(body),
    };
    // A push with nothing to show is data only.
    silent |= !message.contains_key("title") && body.is_none();
    if let Some(body) = body {
        message.insert("body".into(), body.into());
    }
    message.insert("silent".into(), silent.into());
    message.insert("data".into(), data.into());
    Some(Value::Object(message).to_string())
}

/// A native side's event: `token` (the subscription), `message` (the push) or `failed` (`{"words"}`).
fn event(name: &str, json: &str) -> Option<PushEvent> {
    let value: Value = serde_json::from_str(json).ok()?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    match name {
        "token" => subscription(json).ok().map(PushEvent::Token),
        "failed" => Some(PushEvent::Failed(text("words").unwrap_or_default())),
        "message" => Some(PushEvent::Message(PushMessage {
            id: text("id"),
            title: text("title"),
            body: text("body"),
            link: text("link"),
            silent: value
                .get("silent")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            data: value
                .get("data")
                .and_then(Value::as_object)
                .map(|data| {
                    data.iter()
                        .map(|(key, value)| {
                            let value = value
                                .as_str()
                                .map_or_else(|| value.to_string(), str::to_owned);
                            (key.clone(), value)
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })),
        _ => None,
    }
}
