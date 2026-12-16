//! Secrets: a string under a key, in the OS's keychain. One file per target, with the same `set`, `get` and `remove`.
//! Android's is `android` below: its calls are made on the main thread, so they answer at once.

#[cfg(target_os = "android")]
pub(crate) mod android;
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
mod keychain;
#[cfg(target_family = "wasm")]
mod unsupported;

use parallax::gpui::{App, Task};

use crate::Error;
use crate::error::{check_app_id, check_key};

#[cfg(not(any(target_os = "android", target_family = "wasm")))]
use keychain as platform;
#[cfg(target_family = "wasm")]
use unsupported as platform;

/// Android: Java is called on the main thread, where this runs.
#[cfg(target_os = "android")]
mod platform {
    use super::*;
    pub(crate) fn set(_app_id: &str, key: &str, value: &str, _cx: &App) -> Task<Result<(), Error>> {
        Task::ready(android::set(key, value))
    }
    pub(crate) fn get(_app_id: &str, key: &str, _cx: &App) -> Task<Result<Option<String>, Error>> {
        Task::ready(android::get(key))
    }
    pub(crate) fn remove(_app_id: &str, key: &str, _cx: &App) -> Task<Result<(), Error>> {
        Task::ready(android::remove(key))
    }
}

/// A secret under `key` for the app named `app_id`, replacing what was there. Call it on the main thread.
pub fn set_secret(app_id: &str, key: &str, value: &str, cx: &App) -> Task<Result<(), Error>> {
    match check_app_id(app_id).and_then(|()| check_key(key)) {
        Ok(()) => platform::set(app_id, key, value, cx),
        Err(error) => Task::ready(Err(error)),
    }
}

/// The secret under `key`, `None` when there is none.
pub fn get_secret(app_id: &str, key: &str, cx: &App) -> Task<Result<Option<String>, Error>> {
    match check_app_id(app_id).and_then(|()| check_key(key)) {
        Ok(()) => platform::get(app_id, key, cx),
        Err(error) => Task::ready(Err(error)),
    }
}

/// Deletes the secret under `key`.
pub fn remove_secret(app_id: &str, key: &str, cx: &App) -> Task<Result<(), Error>> {
    match check_app_id(app_id).and_then(|()| check_key(key)) {
        Ok(()) => platform::remove(app_id, key, cx),
        Err(error) => Task::ready(Err(error)),
    }
}
