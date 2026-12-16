/// Why there is no answer.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target cannot say.
    #[error("not available on this target")]
    NotAvailable,
    /// The OS refused or failed, in its words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    #[allow(dead_code, reason = "not every target has a call that can fail")]
    pub(crate) fn failed(error: impl std::fmt::Display) -> Self {
        Error::Failed(error.to_string())
    }
}
