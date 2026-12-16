// Ported from Choochmeque/tauri-plugin-notifications src/windows.rs (`show`'s scheduled branch, `build_toast_xml`'s visual,
// `cancel`, `is_packaged`, `unix_to_windows_datetime`) @ c542e20. Copyright Choochmeque. MIT, see LICENSE-TAURI-NOTIFICATIONS.
//
// Dropped (the ledger says more): Tauri's plugin and events, the COM toast activator, action types, buttons, replies,
// images, groups, the push channel. Changed: one JSON call in, a scheduled toast is plain text and its tap starts the app.

//! Windows: a notification for a later time is a `ScheduledToastNotification`, which Windows keeps and shows even after the
//! app has closed. A notification for now, and what the person does with it, is GPUI's (lib.rs).

use parallax::gpui::Window;
use serde_json::Value;
use windows::ApplicationModel::Package;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime;
use windows::UI::Notifications::{
    ScheduledToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;
use windows::core::{HSTRING, h};

use crate::{Error, bridge::Answer};

/// Nothing to close.
pub(crate) struct Open;

/// Ticks of Windows's `DateTime` (100 ns) between 1601 and 1970.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let argument = argument.unwrap_or_default();
    let done = match name {
        "show" => schedule(argument),
        "cancel" => cancel(argument),
        _ => return Err(Error::NotAvailable),
    };
    send.send(done.map(|()| "done".to_owned())).ok();
    Ok(Open)
}

/// Windows has no events of its own here: a tap on a toast is GPUI's.
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

fn failed(error: windows::core::Error) -> Error {
    Error::Failed(error.message())
}

/// The notifier of this app: the package's own when it has one, else by the AppUserModelID GPUI set from
/// `App::set_app_identity`.
fn notifier() -> Result<ToastNotifier, Error> {
    if Package::Current().is_ok() {
        return ToastNotificationManager::CreateToastNotifier().map_err(failed);
    }
    // SAFETY: the call gives a string it allocated, which is read once and freed with `CoTaskMemFree`.
    let identifier = unsafe {
        let text = GetCurrentProcessExplicitAppUserModelID().map_err(failed)?;
        let identifier = text.to_string();
        CoTaskMemFree(Some(text.as_ptr().cast()));
        identifier.map_err(|_| Error::Failed("the app's identity is not text".into()))?
    };
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(identifier)).map_err(failed)
}

/// `<toast><visual><binding template="ToastGeneric"><text>title</text><text>body</text>`: the visual of GPUI's toast.
fn toast_document(title: &str, body: &str) -> windows::core::Result<XmlDocument> {
    let document = XmlDocument::new()?;
    let toast = document.CreateElement(h!("toast"))?;
    document.AppendChild(&toast)?;
    let visual = document.CreateElement(h!("visual"))?;
    toast.AppendChild(&visual)?;
    let binding = document.CreateElement(h!("binding"))?;
    binding.SetAttribute(h!("template"), h!("ToastGeneric"))?;
    visual.AppendChild(&binding)?;
    for text in [title, body] {
        let element = document.CreateElement(h!("text"))?;
        element.SetInnerText(&HSTRING::from(text))?;
        binding.AppendChild(&element)?;
    }
    Ok(document)
}

/// Hands a toast for the time `at` (Unix milliseconds) to Windows, tagged with its id so `cancel` finds it.
fn schedule(json: &str) -> Result<(), Error> {
    let request: Value =
        serde_json::from_str(json).map_err(|error| Error::Failed(error.to_string()))?;
    let text = |key: &str| request.get(key).and_then(Value::as_str).unwrap_or_default();
    let at = request
        .get("at")
        .and_then(Value::as_i64)
        .ok_or(Error::NotAvailable)?;
    let ticks = at
        .checked_mul(10_000)
        .and_then(|ticks| ticks.checked_add(UNIX_EPOCH_TICKS))
        .ok_or_else(|| Error::Failed("the time is out of range".into()))?;
    let document = toast_document(text("title"), text("body")).map_err(failed)?;
    let toast = ScheduledToastNotification::CreateScheduledToastNotification(
        &document,
        DateTime {
            UniversalTime: ticks,
        },
    )
    .map_err(failed)?;
    toast.SetTag(&HSTRING::from(text("id"))).map_err(failed)?;
    notifier()?.AddToSchedule(&toast).map_err(failed)
}

/// Takes every scheduled toast tagged `id` out of the schedule.
fn cancel(id: &str) -> Result<(), Error> {
    let notifier = notifier()?;
    for toast in notifier.GetScheduledToastNotifications().map_err(failed)? {
        if toast.Tag().is_ok_and(|tag| tag == id) {
            notifier.RemoveFromSchedule(&toast).map_err(failed)?;
        }
    }
    Ok(())
}
