/// Why an update did not happen.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no updater: phones and the web update through their stores.
    #[error("updating is not available on this target")]
    NotAvailable,
    /// The endpoints, public key or version in the config are not usable.
    #[error("the updater config is wrong: {0}")]
    BadConfig(String),
    /// The server could not be reached, or did not answer with a release.
    #[error("the update server did not answer: {0}")]
    Network(String),
    /// The download's signature does not match the public key. The
    /// download is not installed.
    #[error("the download is not signed by the app's key: {0}")]
    SignatureRefused(String),
    /// Anything else, in the library's words.
    #[error("the update failed: {0}")]
    Failed(String),
}
