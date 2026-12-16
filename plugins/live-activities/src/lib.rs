//! Live Activities: what the app is doing right now, on the iPhone's lock screen and in its Dynamic Island, drawn by
//! the OS while the app is closed. The app describes each region as a [`Surface`] in Rust; this crate's renderer
//! extension (apple/extension, declared in Cargo.toml) draws them with SwiftUI. Started, updated and ended from the
//! app, or by the app's server through push tokens (docs in README.md).
//!
//! The ActivityKit side is ported from Prism (0xtlt/prismsdk @ d8dad48, third_party/prism/): `ActivityContent`'s
//! regions and keys from crates/prism-core/src/surfaces.rs, the Swift in apple/.

pub mod surface;

#[cfg(any(target_os = "ios", target_os = "android"))]
mod bridge;
// One module per target, each with `init`, `available`, `start`, `update` and `end`.
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(
    not(any(target_os = "ios", target_os = "android")),
    path = "unsupported.rs"
)]
mod platform;

use std::time::SystemTime;

use parallax::gpui::App;
use parallax::{AppOpened, OpenedBy};
use serde_json::{Map, Value, json};

pub use surface::{
    Align, Length, Surface, SurfaceColour, column, image, progress, row, symbol, text, timer,
};

/// ActivityKit's limit on an activity's attributes and content state together.
pub const PAYLOAD_LIMIT: usize = 4096;

/// A running Live Activity: the one [`start`] returned, or one a push or an earlier run started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActivityId(pub u64);

/// What a Live Activity shows. Every region is optional; iOS leaves an empty one blank.
#[derive(Clone, Debug, Default)]
pub struct ActivityContent {
    /// The lock screen and the banner.
    pub lock_screen: Option<Surface>,
    /// The Dynamic Island, compact: left of the camera.
    pub compact_leading: Option<Surface>,
    /// The Dynamic Island, compact: right of the camera.
    pub compact_trailing: Option<Surface>,
    /// The Dynamic Island when several activities share it.
    pub minimal: Option<Surface>,
    /// The Dynamic Island, expanded (a long press).
    pub expanded_leading: Option<Surface>,
    pub expanded_trailing: Option<Surface>,
    pub expanded_center: Option<Surface>,
    pub expanded_bottom: Option<Surface>,
    /// The URL a tap outside a button opens the app on.
    pub link: Option<String>,
    /// The lock screen's background, and the island's keyline.
    pub tint: Option<SurfaceColour>,
    /// After this the OS marks the content as out of date.
    pub stale_after: Option<SystemTime>,
    /// One line a screen reader says for it, and the notification's title on Android.
    pub summary: String,
    /// Android 16's Live Update: the notification shows this track (the platform's `ProgressStyle`) instead of the
    /// lock-screen surface, and is promoted to the status bar and lock screen. Below Android 16 an activity with one
    /// is `Error::NotAvailable`. iOS ignores it.
    pub progress_track: Option<ProgressTrack>,
}

/// A Live Update's progress bar: a value out of the segments' total, the segments' colours and points on it.
#[derive(Clone, Debug, Default)]
pub struct ProgressTrack {
    pub progress: u32,
    /// The bar moves by itself, the value unknown.
    pub indeterminate: bool,
    /// The part not reached yet is drawn paler.
    pub styled_by_progress: bool,
    /// (length, colour) of each part, in order; their lengths add up to the bar's maximum (100 without any).
    pub segments: Vec<(u32, Option<SurfaceColour>)>,
    /// (position, colour) of each mark on the bar.
    pub points: Vec<(u32, Option<SurfaceColour>)>,
}

impl ProgressTrack {
    /// The JSON LiveUpdates.java reads (`v`, `i`, `sp`, `sg`, `pt`).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn to_json(&self) -> String {
        let marks = |marks: &[(u32, Option<SurfaceColour>)]| -> Vec<Value> {
            marks
                .iter()
                .map(|(at, colour)| json!([at, colour.map(|c| c.light_hex())]))
                .collect()
        };
        json!({
            "v": self.progress,
            "i": self.indeterminate,
            "sp": self.styled_by_progress,
            "sg": marks(&self.segments),
            "pt": marks(&self.points),
        })
        .to_string()
    }
}

impl ActivityContent {
    /// The compact JSON the renderer reads (Prism's `ActivityContent::to_json` keys), `kind`'s in its buttons.
    pub fn to_json(&self, kind: &str) -> String {
        let mut doc = Map::new();
        for (key, region) in [
            ("ls", &self.lock_screen),
            ("cl", &self.compact_leading),
            ("ct", &self.compact_trailing),
            ("mn", &self.minimal),
            ("el", &self.expanded_leading),
            ("et", &self.expanded_trailing),
            ("ec", &self.expanded_center),
            ("eb", &self.expanded_bottom),
        ] {
            if let Some(surface) = region {
                doc.insert(key.into(), surface.to_json(kind));
            }
        }
        if let Some(link) = &self.link {
            doc.insert("l".into(), json!(link));
        }
        if let Some(tint) = self.tint {
            doc.insert("tn".into(), tint.to_json());
        }
        doc.insert("sm".into(), json!(self.summary));
        Value::Object(doc).to_string()
    }

