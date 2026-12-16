//! Location: where the device is, once ([`current`]) or as it moves while the app is open ([`watch`]). CoreLocation on iPhone
//! and Mac, Android's `LocationManager`, the Geolocator on Windows, the desktop portal on Linux; the web answers
//! [`Error::NotAvailable`]. When the app is closed: `parallax-background-location`. Per target: README.md.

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

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parallax::gpui::{App, Task, Window};
use parallax_permissions::PermissionAnswer;
use serde_json::Value;

pub use error::Error;

/// How exactly the app needs to know. The person may grant less than asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Accuracy {
    /// About a city block: enough for weather and "near me" lists.
    Approximate,
    /// As exact as the device can: for maps and navigation.
    Precise,
}

impl Accuracy {
    fn word(self) -> &'static str {
        match self {
            Self::Approximate => "approximate",
            Self::Precise => "precise",
        }
    }
}

/// Where the device was.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Location {
    /// Degrees north of the equator.
    pub latitude: f64,
    /// Degrees east of Greenwich.
    pub longitude: f64,
    /// How far off the fix may be, in metres, where the OS says.
    pub accuracy: Option<f64>,
    /// Metres above sea level.
    pub altitude: Option<f64>,
    /// Metres per second.
    pub speed: Option<f64>,
    /// Degrees from due north, the way it is going.
    pub heading: Option<f64>,
    /// When the fix was made, where the OS says.
    pub time: Option<SystemTime>,
}

/// A `failed` event's text for a typed error: its native name and words, behind a `\u{1}` mark that tells it apart
/// from the plain text native code pushes. For crates that follow the person where this one does not, as
/// `parallax-background-location`.
pub fn failed_event_text(name: &str, words: &str) -> String {
    format!("\u{1}{name}\n{words}")
}

/// A `failed` event's native name and words: the marked form [`failed_event_text`] writes, or native plain text taken
/// whole (every line of it) as `failed`.
pub fn failed_event_parts(text: &str) -> (&str, &str) {
    text.strip_prefix('\u{1}')
        .and_then(|marked| marked.split_once('\n'))
        .unwrap_or(("failed", text))
}

/// A location from a native side's JSON (`latitude`, `longitude`, and any of `accuracy`, `altitude`, `speed`, `heading`, `time` in
/// milliseconds). For crates that follow the person where this one does not, as `parallax-background-location`.
pub fn location_from_json(json: &str) -> Result<Location, Error> {
    let value: Value = serde_json::from_str(json).map_err(|e| Error::Failed(e.to_string()))?;
    let number = |key: &str| value.get(key).and_then(Value::as_f64);
    let latitude = number("latitude").ok_or(Error::NoFix)?;
    let longitude = number("longitude").ok_or(Error::NoFix)?;
    // A native side's word is not a proof: out-of-range coordinates have no meaning, and a
    // negative or absurd `time` saturated to the epoch (or past the end of `SystemTime`).
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(Error::NoFix);
    }
    let time = number("time").and_then(|millis| {
        // No native clock reports past 9999-12-31; beyond that the value is malformed.
        if (0.0..=253_402_300_799_999.0).contains(&millis) {
            UNIX_EPOCH.checked_add(Duration::from_millis(millis as u64))
        } else {
            None
        }
    });
    Ok(Location {
        latitude,
        longitude,
        accuracy: number("accuracy"),
        altitude: number("altitude"),
        speed: number("speed"),
        heading: number("heading"),
        time,
    })
}

fn answer(
    name: &str,
    accuracy: Accuracy,
    window: &Window,
    cx: &mut App,
) -> Task<Result<PermissionAnswer, Error>> {
    let read = bridge::call(name, Some(accuracy.word().to_owned()), Some(window), cx);
    cx.spawn(async move |_| {
        let word = read.await?;
        PermissionAnswer::from_word(&word)
            .ok_or_else(|| Error::Failed(format!("the OS answered {word:?}")))
    })
}

/// What the person has said to location for this app, without asking.
pub fn permission(
    accuracy: Accuracy,
    window: &Window,
    cx: &mut App,
) -> Task<Result<PermissionAnswer, Error>> {
    answer("permission", accuracy, window, cx)
}

/// Asks the person to allow location while the app is open. The OS asks once; after a refusal
/// [`PermissionAnswer::Blocked`] says to send the person to `parallax_permissions::open_settings`. A person may grant less than
/// asked ([`PermissionAnswer::Limited`]: approximate where precise was asked).
pub fn ask_permission(
    accuracy: Accuracy,
    window: &Window,
    cx: &mut App,
) -> Task<Result<PermissionAnswer, Error>> {
    answer("ask_permission", accuracy, window, cx)
}

/// Where the device is now, once. Ask first: [`Error::NotAllowed`] otherwise.
pub fn current(accuracy: Accuracy, cx: &mut App) -> Task<Result<Location, Error>> {
    let read = bridge::call("current", Some(accuracy.word().to_owned()), None, cx);
    cx.spawn(async move |_| location_from_json(&read.await?))
}

/// Calls `handler` with each new fix, or with what went wrong, until [`stop`]. One watch for the app: a second call replaces
/// the first. Ask first.
pub fn watch(
    accuracy: Accuracy,
    cx: &mut App,
    mut handler: impl FnMut(Result<Location, Error>, &mut App) + 'static,
) -> Result<(), Error> {
    events::listen(None, cx, move |name, json, cx| match name {
        "location" => handler(location_from_json(json), cx),
        "failed" => {
            let (name, words) = failed_event_parts(json);
            handler(Err(Error::from_native(name, words.to_owned())), cx)
        }
        _ => {}
    })?;
    // A failed start (no provider, permission gone) reaches the handler as `failed`, as on Linux/Apple,
    // with its variant intact.
    let started = bridge::call("start", Some(accuracy.word().to_owned()), None, cx);
    cx.spawn(async move |_| {
        if let Err(error) = started.await {
            let (name, words) = error.native_name();
            events::push("failed", &failed_event_text(name, &words));
        }
    })
    .detach();
    Ok(())
}

/// Ends [`watch`].
pub fn stop(cx: &mut App) {
    bridge::call("stop", None, None, cx).detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    // (json, expected latitude, expected time millis)
    const CASES: &[(&str, Option<f64>, Option<u64>)] = &[
        (
            r#"{"latitude":51.5,"longitude":-0.12,"time":1000}"#,
            Some(51.5),
            Some(1000),
        ),
        (r#"{"latitude":90.0,"longitude":180.0}"#, Some(90.0), None),
        (r#"{"latitude":999.0,"longitude":0.0}"#, None, None),
        (r#"{"latitude":0.0,"longitude":-181.0}"#, None, None),
        (r#"{"longitude":0.0}"#, None, None),
        (
            r#"{"latitude":1.0,"longitude":2.0,"time":-1}"#,
            Some(1.0),
            None,
        ),
        (
            r#"{"latitude":1.0,"longitude":2.0,"time":1e30}"#,
            Some(1.0),
            None,
        ),
    ];

    #[test]
    fn location_json_is_validated() {
        for (json, latitude, millis) in CASES {
            let parsed = location_from_json(json);
            match latitude {
                Some(want) => {
                    assert_eq!(parsed.as_ref().map(|l| l.latitude), Ok(*want), "{json}");
                    let time = millis.map(|ms| UNIX_EPOCH + Duration::from_millis(ms));
                    assert_eq!(parsed.map(|l| l.time), Ok(time), "{json}");
                }
                None => assert_eq!(parsed, Err(Error::NoFix), "{json}"),
            }
        }
    }
}
