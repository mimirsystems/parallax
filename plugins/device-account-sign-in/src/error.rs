/// Why there is no account.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no device account (Windows, Linux, the web).
    #[error("device account sign-in is not available on this target")]
    NotAvailable,
    /// The person closed the sheet.
    #[error("the person cancelled")]
    CancelledByPerson,
    /// The device holds no account for this: no Google account on an Android phone.
    #[error("the device has no account to sign in with")]
    NoAccount,
    /// The app lacks something the provider asks for: Google's server client id, Apple's entitlement.
    #[error("not set up: {0}")]
    NotConfigured(String),
    /// The sheet could not be shown, or the OS said no, in its words.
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
            "cancelled" => Self::CancelledByPerson,
            "no_account" => Self::NoAccount,
            "not_configured" => Self::NotConfigured(words),
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
