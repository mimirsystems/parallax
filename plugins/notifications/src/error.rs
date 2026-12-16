/// Why a call failed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Nothing to call on this target.
    #[error("notifications is not available on this target")]
    NotAvailable,
    /// The person has not allowed notifications: ask with `ask_permission`.
    #[error("the person has not allowed notifications")]
    NotAllowed,
    /// The OS said no, in its words.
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
            "not_allowed" => Self::NotAllowed,
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
