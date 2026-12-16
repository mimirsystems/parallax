//! iPhone and Mac: `WebAuthSession.swift` (ported from expo-web-browser), a C function pair linked by cargo-parallax.

use std::ffi::{CStr, CString, c_char, c_void};

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

use crate::Error;

/// How the session ended (`WebAuthSession.swift`): 0 the redirect, 1 cancelled, 2 failed.
type Done = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, i32);

unsafe extern "C" {
    /// A handle for `parallax_web_sign_in_cancel`, or 0 when the session did not start (`done` has been called).
    fn parallax_web_sign_in_start(
        url: *const c_char,
        scheme: *const c_char,
        ephemeral: bool,
        context: *mut c_void,
        done: Done,
    ) -> isize;
    fn parallax_web_sign_in_cancel(handle: isize);
}

pub(crate) struct Redirect {
    scheme: String,
}

impl Redirect {
    pub(crate) fn prepare(app_scheme: &str) -> Result<Self, Error> {
        Ok(Self {
            scheme: app_scheme.to_owned(),
        })
    }

    pub(crate) fn uri(&self) -> String {
        format!("{}:/oauth", self.scheme)
    }
}

/// Cancels the sheet when the task is dropped.
struct Open(isize);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: a handle Swift gave; cancelling one that ended already does nothing.
        unsafe { parallax_web_sign_in_cancel(self.0) };
    }
}

/// Called by Swift once, on the main thread.
unsafe extern "C" fn done(
    context: *mut c_void,
    url: *const c_char,
    message: *const c_char,
    status: i32,
) {
    // SAFETY: `context` is the box leaked in `open`, and Swift calls this once per session.
    let send = unsafe { Box::from_raw(context.cast::<oneshot::Sender<Result<String, Error>>>()) };
    let text = |pointer: *const c_char| match pointer.is_null() {
        true => String::new(),
        // SAFETY: Swift passes a NUL-terminated string that lives through this call.
        false => unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned(),
    };
    let answer = match status {
        0 => Ok(text(url)),
        1 => Err(Error::Cancelled),
        _ => Err(Error::Failed(text(message))),
    };
    // The task may be gone already.
    send.send(answer).ok();
}

pub(crate) fn open(
    redirect: Redirect,
    url: String,
    ephemeral: bool,
    _window: &Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let (Ok(url), Ok(scheme)) = (CString::new(url), CString::new(redirect.scheme)) else {
        return Task::ready(Err(Error::Failed("the address holds a NUL".into())));
    };
    let (send, answer) = oneshot::channel();
    let context = Box::into_raw(Box::new(send)).cast::<c_void>();
    // SAFETY: both strings are NUL-terminated and live through the call; `context` is reclaimed by `done` exactly once.
    let handle = unsafe {
        parallax_web_sign_in_start(url.as_ptr(), scheme.as_ptr(), ephemeral, context, done)
    };
    let open = (handle != 0).then_some(Open(handle));
    cx.spawn(async move |_| {
        let _open = open;
        answer.await.unwrap_or(Err(Error::Cancelled))
    })
}
