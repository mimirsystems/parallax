//! One file per target, with the same `Lock` and `claim(app_id, sender)`.

#[cfg_attr(windows, path = "single_instance/windows.rs")]
#[cfg_attr(
    any(target_os = "macos", target_os = "linux"),
    path = "single_instance/unix.rs"
)]
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    path = "single_instance/unsupported.rs"
)]
mod platform;

pub(crate) use platform::{Lock, claim};
