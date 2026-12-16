/// Why a native UI call gave no answer: one enum for the crate. A person dismissing the UI is not an error (the call
/// answers `None`, or an empty list).
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Another native presentation is still up: one at a time, as iOS presents one view controller at a time.
    #[error("another native presentation is still up")]
    Busy,
    /// Neither the OS nor a fallback can show it here (no portal, no API, a route still `Unsupported`).
    #[error("not available here: {reason}")]
    Unavailable {
        /// What is missing.
        reason: String,
    },
    /// The browser shows it only from inside an input handler (a click or a key), and this call was not.
    #[error("the browser needs a user gesture: call it from an input handler")]
    NeedsUserActivation,
    /// The window cannot present it: gone, or a fallback's window whose root view is not a widgets `Root`.
    #[error(
        "the window cannot present it (closed, or its root view is not a parallax::widgets::Root)"
    )]
    NoWindow,
    /// The call's options contradict each other or no OS accepts them (a date picker's `min` after its `max`, a
    /// minute interval not in `MINUTE_INTERVALS`, an image limit of 0); the text says how.
    #[error("invalid options: {reason}")]
    Invalid {
        /// What is wrong.
        reason: String,
    },
    /// The OS refused or failed; the text is its reason.
    #[error("the OS failed: {0}")]
    Os(String),
}
