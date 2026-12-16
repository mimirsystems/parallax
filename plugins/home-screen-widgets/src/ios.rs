//! iOS: the crate's Swift (apple/app/ParallaxHomeScreenWidgets.swift) writes a kind's drawings into the App Group and
//! has WidgetKit reload its timelines; parallax-os-surfaces' extension reads them.

use std::ffi::{CString, c_char};

use crate::Error;

// apple/app/ParallaxHomeScreenWidgets.swift. Strings are NUL-terminated UTF-8, borrowed for the call.
unsafe extern "C" {
    fn parallax_home_screen_widgets_write(kind: *const c_char, json: *const c_char) -> bool;
}

/// `text` for C. A NUL would cut it silently — a kind written under a truncated name
/// while the caller is told it succeeded — so it is an error, never a truncation.
fn c_string(text: &str) -> Result<CString, Error> {
    CString::new(text).map_err(|_| Error::Os("text with a NUL byte cannot go to the OS".into()))
}

pub fn write(kind: &str, json: &str) -> Result<(), Error> {
    let (kind, json) = (c_string(kind)?, c_string(json)?);
    // SAFETY: the strings live for the call; Swift copies them.
    match unsafe { parallax_home_screen_widgets_write(kind.as_ptr(), json.as_ptr()) } {
        true => Ok(()),
        false => Err(Error::Os(
            "no App Group, or the file could not be written (see the device log)".into(),
        )),
    }
}
