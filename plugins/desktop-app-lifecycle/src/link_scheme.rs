//! One file per target, with the same `register`, `unregister` and `is_registered`.

#[cfg_attr(windows, path = "link_scheme/windows.rs")]
#[cfg_attr(target_os = "linux", path = "link_scheme/linux.rs")]
#[cfg_attr(
    not(any(windows, target_os = "linux")),
    path = "link_scheme/unsupported.rs"
)]
mod platform;

pub(crate) use platform::{is_registered, register, unregister};
