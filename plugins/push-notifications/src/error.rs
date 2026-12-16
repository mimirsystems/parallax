/// Why a call failed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Nothing to call on this target.
    #[error("push notifications is not available on this target")]
    NotAvailable,
    /// No push service is set up: Firebase options or a UnifiedPush distributor on Android, the push entitlement on Apple.
    #[error("no push service is set up for this app")]
    NotConfigured,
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
            "not_configured" => Self::NotConfigured,
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
