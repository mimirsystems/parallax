//! Where an app keeps its files, per target.

use std::path::PathBuf;

use crate::Error;
use crate::error::check_app_id;

/// The app's own folders, made when first written to, never before.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AppFolders {
    /// What the app keeps: documents, databases. Backed up where the OS backs up.
    pub data: PathBuf,
    /// Settings files (see [`Settings`](crate::Settings)).
    pub config: PathBuf,
    /// What may be lost: the OS may clear it when space runs low.
    pub cache: PathBuf,
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn resolve(app_id: &str) -> Result<AppFolders, Error> {
    let under = |dir: Option<PathBuf>, what: &str| {
        dir.map(|dir| dir.join(app_id))
            .ok_or_else(|| Error::Failed(format!("no {what} folder")))
    };
    Ok(AppFolders {
        data: under(dirs::data_dir(), "data")?,
        config: under(dirs::config_dir(), "config")?,
        cache: under(dirs::cache_dir(), "cache")?,
    })
}

/// iOS: the app's sandbox, `$HOME/Library/...`.
#[cfg(target_os = "ios")]
fn resolve(app_id: &str) -> Result<AppFolders, Error> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| Error::Failed("no home folder".into()))?;
    let library = home.join("Library");
    Ok(AppFolders {
        data: library.join("Application Support").join(app_id),
        config: library
            .join("Application Support")
            .join(app_id)
            .join("config"),
        cache: library.join("Caches").join(app_id),
    })
}

/// Android: `getFilesDir()` and `getCacheDir()`, through Java.
#[cfg(target_os = "android")]
fn resolve(_app_id: &str) -> Result<AppFolders, Error> {
    let [files, cache] = crate::secrets::android::folders()?;
    Ok(AppFolders {
        config: files.join("config"),
        data: files,
        cache,
    })
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "linux",
    target_os = "ios",
    target_os = "android"
)))]
fn resolve(_app_id: &str) -> Result<AppFolders, Error> {
    Err(Error::NotAvailable)
}

/// The folders of the app named `app_id` (`com.example.notes`; the OS's own place on Android, which is already the
/// app's). Call it on the main thread: on Android it asks Java.
pub fn app_folders(app_id: &str) -> Result<AppFolders, Error> {
    check_app_id(app_id)?;
    resolve(app_id)
}
