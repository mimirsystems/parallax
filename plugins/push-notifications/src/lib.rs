//! Push notifications: [`register`] for the device's token (APNs on Apple, Firebase or UnifiedPush on Android), [`unregister`],
//! and [`listen`] for new tokens and for each push that reaches the app, silent ones too. A tapped push is an
//! [`parallax::AppOpened`] (`OpenedBy::Notification`) through `parallax-notifications`. Windows, Linux and the web answer
//! [`Error::NotAvailable`]. Per target: README.md.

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
}

impl PushService {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "apns" => Self::Apns,
            "fcm" => Self::Fcm,
            "unifiedpush" => Self::UnifiedPush,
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
    events::listen(None, cx, move |name, json, cx| {
        if let Some(event) = event(name, json) {
            handler(event, cx);
        }
    })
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