    /// The bytes ActivityKit counts for this content with an activity of `kind` (Prism's `payload_size`): the content
    /// state, its JSON escaped in a string, and the attributes.
    pub fn payload_size(&self, kind: &str) -> usize {
        let escaped = |text: &str| json!(text).to_string().len();
        escaped(&self.to_json(kind)) + escaped(kind) + r#"{"json":}{"kind":}"#.len()
    }

    #[cfg(target_os = "ios")]
    pub(crate) fn stale_seconds(&self) -> f64 {
        self.stale_after
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0.0, |since| since.as_secs_f64())
    }
}

/// A token the app's server sends Live Activity pushes to (APNs, `liveactivity` push type), in hex.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushToken {
    /// Updates and ends one activity.
    Activity {
        id: ActivityId,
        kind: String,
        token: String,
    },
    /// Starts activities with no app running (iOS 17.2 and later).
    StartActivities { token: String },
}

#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    #[error(
        "Live Activities are not available here (iPhone with iOS 16.2, Android 8; a progress track needs Android 16)"
    )]
    NotAvailable,
    #[error(
        "Live Activities, or on Android notifications, are turned off for this app in Settings"
    )]
    TurnedOff,
    #[error("the activity's content is {bytes} bytes; ActivityKit allows {PAYLOAD_LIMIT}")]
    TooLarge { bytes: usize },
    #[error("the OS refused to start the activity (see the device log)")]
    Refused,
    #[error("Live Activities need `parallax_live_activities::init` at launch")]
    NotStarted,
    /// Android: the call into Java failed, or the app has no Activity yet (see README).
    #[error("Android: {0}")]
    Os(String),
}

/// At launch: picks up activities started by a push or an earlier run, runs surface buttons' actions (presses that
/// came before wait for it), and hands push tokens to `on_push_token` (iOS only).
pub fn init(cx: &mut App, on_push_token: impl Fn(PushToken, &mut App) + 'static) {
    platform::init(cx, on_push_token);
}

/// Whether the app can start Live Activities now: iOS's Live Activities, or Android's notifications, are on.
pub fn available() -> bool {
    platform::available()
}

/// Starts a Live Activity of `kind` (the app's own name for it, `"delivery"`). With `push_updates` its token comes to
/// `init`'s `on_push_token`, and the app's server can update and end it (iOS; needs the `aps-environment`
/// entitlement).
pub fn start(
    kind: &str,
    content: &ActivityContent,
    push_updates: bool,
) -> Result<ActivityId, Error> {
    let json = fit(kind, content)?;
    platform::start(kind, &json, content, push_updates)
}

/// Shows `content` in a running activity; nothing when it ended.
pub fn update(id: ActivityId, kind: &str, content: &ActivityContent) -> Result<(), Error> {
    let json = fit(kind, content)?;
    platform::update(id, &json, content)
}

/// Ends an activity, showing `last` until the OS removes it (`immediately`: at once; otherwise up to four hours).
pub fn end(
    id: ActivityId,
    kind: &str,
    last: Option<&ActivityContent>,
    immediately: bool,
) -> Result<(), Error> {
    let json = last.map(|content| fit(kind, content)).transpose()?;
    platform::end(id, json.as_deref(), last, immediately)
}

/// A surface button named `action` was pressed, the app running with or without a window: the press comes in the one
/// way in (`AppOpened { by: Widget, page: <action name> }`, `payload` when not empty), and the action, built by name,
/// is dispatched.
#[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
pub(crate) fn button_pressed(action: &str, payload: String, cx: &mut App) {
    let opened = AppOpened::new(OpenedBy::Widget).page(action);
    let opened = match payload.is_empty() {
        true => opened,
        false => opened.payload(payload),
    };
    parallax::deliver_app_opened(cx, opened);
    match cx.build_action(action, None) {
        Ok(built) => cx.dispatch_action(built.as_ref()),
        Err(error) => log::warn!("surface button: no action {action}: {error}"),
    }
}

/// `content`'s JSON, when it fits ActivityKit's limit.
fn fit(kind: &str, content: &ActivityContent) -> Result<String, Error> {
    let bytes = content.payload_size(kind);
    match bytes <= PAYLOAD_LIMIT {
        true => Ok(content.to_json(kind)),
        false => Err(Error::TooLarge { bytes }),
    }
}
