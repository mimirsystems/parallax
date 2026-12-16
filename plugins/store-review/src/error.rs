/// Why there was no review prompt.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No store prompt on this target.
    #[error("the review prompt is not available on this target")]
    NotAvailable,
    /// The app is not in front, so the prompt would not be seen.
    #[error("the app has no window in front")]
    NotInFront,
    /// The store said no, in its words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    /// From the name a native side gives and the OS's words.
    #[cfg_attr(
        not(any(target_vendor = "apple", target_os = "android")),
        allow(dead_code)
    )]
    pub(crate) fn from_native(name: &str, words: String) -> Self {
        match name {
            "not_in_front" => Self::NotInFront,
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
