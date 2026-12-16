/// Why a desktop-lifecycle call did not do its job.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no such thing (phones, the web), or has it only through the app's installer (a Mac's link
    /// schemes are `Info.plist` keys that `cargo parallax` writes).
    #[error("not available on this target")]
    NotAvailable,
    /// Another copy of the app is running. This launch's arguments were handed to it: quit now.
    #[error("another copy of the app is running")]
    AnotherCopyIsRunning,
    /// The app id, name or scheme is empty or holds a character the OS does not allow there.
    #[error("not allowed in {what}: {value:?}")]
    BadName {
        /// Which of them.
        what: &'static str,
        /// What was given.
        value: String,
    },
    /// Anything else, in the OS's words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    pub(crate) fn failed(error: impl std::fmt::Display) -> Self {
        Error::Failed(error.to_string())
    }
}

/// An app id (`com.example.notes`), an app name or a scheme: not empty, not `.`/`..` (those name a
/// directory itself), none of `/ \ NUL` or whitespace.
pub(crate) fn check_name(what: &'static str, value: &str) -> Result<(), Error> {
    let bad = value.is_empty()
        || value == "."
        || value == ".."
        || value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | '\0'));
    match bad {
        true => Err(Error::BadName {
            what,
            value: value.to_owned(),
        }),
        false => Ok(()),
    }
}

/// A link scheme (`notes`, `com.example.notes`): a letter, then letters, digits, `+`, `-` or `.` —
/// the characters that are safe in a registry key, a MIME type and a desktop file alike.
pub(crate) fn check_scheme(scheme: &str) -> Result<(), Error> {
    let mut chars = scheme.chars();
    let good = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    match good && !scheme.is_empty() {
        true => Ok(()),
        false => Err(Error::BadName {
            what: "the scheme",
            value: scheme.to_owned(),
        }),
    }
}
