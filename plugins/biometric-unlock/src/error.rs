/// Why the person was not verified.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No check on this target (Linux, the web).
    #[error("biometric unlock is not available on this target")]
    NotAvailable,
    /// The person closed the prompt.
    #[error("the person cancelled")]
    CancelledByPerson,
    /// Nothing is set up to check with: no sensor, no enrolled finger or face, no passcode, or a policy turned it off.
    #[error("nothing is set up to check the person with")]
    NotSetUp,
    /// The face or finger did not match, or too many tries.
    #[error("the person was not recognised")]
    NotRecognised,
    /// The OS said no, in its words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    /// From the name a native side gives and the OS's words.
    #[cfg_attr(
        not(any(target_vendor = "apple", target_os = "android", windows)),
        allow(dead_code)
    )]
    pub(crate) fn from_native(name: &str, words: String) -> Self {
        match name {
            "cancelled" => Self::CancelledByPerson,
            "unavailable" => Self::NotSetUp,
            "not_recognised" => Self::NotRecognised,
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
