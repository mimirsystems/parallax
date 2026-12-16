//! Phones and the web update through their stores.

use parallax::gpui::{App, Task};

use crate::{AvailableUpdate, DownloadProgress, DownloadedUpdate, Error, UpdaterConfig};

#[derive(Clone)]
pub(crate) struct Inner;
pub(crate) type Bytes = ();

pub(crate) fn check_task(
    _config: UpdaterConfig,
    _cx: &App,
) -> Task<Result<Option<AvailableUpdate>, Error>> {
    Task::ready(Err(Error::NotAvailable))
}

pub(crate) fn download_task(
    _update: &AvailableUpdate,
    _on_progress: impl FnMut(DownloadProgress, &mut App) + 'static,
    _cx: &mut App,
) -> Task<Result<DownloadedUpdate, Error>> {
    Task::ready(Err(Error::NotAvailable))
}

pub(crate) fn install_task(_downloaded: DownloadedUpdate, _cx: &App) -> Task<Result<(), Error>> {
    Task::ready(Err(Error::NotAvailable))
}
