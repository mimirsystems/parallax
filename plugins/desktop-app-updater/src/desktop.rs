//! Windows, macOS and Linux, through cargo-packager-updater.

use cargo_packager_updater::{
    Config, Error as Theirs, Update, UpdaterBuilder, semver::Version, url::Url,
};
use std::sync::atomic::{AtomicU64, Ordering};

use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use parallax::gpui::{App, Task};

use crate::{AvailableUpdate, DownloadProgress, DownloadedUpdate, Error, UpdaterConfig};

pub(crate) type Inner = Update;
pub(crate) type Bytes = Vec<u8>;

fn ours(error: Theirs) -> Error {
    match error {
        Theirs::Minisign(_) | Theirs::Base64(_) | Theirs::SignatureUtf8(_) => {
            Error::SignatureRefused(error.to_string())
        }
        Theirs::Network(_) | Theirs::ReleaseNotFound | Theirs::TargetNotFound(_) => {
            Error::Network(error.to_string())
        }
        Theirs::EmptyEndpoints | Theirs::Semver(_) | Theirs::UrlParse(_) => {
            Error::BadConfig(error.to_string())
        }
        error => Error::Failed(error.to_string()),
    }
}

fn check(config: UpdaterConfig) -> Result<Option<AvailableUpdate>, Error> {
    let version = Version::parse(&config.current_version)
        .map_err(|error| Error::BadConfig(error.to_string()))?;
    let endpoints = config
        .endpoints
        .iter()
        .map(|endpoint| Url::parse(endpoint))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| Error::BadConfig(error.to_string()))?;
    // The manifest travels unsigned (only the payload is signed): plain http would let the network
    // hide or invent updates. Local http is allowed only in debug builds.
    let plain = endpoints.iter().any(|endpoint| match endpoint.scheme() {
        "https" => false,
        "http" => !cfg!(debug_assertions),
        _ => true,
    });
    if plain {
        return Err(Error::BadConfig("update endpoints must be https".into()));
    }
    let settings = Config {
        endpoints,
        pubkey: config.public_key,
        ..Default::default()
    };
    let updater = UpdaterBuilder::new(version, settings)
        .build()
        .map_err(ours)?;
    Ok(updater
        .check()
        .map_err(ours)?
        .map(|update| AvailableUpdate {
            version: update.version.clone(),
            current_version: update.current_version.clone(),
            notes: update.body.clone(),
            inner: update,
        }))
}

pub(crate) fn check_task(
    config: UpdaterConfig,
    cx: &App,
) -> Task<Result<Option<AvailableUpdate>, Error>> {
    cx.background_executor().spawn(async move { check(config) })
}

pub(crate) fn download_task(
    update: &AvailableUpdate,
    mut on_progress: impl FnMut(DownloadProgress, &mut App) + 'static,
    cx: &mut App,
) -> Task<Result<DownloadedUpdate, Error>> {
    let (sender, mut receiver) = unbounded::<DownloadProgress>();
    let inner = update.inner.clone();
    let for_result = update.clone();
    let work = cx.background_executor().spawn(async move {
        let downloaded = AtomicU64::new(0);
        // The callback runs on this thread; the sender goes with it, so the channel ends when the download does.
        inner
            .download_extended(
                move |chunk, total| {
                    let downloaded_bytes =
                        downloaded.fetch_add(chunk as u64, Ordering::Relaxed) + chunk as u64;
                    sender
                        .unbounded_send(DownloadProgress {
                            downloaded_bytes,
                            total_bytes: total,
                        })
                        .ok();
                },
                || {},
            )
            .map_err(ours)
    });
    cx.spawn(async move |cx| {
        while let Some(progress) = receiver.next().await {
            cx.update(|cx| on_progress(progress, cx));
        }
        Ok(DownloadedUpdate {
            update: for_result,
            bytes: work.await?,
        })
    })
}

pub(crate) fn install_task(downloaded: DownloadedUpdate, cx: &App) -> Task<Result<(), Error>> {
    cx.background_executor().spawn(async move {
        downloaded
            .update
            .inner
            .install(downloaded.bytes)
            .map_err(ours)
    })
}
