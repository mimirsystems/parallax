//! Notifications: [`show`] one now or at a time, with buttons that run an [`AppAction`] and a reply field, [`cancel`] it,
//! [`ask_permission`], and the app icon's [`set_badge`]. Windows, Linux and the Mac show through GPUI's own system
//! notifications; iPhone through `UNUserNotificationCenter` and Android through its notification manager. The web answers
//! [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;
#[cfg(any(windows, target_os = "linux"))]
mod timer;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android", windows)),
    path = "unsupported.rs"
)]
mod backend;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parallax::gpui::{App, SharedString, Task, Window};
use parallax::{AppAction, AppOpened, OpenedBy, deliver_app_opened};
use parallax_permissions::PermissionAnswer;
use serde_json::{Value, json};

pub use error::Error;

/// When a notification is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum When {
    /// Now.
    Now,
    /// At a time, once. iPhone, Mac, Android and Windows keep it for the OS to show, even when the app is closed (a
    /// Windows one is plain text: no buttons, and a tap starts the app). Linux waits in the app, so it is shown only while
    /// the app runs; the web answers [`Error::NotAvailable`].
    At(SystemTime),
    /// First after this long, then each time again. iPhone, Mac and Android (Apple wants a minute or more); Windows and
    /// Linux wait in the app, so it repeats only while the app runs.
    Every(Duration),
}

/// A notification, built with the methods below and given to [`show`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Notification {
    /// Names it: showing another with the same id replaces this one, and [`cancel`] finds it by it.
    pub id: SharedString,
    /// The headline.
    pub title: SharedString,
    /// The text under it.
    pub body: SharedString,
    /// Android's channel (its name in the person's settings); the same id groups notifications. Ignored elsewhere.
    pub channel: SharedString,
    /// When it is shown.
    pub when: When,
    /// Buttons: each runs its action when picked, with the app opened or not as the OS decides.
    pub buttons: Vec<AppAction>,
    /// A button with a text field, labelled this: the typed text arrives as the [`AppOpened::payload`].
    pub reply: Option<SharedString>,
}

impl Notification {
    /// A notification with a headline, shown now, in the default channel.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: SharedString::default(),
            channel: "default".into(),
            when: When::Now,
            buttons: Vec::new(),
            reply: None,
        }
    }

    /// The text under the headline.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = body.into();
        self
    }

    /// Android's channel.
    pub fn channel(mut self, channel: impl Into<SharedString>) -> Self {
        self.channel = channel.into();
        self
    }

    /// Shown at `time`.
    pub fn at(mut self, time: SystemTime) -> Self {
        self.when = When::At(time);
        self
    }

    /// Shown every `interval`.
    pub fn every(mut self, interval: Duration) -> Self {
        self.when = When::Every(interval);
        self
    }

    /// A button that runs `action` ([`AppAction::title`] is its label).
    pub fn button(mut self, action: AppAction) -> Self {
        self.buttons.push(action);
        self
    }

    /// A button labelled `label` with a field for text: the text arrives as the [`AppOpened::payload`], by
    /// [`OpenedBy::Notification`], with the notification's id as the page.
    pub fn reply(mut self, label: impl Into<SharedString>) -> Self {
        self.reply = Some(label.into());
        self
    }

    /// What the native sides read.
    fn to_json(&self) -> Result<String, Error> {
        let millis = |time: SystemTime| {
            time.duration_since(UNIX_EPOCH)
                .map(|since| since.as_millis() as u64)
                .map_err(|_| Error::Failed("the time is before 1970".into()))
        };
        let (at, every) = match self.when {
            When::Now => (None, None),
            When::At(time) => (Some(millis(time)?), None),
            When::Every(interval) => (None, Some(interval.as_millis() as u64)),
        };
        Ok(json!({
            "id": self.id,
            "title": self.title,
            "body": self.body,
            "channel": self.channel,
            "at": at,
            "every": every,
            "buttons": self.buttons.iter().map(|button| json!({
                "id": button.action.name(),
                "title": button.title,
            })).collect::<Vec<_>>(),
            "reply": self.reply,
        })
        .to_string())
    }
}

/// Windows, Linux and the Mac show what is for now through GPUI's own notifications (the Mac's scheduled ones go to the
/// native side, without buttons).
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(crate) fn show_now(notification: &Notification, cx: &mut App) {
    use parallax::gpui::{SystemNotification, SystemNotificationAction};
    cx.show_system_notification(SystemNotification {
        tag: notification.id.clone(),
        title: notification.title.clone(),
        body: notification.body.clone(),
        actions: notification
            .buttons
            .iter()
            .map(|button| SystemNotificationAction {
                id: button.action.name().into(),
                label: button.title.clone(),
            })
            .collect(),
    });
}

