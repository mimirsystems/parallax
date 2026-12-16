//! iPhone and Mac: `AppleSignIn.swift` (ported from expo-apple-authentication), a C function linked by cargo-parallax.

use std::ffi::{CStr, CString, c_char, c_void};

use parallax::gpui::Window;

use crate::{Account, Answer, AppleScope, Error, Request};

/// `(context, json, error name, error words)`: the json when it worked, else the name and the words.
type Done = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *const c_char);

unsafe extern "C" {
    /// Shows the sheet. `scopes` is a bit set (1 name, 2 email); `nonce` may be null; `done` is called once, on the
    /// main thread.
    fn parallax_apple_sign_in(scopes: i32, nonce: *const c_char, context: *mut c_void, done: Done);
}

/// Nothing to close: the sheet answers or the person closes it.
pub(crate) struct Open;

/// Called by Swift once.
unsafe extern "C" fn done(
    context: *mut c_void,
    json: *const c_char,
    name: *const c_char,
    words: *const c_char,
) {
    // SAFETY: `context` is the box leaked in `sign_in`, and Swift calls this once per sheet.
    let send = unsafe { Box::from_raw(context.cast::<Answer<Account>>()) };
    let text = |pointer: *const c_char| match pointer.is_null() {
        true => String::new(),
        // SAFETY: Swift passes NUL-terminated strings that live through this call.
        false => unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned(),
    };
    let answer = match json.is_null() {
        false => Account::from_json(&text(json)),
        true => Err(Error::from_native(&text(name), text(words))),
    };
    // The task may be gone already.
    send.send(answer).ok();
}

pub(crate) fn sign_in(
    request: &Request,
    send: Answer<Account>,
    _window: &Window,
) -> Result<Open, Error> {
    let scopes = request.apple_scopes.iter().fold(0, |bits, scope| {
        bits | match scope {
            AppleScope::FullName => 1,
            AppleScope::Email => 2,
        }
    });
    let nonce = request
        .nonce
        .as_deref()
        .map(CString::new)
        .transpose()
        .map_err(|_| Error::Failed("the nonce holds a NUL".into()))?;
    let context = Box::into_raw(Box::new(send)).cast::<c_void>();
    // SAFETY: the nonce is NUL-terminated or null and lives through the call (Swift copies it); `context` is reclaimed by
    // `done` exactly once.
    unsafe {
        parallax_apple_sign_in(
            scopes,
            nonce.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
            context,
            done,
        )
    };
    Ok(Open)
}

pub(crate) fn sign_out(send: Answer<()>, _window: &Window) -> Result<Open, Error> {
    // Apple keeps the person's choice in Settings, not in the app.
    send.send(Ok(())).ok();
    Ok(Open)
}
