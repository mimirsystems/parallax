//! A tray icon (the menu bar on a Mac, the notification area on Windows and most Linux desktops): an icon, a menu, a
//! small window beside it. Staying open with no window is GPUI's default: close the last window and the app runs on.
//! What the crate adds to an app, and each target's limits: README.md.

mod error;
mod geometry;
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    path = "desktop.rs"
)]
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    path = "unsupported.rs"
)]
mod tray;

pub use error::Error;
pub use geometry::{IconBounds, popup_bounds_beside};
pub use tray::Tray;

use parallax::AppAction;
use parallax::gpui::{App, Task};

/// The icon: RGBA, 8 bits a channel, `width * height * 4` bytes. 32 by 32 or larger; the OS scales it down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayImage {
    /// Red, green, blue, alpha, row by row.
    pub rgba: Vec<u8>,
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// A Mac draws a template image in the menu bar's own colour, from its alpha alone. Elsewhere ignored.
    pub is_template: bool,
}

/// One row of the tray's menu.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum TrayMenuItem {
    /// A row that can be chosen; [`TrayEvent::MenuItemChosen`] says `id` when it is.
    Item {
        /// What the event says.
        id: String,
        /// What the person reads.
        title: String,
        /// `false` greys it out.
        enabled: bool,
    },
    /// An [`AppAction`]: shown with its title, and when chosen the app is told it was opened by the tray
    /// (`AppOpened { by: OpenedBy::Tray, page: Some(action name) }`, through `parallax::on_app_opened`) and the action
    /// is dispatched. [`TrayEvent::MenuItemChosen`] is not sent for it.
    Action(AppAction),
    /// A line between rows.
    Separator,
}

impl TrayMenuItem {
    /// A row for `action`.
    pub fn action(action: AppAction) -> Self {
        TrayMenuItem::Action(action)
    }

    /// An enabled row.
    pub fn item(id: impl Into<String>, title: impl Into<String>) -> Self {
        TrayMenuItem::Item {
            id: id.into(),
            title: title.into(),
            enabled: true,
        }
    }
}

/// What to show.
#[derive(Clone, Debug)]
pub struct TrayConfig {
    /// The icon.
    pub image: TrayImage,
    /// The text on hover, where the OS has it.
    pub tooltip: Option<String>,
    /// The menu: shown on a right click on Windows and Linux, a click on a Mac. Empty for none.
    pub menu: Vec<TrayMenuItem>,
}

/// Which mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrayButton {
    /// The primary button.
    Left,
    /// The secondary button.
    Right,
    /// The wheel's.
    Middle,
}

/// Something happened to the tray. Arrives on the main thread.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TrayEvent {
    /// The icon was clicked (on release). `icon` is where it is, when the OS says (Linux's does not).
    Clicked {
        /// Which button.
        button: TrayButton,
        /// The icon's place on screen.
        icon: Option<IconBounds>,
    },
    /// The icon was double clicked (Windows).
    DoubleClicked {
        /// Which button.
        button: TrayButton,
        /// The icon's place on screen.
        icon: Option<IconBounds>,
    },
    /// A row of the menu was chosen.
    MenuItemChosen {
        /// The row's `id`.
        id: String,
    },
}

/// Puts the icon in the tray and calls `on_event` for what happens to it, on the main thread. The icon goes when the
/// returned [`Tray`] is dropped. One at a time: a second call before then answers [`Error::AlreadyShown`]. Call it once
/// the app is running (macOS refuses earlier).
pub fn show_tray_icon(
    config: TrayConfig,
    on_event: impl FnMut(TrayEvent, &mut App) + 'static,
    cx: &mut App,
) -> Task<Result<Tray, Error>> {
    Task::ready(Tray::show(config, on_event, cx))
}
