/// Why there are no media controls.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has none (Android and browsers, for now), or this window has no handle to attach them to.
    #[error("media controls are not available on this target")]
    NotAvailable,
    /// The OS refused, in its words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    #[allow(dead_code, reason = "a target with no OS call cannot fail")]
    pub(crate) fn failed(error: impl std::fmt::Display) -> Self {
        Error::Failed(error.to_string())
    }
}
