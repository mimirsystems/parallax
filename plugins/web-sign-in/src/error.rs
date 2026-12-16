/// Why there is no sign-in.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No sign-in browser on this target (browsers sign in by redirecting the page: not here yet).
    #[error("signing in through the browser is not available on this target")]
    NotAvailable,
    /// The person closed the sign-in, or refused at the provider.
    #[error("the person cancelled")]
    Cancelled,
    /// The redirect did not carry the `state` that was sent: not an answer to this sign-in.
    #[error("the redirect is not an answer to this sign-in")]
    StateMismatch,
    /// The provider answered with an OAuth error (`invalid_grant`, ...).
    #[error("the provider refused: {error}{}", .description.as_deref().map(|d| format!(" ({d})")).unwrap_or_default())]
    Provider {
        /// The error code.
        error: String,
        /// The provider's words, when it gave some.
        description: Option<String>,
    },
    /// The ID token is not for this client or sign-in: what was wrong.
    #[error("the ID token is not acceptable: {0}")]
    InvalidIdToken(String),
    /// The provider could not be reached.
    #[error("the network failed: {0}")]
    Network(String),
    /// An address that may carry credentials must be `https`.
    #[error("{0} must use https")]
    NotHttps(String),
    /// Anything else, in the OS's words.
    #[error("{0}")]
    Failed(String),
}
