//! Windows: hides the window from capture with `SetWindowDisplayAffinity` (Windows 10 2004), the call Expo makes with
//! `FLAG_SECURE` on Android.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

use parallax::gpui::Window;

use crate::{Answer, Error};

/// Nothing to close.
pub(crate) struct Open;

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: &Window,
) -> Result<Open, Error> {
    if name != "hide_from_capture" {
        return Err(Error::NotAvailable);
    }
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    let Ok(RawWindowHandle::Win32(handle)) = handle else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let affinity = if argument == Some("1") {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    // SAFETY: `hwnd` is the app's own window, and this is called on its thread.
    let set = unsafe { SetWindowDisplayAffinity(hwnd, affinity) };
    let _ = send.send(
        set.map(|()| "ok".into())
            .map_err(|error| Error::Failed(error.to_string())),
    );
    Ok(Open)
}
