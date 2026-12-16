//! Start at login, through `auto-launch` (MIT): a registry value on Windows, a launch agent on a Mac, an XDG autostart
//! file on Linux.

use crate::Error;

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn launcher(app_name: &str) -> Result<auto_launch::AutoLaunch, Error> {
    let exe = std::env::current_exe().map_err(Error::failed)?;
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name(app_name)
        .set_app_path(&exe.to_string_lossy())
        .build()
        .map_err(Error::failed)
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) fn set(app_name: &str, enabled: bool) -> Result<(), Error> {
    let launcher = launcher(app_name)?;
    match enabled {
        true => launcher.enable(),
        false => launcher.disable(),
    }
    .map_err(Error::failed)
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) fn is_set(app_name: &str) -> Result<bool, Error> {
    launcher(app_name)?.is_enabled().map_err(Error::failed)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) fn set(_app_name: &str, _enabled: bool) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) fn is_set(_app_name: &str) -> Result<bool, Error> {
    Err(Error::NotAvailable)
}
