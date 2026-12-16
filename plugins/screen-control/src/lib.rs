//! Screen controls: lock the rotation (Android), hide the window from screenshots and recordings (Android, Mac, Windows) and
//! keep the screen on (Android, iPhone). What a target cannot do answers [`Error::NotAvailable`]. Per target: README.md.

mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android", windows)),
    path = "unsupported.rs"
)]
mod backend;

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

pub use error::Error;

/// A native call's answer: the text it gave.
pub(crate) type Answer = oneshot::Sender<Result<String, Error>>;

/// How the screen may turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Orientation {
    /// Upright, and no turning.
    Portrait,
    /// Upside down, and no turning.
    PortraitReversed,
    /// On its side, home to the right, and no turning.
    Landscape,
    /// On its side, home to the left, and no turning.
    LandscapeReversed,
    /// Free again: as the person holds the phone and their rotation lock allows.
    Free,
}

impl Orientation {
    fn name(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::PortraitReversed => "portrait_reversed",
            Self::Landscape => "landscape",
            Self::LandscapeReversed => "landscape_reversed",
            Self::Free => "free",
        }
    }
}

fn call(name: &str, argument: &str, window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::call(name, Some(argument), send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the OS never answered".into())))
            .map(drop)
    })
}

/// Locks the window's rotation to `orientation` (Android), or frees it with [`Orientation::Free`].
pub fn lock_orientation(
    orientation: Orientation,
    window: &Window,
    cx: &mut App,
) -> Task<Result<(), Error>> {
    call("lock_orientation", orientation.name(), window, cx)
}

/// Hides the window's content from screenshots, screen recordings, casting and the app switcher's thumbnail
/// (`FLAG_SECURE` on Android, `WDA_EXCLUDEFROMCAPTURE` on Windows, `sharingType = none` on the Mac) or shows it again.
pub fn hide_from_capture(hide: bool, window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    call(
        "hide_from_capture",
        if hide { "1" } else { "0" },
        window,
        cx,
    )
}

/// Keeps the screen from dimming and locking while the app is in front, or lets it again.
pub fn keep_screen_on(on: bool, window: &Window, cx: &mut App) -> Task<Result<(), Error>> {
    call("keep_screen_on", if on { "1" } else { "0" }, window, cx)
}
