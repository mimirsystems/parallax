//! Siri and Shortcuts: the app's [`AppAction`]s offered as App Shortcuts, so the person can say "Run <action> in <app>" or add
//! one to a shortcut. A spoken action runs its GPUI action, with the app started if it was closed, and arrives as
//! [`OpenedBy::VoiceAssistant`]. iPhone only: Android's assistant takes the long-press shortcuts of `parallax-app-icon`; the others
//! answer [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;

#[cfg_attr(target_os = "ios", path = "apple.rs")]
#[cfg_attr(not(target_os = "ios"), path = "unsupported.rs")]
mod backend;

use parallax::gpui::{App, Task};
use parallax::{AppAction, AppOpened, OpenedBy, deliver_app_opened};
use serde_json::{Value, json};

pub use error::Error;

/// Offers `actions` to Siri and Shortcuts (each with its title; the title is what is said), replacing the earlier list. Call
/// [`listen`] at launch. Other targets answer [`Error::NotAvailable`].
pub fn set_actions(actions: &[AppAction], cx: &mut App) -> Task<Result<(), Error>> {
    let list: Vec<Value> = actions
        .iter()
        .map(|action| json!({ "id": action.action.name(), "title": action.title }))
        .collect();
    let done = bridge::call(
        "set_actions",
        Some(Value::Array(list).to_string()),
        None,
        cx,
    );
    cx.spawn(async move |_| done.await.map(drop))
}

/// Starts hearing the actions the person says or picks, also the one that started the app: each is an
/// [`OpenedBy::VoiceAssistant`] with the action's name as the page, and runs the action. Call it once at launch.
pub fn listen(cx: &mut App) -> Result<(), Error> {
    events::listen(None, cx, |name, json, cx| {
        let id = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|value| value.get("id")?.as_str().map(str::to_owned));
        if let (Some(id), "action") = (id, name) {
            deliver_app_opened(
                cx,
                AppOpened::new(OpenedBy::VoiceAssistant).page(id.clone()),
            );
            if let Ok(action) = cx.build_action(&id, None) {
                cx.dispatch_action(&*action);
            }
        }
    })
}
