//! A desktop app that updates itself: check a release manifest, download, verify the signature, install. What the
//! server must serve and how releases are signed: README.md. Phones and the web answer [`Error::NotAvailable`].

mod error;
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    path = "desktop.rs"
)]
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    path = "unsupported.rs"
)]
mod updater;

pub use error::Error;

use parallax::gpui::{App, Task};

/// Where to look and whom to trust.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UpdaterConfig {
    /// Release manifest URLs, tried in order. `{{current_version}}`, `{{target}}` (`linux`, `windows`, `macos`) and
    /// `{{arch}}` in them are filled in. Plain `http` is refused in release builds.
    pub endpoints: Vec<String>,
    /// The minisign public key the releases are signed with (the text of the `.pub` file `cargo packager signer` makes).
    pub public_key: String,
    /// The running app's version, `1.2.3`.
    pub current_version: String,
}

impl UpdaterConfig {
    /// A config.
    pub fn new(
        endpoints: Vec<String>,
        public_key: impl Into<String>,
        current_version: impl Into<String>,
    ) -> Self {
        Self {
            endpoints,
            public_key: public_key.into(),
            current_version: current_version.into(),
        }
    }
}

/// A newer version the server offers.
#[derive(Clone)]
#[non_exhaustive]
pub struct AvailableUpdate {
    /// The offered version.
    pub version: String,
    /// The running version.
    pub current_version: String,
    /// The release notes, when the manifest has them.
    pub notes: Option<String>,
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code, reason = "only the desktops install")
    )]
    inner: updater::Inner,
}

/// How far a download is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DownloadProgress {
    /// Bytes so far.
    pub downloaded_bytes: u64,
    /// The whole size, when the server says.
    pub total_bytes: Option<u64>,
}

/// A downloaded and verified update, ready to [`install_update`].
pub struct DownloadedUpdate {
    update: AvailableUpdate,
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(dead_code, reason = "only the desktops install")
    )]
    bytes: updater::Bytes,
}

impl DownloadedUpdate {
    /// The version it will install.
    pub fn version(&self) -> &str {
        &self.update.version
    }
}

/// Asks the server whether there is a newer version: `None` when the app is up to date.
pub fn check_for_update(
    config: UpdaterConfig,
    cx: &App,
) -> Task<Result<Option<AvailableUpdate>, Error>> {
    updater::check_task(config, cx)
}

/// Downloads `update` and checks its signature against the config's key; a download that fails the check is
/// [`Error::SignatureRefused`] and never reaches [`install_update`]. `on_progress` runs on the main thread.
pub fn download_update(
    update: &AvailableUpdate,
    on_progress: impl FnMut(DownloadProgress, &mut App) + 'static,
    cx: &mut App,
) -> Task<Result<DownloadedUpdate, Error>> {
    updater::download_task(update, on_progress, cx)
}

/// Installs the update. On Windows the installer takes over and this process exits; on a Mac and on Linux it returns
/// and the new version runs at the next start. Save the person's work first: ask before calling it.
pub fn install_update(downloaded: DownloadedUpdate, cx: &App) -> Task<Result<(), Error>> {
    updater::install_task(downloaded, cx)
}