/// Shows `notification` (or schedules it). It does not ask the person: [`ask_permission`] first, where the app is about to
/// need it; without it the answer is [`Error::NotAllowed`] on iPhone and Android.
pub fn show(notification: Notification, cx: &mut App) -> Task<Result<(), Error>> {
    // A zero repeat would spin the in-app timer (Windows/Linux) forever.
    if matches!(notification.when, When::Every(interval) if interval.is_zero()) {
        return Task::ready(Err(Error::Failed("interval is zero".into())));
    }
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    if notification.when == When::Now {
        show_now(&notification, cx);
        return Task::ready(Ok(()));
    }
    // Windows's OS schedule takes a `When::At`; every other later notification on the PCs waits in the app.
    #[cfg(any(windows, target_os = "linux"))]
    if !(cfg!(windows) && matches!(notification.when, When::At(_))) {
        timer::start(notification, cx);
        return Task::ready(Ok(()));
    }
    let json = match notification.to_json() {
        Ok(json) => json,
        Err(error) => return Task::ready(Err(error)),
    };
    let shown = bridge::call("show", Some(json), None, cx);
    cx.spawn(async move |_| shown.await.map(drop))
}

/// Takes the notification named `id` back: off the screen, and out of the schedule.
pub fn cancel(id: &str, cx: &mut App) -> Task<Result<(), Error>> {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    cx.dismiss_system_notification(id).detach();
    #[cfg(any(windows, target_os = "linux"))]
    timer::stop(id, cx);
    #[cfg(target_os = "linux")]
    {
        Task::ready(Ok(()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let done = bridge::call("cancel", Some(id.to_owned()), None, cx);
        cx.spawn(async move |_| done.await.map(drop))
    }
}

/// What the person has said to notifications from this app, without asking. Windows and Linux have no question: always
/// [`PermissionAnswer::Allowed`].
pub fn permission(window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    answer("permission", window, cx)
}

/// Asks the person to allow notifications (the OS shows its own question once; after a refusal it does not again:
/// [`PermissionAnswer::Blocked`], and `parallax_permissions::open_settings` is the way back). iPhone, Mac and Android 13
/// and later ask; earlier Android versions and the PCs answer [`PermissionAnswer::Allowed`] without a question.
pub fn ask_permission(window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    answer("ask_permission", window, cx)
}

fn answer(name: &str, window: &Window, cx: &mut App) -> Task<Result<PermissionAnswer, Error>> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        let _ = (name, window, cx);
        Task::ready(Ok(PermissionAnswer::Allowed))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let read = bridge::call(name, None, Some(window), cx);
        cx.spawn(async move |_| {
            let word = read.await?;
            PermissionAnswer::from_word(&word)
                .ok_or_else(|| Error::Failed(format!("the OS answered {word:?}")))
        })
    }
}

/// Sets the number on the app's icon (0 clears it). iPhone and Mac; the others answer [`Error::NotAvailable`] (Android
/// has no number to set; the taskbar's is `parallax-app-icon`).
pub fn set_badge(count: u32, cx: &mut App) -> Task<Result<(), Error>> {
    let set = bridge::call("set_badge", Some(count.to_string()), None, cx);
    cx.spawn(async move |_| set.await.map(drop))
}

/// Starts hearing what the person does with a notification: a tap, a button, a reply. Each is delivered with
/// [`deliver_app_opened`] (`by: OpenedBy::Notification`, the notification's id as `page`, a reply's text as `payload`),
/// and a button also dispatches its action. Call it once at launch, with or without a window: a notification that opened
/// the app is held until [`parallax::on_app_opened`] has a handler.
pub fn listen(cx: &mut App) -> Result<(), Error> {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    cx.on_system_notification_response(|response, cx| {
        let opened = AppOpened::new(OpenedBy::Notification).page(response.tag.as_ref());
        deliver_app_opened(cx, opened);
        if let Some(action) = response.action_id
            && let Ok(action) = cx.build_action(&action, None)
        {
            cx.dispatch_action(&*action);
        }
    });
    #[cfg(any(windows, target_os = "linux"))]
    {
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    events::listen(None, cx, heard)
}

/// A native side's event: `tapped` and `reply` carry the notification's id, `action` too and the action's name.
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    allow(dead_code)
)]
fn heard(name: &str, json: &str, cx: &mut App) {
    let Ok(event) = serde_json::from_str::<Value>(json) else {
        return;
    };
    let text = |key: &str| event.get(key).and_then(Value::as_str).map(str::to_owned);
    let Some(id) = text("id") else { return };
    let opened = AppOpened::new(OpenedBy::Notification).page(id);
    match name {
        // A push may carry the page to open.
        "tapped" => deliver_app_opened(
            cx,
            match text("link") {
                Some(link) => AppOpened::new(OpenedBy::Notification).page(link),
                None => opened,
            },
        ),
        "reply" => {
            let opened = match text("text") {
                Some(typed) => opened.payload(typed),
                None => opened,
            };
            deliver_app_opened(cx, opened);
        }
        "action" => {
            deliver_app_opened(cx, opened);
            if let Some(action) = text("action")
                && let Ok(action) = cx.build_action(&action, None)
            {
                cx.dispatch_action(&*action);
            }
        }
        _ => {}
    }
}
