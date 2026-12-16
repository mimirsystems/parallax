//! The one answer to "may the app" that every service crate gives, and a way to open the app's settings page. This crate
//! holds no permission's code: each service crate asks for its own, so an app carries only the questions it uses
//! (drafts/plans/0-10-crates.md, rule 1). Per target: README.md.

mod bridge;
mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    path = "unsupported.rs"
)]
mod backend;

use parallax::gpui::{App, Task};

pub use error::Error;

/// Whether the app may use something, and whether asking again can still change it. The states are permission_handler's,
/// named for what the app does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PermissionAnswer {
    /// Never asked: ask when the person is about to need it.
    NotAsked,
    /// Yes.
    Allowed,
    /// Yes, for now: the OS holds notifications quietly until the person keeps them (Apple's provisional).
    Provisional,
    /// Yes, for part of it: some photos, or an approximate place.
    Limited,
    /// No, this time. The OS will ask again if the app does.
    Refused,
    /// No, and the person cannot say yes: parental controls or a device policy.
    Restricted,
    /// No, and the OS will not ask again: send the person to [`open_settings`].
    Blocked,
}

impl PermissionAnswer {
    /// From the word a native side gives (`allowed`, `refused`, `blocked`, ...); `None` for any other.
    pub fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "not_asked" => Self::NotAsked,
            "allowed" => Self::Allowed,
            "provisional" => Self::Provisional,
            "limited" => Self::Limited,
            "refused" => Self::Refused,
            "restricted" => Self::Restricted,
            "blocked" => Self::Blocked,
            _ => return None,
        })
    }

    /// The app may use it now, fully or in part.
    pub fn may_use(self) -> bool {
        matches!(self, Self::Allowed | Self::Provisional | Self::Limited)
    }
}

/// Opens the app's own page in the OS's settings: where a [`PermissionAnswer::Blocked`] is undone. iPhone, Mac and Android; Windows,
/// Linux and the web answer [`Error::NotAvailable`].
pub fn open_settings(cx: &mut App) -> Task<Result<(), Error>> {
    let opened = bridge::call("open_settings", None, None, cx);
    cx.spawn(async move |_| opened.await.map(drop))
}
