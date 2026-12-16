//! What device and OS an app runs on, the person's languages, and whether the device is online. Nothing here asks the
//! person for anything; Android's network check needs `ACCESS_NETWORK_STATE`, which is never asked (README.md).

mod error;
mod types;

#[cfg_attr(target_vendor = "apple", path = "platform/apple.rs")]
#[cfg_attr(target_os = "android", path = "platform/android.rs")]
#[cfg_attr(target_family = "wasm", path = "platform/web.rs")]
#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        target_family = "wasm",
        windows,
        target_os = "linux"
    )),
    path = "platform/unsupported.rs"
)]
mod platform;

pub use error::Error;
pub use types::{Connection, DeviceInfo, NetworkStatus, Os};

use parallax::gpui::{App, Task};

/// Runs `work` where it may block: the background pool. Android's Java is called on the main thread and a browser has
/// no threads, so there it answers at once.
fn run<T: Send + 'static>(cx: &App, work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    #[cfg(any(target_os = "android", target_family = "wasm"))]
    {
        let _ = cx;
        Task::ready(work())
    }
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    cx.background_executor().spawn(async move { work() })
}

/// The device, its OS and the person's languages. Call it on the main thread.
pub fn device_info(cx: &App) -> Task<Result<DeviceInfo, Error>> {
    run(cx, platform::device_info)
}

/// Whether the device is online, and how it is connected, now. It does not watch: ask again when it matters.
pub fn network_status(cx: &App) -> Task<Result<NetworkStatus, Error>> {
    run(cx, platform::network_status)
}
