//! Desktops and iPhone: GPUI's keychain (the Keychain, the Credential Manager, the Secret Service).

use parallax::gpui::{App, Task};

use crate::Error;

/// The keychain's item name: one per app and key.
fn url(app_id: &str, key: &str) -> String {
    format!("parallax-secret://{app_id}/{key}")
}

pub(crate) fn set(app_id: &str, key: &str, value: &str, cx: &App) -> Task<Result<(), Error>> {
    let write = cx.write_credentials(&url(app_id, key), app_id, value.as_bytes());
    cx.spawn(async move |_| write.await.map_err(Error::failed))
}

pub(crate) fn get(app_id: &str, key: &str, cx: &App) -> Task<Result<Option<String>, Error>> {
    let read = cx.read_credentials(&url(app_id, key));
    cx.spawn(async move |_| match read.await.map_err(Error::failed)? {
        Some((_, bytes)) => String::from_utf8(bytes).map(Some).map_err(Error::failed),
        None => Ok(None),
    })
}

pub(crate) fn remove(app_id: &str, key: &str, cx: &App) -> Task<Result<(), Error>> {
    let delete = cx.delete_credentials(&url(app_id, key));
    cx.spawn(async move |_| delete.await.map_err(Error::failed))
}
