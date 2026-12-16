//! The OS's sign-in browser: one file per target, with the same `redirect_uri` and `open`.
//!
//! | | Browser | The redirect is caught by |
//! |---|---|---|
//! | iPhone, Mac | `ASWebAuthenticationSession` | the session, by the app's scheme |
//! | Android | a Custom Tab | the app's link, given to [`finish_with_link`](crate::finish_with_link) |
//! | Windows, Linux | the default browser | a one-shot server on `127.0.0.1` |

#[cfg_attr(target_vendor = "apple", path = "browser/apple.rs")]
#[cfg_attr(target_os = "android", path = "browser/android.rs")]
#[cfg_attr(any(windows, target_os = "linux"), path = "browser/loopback.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        windows,
        target_os = "linux"
    )),
    path = "browser/unsupported.rs"
)]
mod platform;

#[cfg(target_os = "android")]
pub use platform::finish_with_link;
pub(crate) use platform::{Redirect, open};
