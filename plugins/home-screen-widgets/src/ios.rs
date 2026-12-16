//! iOS: the crate's Swift (apple/app/ParallaxHomeScreenWidgets.swift) writes a kind's drawings into the App Group and
//! has WidgetKit reload its timelines; parallax-os-surfaces' extension reads them.

use std::ffi::{CString, c_char};

use crate::Error;

// apple/app/ParallaxHomeScreenWidgets.swift. Strings are NUL-terminated UTF-8, borrowed for the call.
unsafe extern "C" {
    fn parallax_home_screen_widgets_write(kind: *const c_char, json: *const c_char) -> bool;
}

/// `text` for C, cut at a NUL (JSON and ids never hold one).
fn c_string(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

pub fn write(kind: &str, json: &str) -> Result<(), Error> {
    let (kind, json) = (c_string(kind), c_string(json));
    // SAFETY: the strings live for the call; Swift copies them.
    match unsafe { parallax_home_screen_widgets_write(kind.as_ptr(), json.as_ptr()) } {
        true => Ok(()),
        false => Err(Error::Os(
            "no App Group, or the file could not be written (see the device log)".into(),
        )),
    }
}
