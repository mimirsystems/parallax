//! iPhone and Mac: `Purchases.swift` (StoreKit 2, ported from Prism), C functions linked by cargo-parallax.

use std::ffi::{CStr, CString, c_char, c_void};

use parallax::gpui::Window;

use crate::{Answer, Error};

/// `(context, json, error name, error words)`: the json when it worked, else the name and the words.
type Done = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *const c_char);
/// `(json)`: what the person owns now.
type Event = unsafe extern "C" fn(*const c_char);

unsafe extern "C" {
    /// `products` (argument: product ids, one per line), `purchase` (argument: id, then a line with the account token or
    /// nothing), `owned` and `restore` (no argument). `done` is called once, on the main thread.
    fn parallax_purchases_call(
        name: *const c_char,
        argument: *const c_char,
        context: *mut c_void,
        done: Done,
    );
    /// Starts the stream of changes to what is owned; `event` is called on the main thread, until the app ends.
    fn parallax_purchases_watch(event: Event);
}

/// Nothing to close: StoreKit's sheet answers.
pub(crate) struct Open;

fn text(pointer: *const c_char) -> String {
    match pointer.is_null() {
        true => String::new(),
        // SAFETY: Swift passes NUL-terminated strings that live through the call.
        false => unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned(),
    }
}

/// Called by Swift once per call.
unsafe extern "C" fn done(
    context: *mut c_void,
    json: *const c_char,
    name: *const c_char,
    words: *const c_char,
) {
    // SAFETY: `context` is the box leaked in `call`, and Swift calls this once per call.
    let send = unsafe { Box::from_raw(context.cast::<Answer>()) };
    let answer = match json.is_null() {
        false => Ok(text(json)),
        true => Err(Error::from_native(&text(name), text(words))),
    };
    // The task may be gone already.
    send.send(answer).ok();
}

unsafe extern "C" fn event(json: *const c_char) {
    crate::push_event(&text(json));
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: &Window,
) -> Result<Open, Error> {
    let nul = |_| Error::Failed("the argument holds a NUL".into());
    let name = CString::new(name).map_err(nul)?;
    let argument = argument.map(CString::new).transpose().map_err(nul)?;
    let context = Box::into_raw(Box::new(send)).cast::<c_void>();
    // SAFETY: both strings are NUL-terminated (the argument or null) and live through the call, which copies them;
    // `context` is reclaimed by `done` exactly once.
    unsafe {
        parallax_purchases_call(
            name.as_ptr(),
            argument.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()),
            context,
            done,
        )
    };
    Ok(Open)
}

pub(crate) fn watch(_window: &Window) -> Result<(), Error> {
    // SAFETY: the callback is a plain function that outlives the app.
    unsafe { parallax_purchases_watch(event) };
    Ok(())
}
