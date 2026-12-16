//! Ask the person to prove it is them: Face ID, Touch ID or the passcode (iPhone, Mac), the biometric prompt (Android) and
//! Windows Hello. Linux and the web answer [`Error::NotAvailable`]. Per target: README.md.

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

/// What the person is asked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Sensor {
    /// A fingerprint.
    Fingerprint,
    /// A face.
    Face,
    /// An iris.
    Iris,
    /// Windows Hello, whatever it is set to.
    WindowsHello,
    /// No sensor, or the OS does not say which.
    Unknown,
}

/// What the device can check with now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Status {
    /// The kind of sensor.
    pub sensor: Sensor,
    /// A finger or face is enrolled (Windows: Hello is set up).
    pub enrolled: bool,
    /// The device has a passcode, PIN or pattern.
    pub passcode: bool,
}

fn call(
    name: &str,
    argument: Option<String>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::call(name, argument.as_deref(), send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the check never answered".into())))
    })
}

/// What the device can check with now.
pub fn status(window: &Window, cx: &mut App) -> Task<Result<Status, Error>> {
    let read = call("status", None, window, cx);
    cx.spawn(async move |_| {
        let text = read.await?;
        let mut parts = text.split(',');
        let sensor = match parts.next() {
            Some("fingerprint") => Sensor::Fingerprint,
            Some("face") => Sensor::Face,
            Some("iris") => Sensor::Iris,
            Some("hello") => Sensor::WindowsHello,
            _ => Sensor::Unknown,
        };
        let mut flag = || parts.next() == Some("true");
        Ok(Status {
            sensor,
            enrolled: flag(),
            passcode: flag(),
        })
    })
}

/// Shows the OS's prompt with `reason` (what the app does once the person is verified: "Unlock your notes"). With
/// `allow_passcode` the device's passcode may stand in for the face or finger; Windows Hello always may (its PIN).
///
/// The answer is [`Error::CancelledByPerson`] when the prompt was closed, [`Error::NotSetUp`] where nothing can check, and
/// [`Error::NotRecognised`] after too many misses. A single miss only shows in the prompt.
pub fn authenticate(
    reason: &str,
    allow_passcode: bool,
    window: &Window,
    cx: &mut App,
) -> Task<Result<(), Error>> {
    let argument = format!("{}\n{reason}", if allow_passcode { 1 } else { 0 });
    let read = call("authenticate", Some(argument), window, cx);
    cx.spawn(async move |_| read.await.map(drop))
}
