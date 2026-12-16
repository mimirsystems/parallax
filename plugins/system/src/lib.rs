//! Native OS UI for Parallax apps (docs/system.md): alerts, action sheets, popup and context menus, the app's
//! menu bar, date, file, image and colour pickers and the share sheet, each one function that is the same on every
//! OS. [`route`] says per item and target whether the OS draws it (`Native`), a Parallax widget stands in
//! (`Fallback`), or neither exists yet (`Unsupported`); one table decides it ([`route`]'s `ROUTES`).
//!
//! ```ignore
//! parallax::widgets::init(cx);
//! parallax_system::init(cx); // after the widgets: fallbacks draw with them
//! let answer = parallax_system::alert(window, cx, Alert::new("Delete the file?")
//!     .button(AlertButton::cancel("Cancel"))
//!     .button(AlertButton::destructive("Delete")));
//! cx.spawn(async move |_| match answer.await { Ok(Some(1)) => delete(), _ => {} }).detach();
//! ```
//!
//! Every presenting call takes the window it shows over and answers once through its `Task`: a choice, or `None`
//! (an empty list) when the person dismissed it. One presentation at a time: a second call while one is up answers
//! [`Error::Busy`]. Fallbacks need the window's root view to be a [`parallax::widgets::Root`] and a theme set.

#![warn(missing_docs)]

mod alert;
mod android;
mod colour;
mod date;
mod error;
mod fallback;
mod files;
#[cfg(target_os = "ios")]
mod ios;
mod macos;
mod menu;
mod native;
mod pending;
mod route;
mod share;
mod unsupported;
mod web;
mod win32;

pub use alert::{ActionSheet, Alert, AlertButton, ButtonRole, action_sheet, alert};
pub use colour::{ColourPick, pick_colour};
pub use date::{DateMode, DatePick, MINUTE_INTERVALS, pick_date};
pub use error::Error;
pub use files::{
    FilePick, FileSource, ImageKinds, ImagePick, PickedFile, SaveFile, SavedFile, pick_files,
    pick_images, save_file,
};
pub use menu::{
    AppMenuBar, MenuItemId, NativeContextMenu, NativeContextMenuExt, NativeMenuItem, popup_menu,
    set_app_menus,
};
pub use route::{Item, Route, route};
pub use share::{Share, ShareOutcome, share};

use parallax::gpui::App;

/// Sets the plugin up once per app, after `parallax::widgets::init` and before a window opens: where the alert
/// route is `Fallback` (Linux, the web), GPUI's own `window.prompt` shows the widgets' alert dialog too, and the layer
/// fallback menus open in joins every widgets `Root`.
pub fn init(cx: &mut App) {
    fallback::init(cx);
    menu::install_overlay_presenter(cx);
}
