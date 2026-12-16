//! Windows: the scheme is a key under `HKEY_CURRENT_USER\Software\Classes`.
//!
//! Ported from tauri-apps/plugins-workspace plugins/deep-link/src/lib.rs @ e469f01 (`register`, `unregister`,
//! `is_registered`, Windows parts). Copyright 2019-2023 Tauri Programme within The Commons Conservancy. Apache-2.0 OR
//! MIT, used under Apache-2.0, see third_party/tauri/LICENSE-APACHE.

use windows_registry::{CLASSES_ROOT, CURRENT_USER, LOCAL_MACHINE};

use crate::Error;

fn exe() -> Result<String, Error> {
    let exe = std::env::current_exe().map_err(Error::failed)?;
    // `\\?\` paths are not what `shell\open\command` wants.
    Ok(exe
        .display()
        .to_string()
        .trim_start_matches(r"\\?\")
        .to_owned())
}

pub(crate) fn register(app_id: &str, _app_name: &str, scheme: &str) -> Result<(), Error> {
    let key_base = format!("Software\\Classes\\{scheme}");
    let exe = exe()?;
    let key = CURRENT_USER.create(&key_base).map_err(Error::failed)?;
    key.set_string("", format!("URL:{app_id} protocol"))
        .map_err(Error::failed)?;
    key.set_string("URL Protocol", "").map_err(Error::failed)?;
    let icon = CURRENT_USER
        .create(format!("{key_base}\\DefaultIcon"))
        .map_err(Error::failed)?;
    icon.set_string("", format!("{exe},0"))
        .map_err(Error::failed)?;
    let command = CURRENT_USER
        .create(format!("{key_base}\\shell\\open\\command"))
        .map_err(Error::failed)?;
    command
        .set_string("", format!("\"{exe}\" \"%1\""))
        .map_err(Error::failed)
}

/// A scheme an installer registered for the whole machine needs admin rights to go.
pub(crate) fn unregister(scheme: &str) -> Result<(), Error> {
    let path = format!("Software\\Classes\\{scheme}");
    if LOCAL_MACHINE.open(&path).is_ok() {
        LOCAL_MACHINE.remove_tree(&path).map_err(Error::failed)?;
    }
    if CURRENT_USER.open(&path).is_ok() {
        CURRENT_USER.remove_tree(&path).map_err(Error::failed)?;
    }
    Ok(())
}

pub(crate) fn is_registered(scheme: &str) -> Result<bool, Error> {
    let Ok(command) = CLASSES_ROOT.open(format!("{scheme}\\shell\\open\\command")) else {
        return Ok(false);
    };
    let registered = command.get_string("").map_err(Error::failed)?;
    Ok(registered == format!("\"{}\" \"%1\"", exe()?))
}
