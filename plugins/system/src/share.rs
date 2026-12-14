//! The share sheet.

use std::path::PathBuf;

use parallax::gpui::{App, Bounds, Pixels, SharedString, Task, Window};

use crate::pending::{self, Answer};
use crate::route::Drawn;
use crate::{Error, Item, fallback, native};

/// Something to share ([`share`]): text, a link and files, any of them.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Share {
    /// Text.
    pub text: Option<SharedString>,
    /// A link.
    pub url: Option<SharedString>,
    /// Files on disk.
    pub files: Vec<PathBuf>,
    /// The element it opened from, in window coordinates: where a popover points (iPad, macOS).
    pub anchor: Option<Bounds<Pixels>>,
}

impl Share {
    /// Nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shares text.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Shares a link.
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Shares a file.
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.files.push(path.into());
        self
    }

    /// Where a popover points.
    pub fn anchor(mut self, anchor: Bounds<Pixels>) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// The text and the link, one per line: what Copy puts on the clipboard and Email puts in the body.
    pub(crate) fn body(&self) -> String {
        [self.text.as_deref(), self.url.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// How a share ended.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShareOutcome {
    /// Handed to a target; its name where the OS tells: an iOS activity type, an Android component
    /// (`package/class`), a Windows app name, the fallback's "email".
    Shared {
        /// The target, when known.
        target: Option<SharedString>,
    },
    /// The fallback's Copy: text and link are on the clipboard.
    Copied,
    /// The person closed the sheet without sharing.
    Dismissed,
}

/// Shows the share sheet.
pub fn share(window: &mut Window, cx: &mut App, share: Share) -> Task<Result<ShareOutcome, Error>> {
    // Native on the web (`navigator.share`; share_plus's rule: what `canShare` refuses gets the fallback sheet),
    // iOS (UIActivityViewController), macOS (NSSharingServicePicker), Windows (the share window, win32.rs) and
    // Android's chooser (ACTION_SEND).
    pending::present(
        window,
        cx,
        Item::Share,
        move |drawn, token, window, cx| match drawn {
            Drawn::Native => native::share(token, window, cx, share),
            Drawn::Fallback => fallback::share(window, cx, token, share),
        },
        |answer| match answer {
            Answer::Share(outcome) => Some(outcome),
            _ => None,
        },
        ShareOutcome::Dismissed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_rows() {
        // (name, share, clipboard text)
        let rows = [
            (
                "text and link",
                Share::new().text("Hi").url("https://x.dev"),
                "Hi\nhttps://x.dev",
            ),
            (
                "link only",
                Share::new().url("https://x.dev"),
                "https://x.dev",
            ),
            (
                "an empty text is no line",
                Share::new().text("").url("https://x.dev"),
                "https://x.dev",
            ),
            ("files only", Share::new().file("/tmp/a"), ""),
        ];
        for (name, share, want) in rows {
            assert_eq!(share.body(), want, "{name}");
        }
    }
}
