//! What the app's icon can do: long-press [`set_actions`], a [`set_badge`] number, and [`set_progress`] on the taskbar or Dock.
//! Each is where the OS has it: the actions on iPhone, Android, the Mac's Dock menu and Windows' jump list; the badge on iPhone and
//! Mac and Linux's launchers; progress on Windows, the Mac and Linux's launchers. The others answer [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        windows,
        target_os = "linux"
    )),
    path = "unsupported.rs"
)]
mod backend;

use parallax::gpui::{App, Task, Window};
use parallax::{AppAction, AppOpened, OpenedBy, deliver_app_opened};
use serde_json::Value;

pub use error::Error;

/// The Mac's Dock menu and Windows' jump list are GPUI's own: an action in them runs when picked, with no `AppOpened`.
#[cfg(any(windows, target_os = "macos"))]
fn menu(actions: &[AppAction]) -> Vec<parallax::gpui::MenuItem> {
    actions
        .iter()
        .map(|action| parallax::gpui::MenuItem::Action {
            name: action.title.clone(),
            action: action.action.boxed_clone(),
            os_action: None,
            checked: false,
            disabled: false,
        })
        .collect()
}

/// Sets what a long press on the icon offers (a few: iOS shows four, Android four or five), each running its action when
/// picked, with the app started if it was closed: by [`OpenedBy::IconAction`] and the action's name as the page. Replaces the
/// earlier list. Call [`listen`] at launch on iPhone. Linux and the web answer [`Error::NotAvailable`].
pub fn set_actions(actions: &[AppAction], cx: &mut App) -> Task<Result<(), Error>> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        cx.set_dock_menu(menu(actions));
        #[cfg(windows)]
        cx.update_jump_list(menu(actions), Vec::new()).detach();
        Task::ready(Ok(()))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        use serde_json::json;
        let list: Vec<Value> = actions
            .iter()
            .map(|action| {
                json!({
                    "id": action.action.name(),
                    "title": action.title,
                    "icon": action.icon,
                })
            })
            .collect();
        let done = bridge::call(
            "set_actions",
            Some(Value::Array(list).to_string()),
            None,
            cx,
        );
        cx.spawn(async move |_| done.await.map(drop))
    }
}

/// Takes the long-press actions away.
pub fn clear_actions(cx: &mut App) -> Task<Result<(), Error>> {
    set_actions(&[], cx)
}

/// Sets the number on the icon (0 clears it). The Mac's Dock, Linux's launcher (Unity LauncherEntry), and the iPhone's icon, which shows it only while the person
/// has allowed badges to `parallax-notifications` (the question is that crate's).
pub fn set_badge(count: u32, cx: &mut App) -> Task<Result<(), Error>> {
    let done = bridge::call("set_badge", Some(count.to_string()), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Shows how far something is, from 0 to 1, on the taskbar button (Windows), the Dock icon (Mac) or Linux's launcher; `None` takes it away.
pub fn set_progress(
    fraction: Option<f32>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<(), Error>> {
    // NaN would survive `clamp` and stringify downstream; it means no progress.
    let argument = fraction
        .filter(|f| !f.is_nan())
        .map_or_else(String::new, |fraction| fraction.clamp(0., 1.).to_string());
    let done = bridge::call("set_progress", Some(argument), Some(window), cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Starts hearing the iPhone's long-press actions, also those that started the app: each is an [`OpenedBy::IconAction`] with
/// the action's name as the page, and runs the action. Android's come through the one way in (`links_opened`), the Mac's and
/// Windows' are GPUI's. Call it once at launch.
pub fn listen(cx: &mut App) -> Result<(), Error> {
    events::listen(None, cx, |name, json, cx| {
        let id = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|value| value.get("id")?.as_str().map(str::to_owned));
        if let (Some(id), "action") = (id, name) {
            deliver_app_opened(cx, AppOpened::new(OpenedBy::IconAction).page(id.clone()));
            if let Ok(action) = cx.build_action(&id, None) {
                cx.dispatch_action(&*action);
            }
        }
    })
}
