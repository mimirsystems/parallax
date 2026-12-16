//! Your app in the share sheet: text, links, pictures and files other apps share arrive as an [`AppOpened`] with
//! [`OpenedBy::SharedContent`]; [`shared_items`] reads what came. iPhone (a share extension) and Android (the
//! `SEND` and `SEND_MULTIPLE` intents). Nothing arrives on the other targets. Per target: README.md.

use parallax::AppOpened;
use serde_json::Value;

/// What a shared item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SharedKind {
    Text,
    /// A web link.
    Url,
    Image,
    Video,
    Audio,
    /// Any other file.
    File,
}

impl SharedKind {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "url" => Self::Url,
            "image" => Self::Image,
            "video" => Self::Video,
            "audio" => Self::Audio,
            "file" => Self::File,
            _ => return None,
        })
    }
}

/// One thing another app shared.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SharedItem {
    pub kind: SharedKind,
    /// The text or link; for a picture, video, sound or file the path of a copy the app owns (kept a day).
    pub value: String,
    pub mime_type: String,
    /// A file's name as the sender had it.
    pub name: Option<String>,
    /// A file's size in bytes.
    pub size: Option<u64>,
}

/// Why a share could not be read.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The opened event came with no share, or one this version cannot read.
    #[error("the app was not opened by a share, or its payload is unreadable")]
    NotAShare,
}

/// What `opened` (the [`OpenedBy::SharedContent`] event) carries, in the order shared.
pub fn shared_items(opened: &AppOpened) -> Result<Vec<SharedItem>, Error> {
    let payload = opened.payload.as_deref().ok_or(Error::NotAShare)?;
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(payload) else {
        return Err(Error::NotAShare);
    };
    Ok(list
        .iter()
        .filter_map(|item| {
            let text = |key: &str| item.get(key)?.as_str().map(str::to_owned);
            Some(SharedItem {
                kind: SharedKind::from_name(&text("kind")?)?,
                value: text("value")?,
                mime_type: text("mime_type").unwrap_or_default(),
                name: text("name"),
                size: item.get("size").and_then(Value::as_u64),
            })
        })
        .collect())
}

/// Call once at launch. On iPhone the share extension cannot hand the app what was shared, so this tells the app where to read it
/// from when the extension opens it; Android needs nothing. Call it before the handler of `parallax::on_app_opened` can run.
pub fn listen(cx: &mut parallax::gpui::App) {
    #[cfg(target_os = "ios")]
    parallax::set_payload_reader(cx, parallax::OpenedBy::SharedContent, apple::take);
    #[cfg(not(target_os = "ios"))]
    let _ = cx;
}

/// The Swift side (`apple/ReceiveShared.swift`).
#[cfg(target_os = "ios")]
mod apple {
    use std::ffi::{CStr, c_char};
    use std::sync::Mutex;

    unsafe extern "C" {
        /// Calls `give` once, with what the extension left (taking it away) or null.
        fn parallax_receive_shared_content_take(give: unsafe extern "C" fn(*const c_char));
    }

    static TAKEN: Mutex<Option<String>> = Mutex::new(None);

    unsafe extern "C" fn give(text: *const c_char) {
        // SAFETY: Swift passes a NUL-terminated string that lives through the call, or null.
        let text = (!text.is_null()).then(|| {
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned()
        });
        if let Ok(mut taken) = TAKEN.lock() {
            *taken = text;
        }
    }

    pub(crate) fn take() -> Option<String> {
        // SAFETY: `give` is called before this returns, on this thread.
        unsafe { parallax_receive_shared_content_take(give) };
        TAKEN.lock().ok()?.take()
    }
}
