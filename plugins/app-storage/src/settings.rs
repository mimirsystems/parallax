//! Settings: a string under a key, kept in a file (a `localStorage` item in a browser). Not `UserDefaults`, so Apple's
//! required-reason list for it stays out of the app.

#[cfg_attr(target_family = "wasm", path = "settings/web.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "settings/files.rs")]
mod backend;

use parallax::gpui::{App, Task};

use crate::Error;
use crate::error::{check_app_id, check_key};

/// The app's settings. Cheap to clone.
#[derive(Clone)]
pub struct Settings {
    backend: backend::Files,
}

/// Runs `work` where blocking is fine: the background pool, or at once in a browser (no threads).
fn run<T: Send + 'static>(cx: &App, work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    #[cfg(target_family = "wasm")]
    {
        let _ = cx;
        Task::ready(work())
    }
    #[cfg(not(target_family = "wasm"))]
    cx.background_executor().spawn(async move { work() })
}

impl Settings {
    /// The settings of the app named `app_id` (`com.example.notes`). Call it on the main thread: it finds the folders.
    pub fn open(app_id: &str) -> Result<Self, Error> {
        check_app_id(app_id)?;
        Ok(Settings {
            backend: backend::Files::open(app_id)?,
        })
    }

    /// The value under `key`, `None` when there is none.
    pub fn get(&self, key: &str, cx: &App) -> Task<Result<Option<String>, Error>> {
        let (backend, key) = (self.backend.clone(), key.to_owned());
        run(cx, move || check_key(&key).and_then(|()| backend.get(&key)))
    }

    /// Stores `value` under `key`, replacing what was there. A write is whole or not at all.
    pub fn set(&self, key: &str, value: &str, cx: &App) -> Task<Result<(), Error>> {
        let (backend, key, value) = (self.backend.clone(), key.to_owned(), value.to_owned());
        run(cx, move || {
            check_key(&key).and_then(|()| backend.set(&key, &value))
        })
    }

    /// Deletes `key`; nothing happens when there is none.
    pub fn remove(&self, key: &str, cx: &App) -> Task<Result<(), Error>> {
        let (backend, key) = (self.backend.clone(), key.to_owned());
        run(cx, move || {
            check_key(&key).and_then(|()| backend.remove(&key))
        })
    }

    /// Every key, in no particular order.
    pub fn keys(&self, cx: &App) -> Task<Result<Vec<String>, Error>> {
        let backend = self.backend.clone();
        run(cx, move || backend.keys())
    }
}
