//! iOS: the buttons' App Intent (apple/app/shared/ParallaxSurfaceAction.swift) runs in the app's process; its runner
//! (apple/app/ParallaxSurfaceButtons.swift) hands each press here, on the main thread.

use std::ffi::{CStr, c_char};

// apple/app/ParallaxSurfaceButtons.swift.
unsafe extern "C" {
    fn parallax_os_surfaces_listen();
}

pub fn listen() {
    // SAFETY: no arguments; called on the main thread, as its contract asks.
    unsafe { parallax_os_surfaces_listen() };
}

/// # Safety
/// `text` is null or a NUL-terminated string that lives for the call.
unsafe fn text(text: *const c_char) -> Option<String> {
    // SAFETY: the function's contract.
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

/// A surface button was pressed (`crate::press`).
///
/// # Safety
/// The strings are null or NUL-terminated and live for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_os_surfaces_action(
    _kind: *const c_char,
    action: *const c_char,
    payload: *const c_char,
) {
    // SAFETY: the function's contract.
    let (Some(name), payload) = (unsafe { (text(action), text(payload)) }) else {
        return;
    };
    crate::press(name, payload.unwrap_or_default());
}
