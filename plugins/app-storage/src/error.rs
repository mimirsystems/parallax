/// Why storage did not work.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no such thing: browsers keep no secrets this crate can trust, and have no folders.
    #[error("not available on this target")]
    NotAvailable,
    /// The app id or key is empty, or the app id holds a path separator.
    #[error("not allowed in {what}: {value:?}")]
    BadName {
        /// Which of them.
        what: &'static str,
        /// What was given.
        value: String,
    },
    /// The disk, the keychain or the keystore refused, in the OS's words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn failed(error: impl std::fmt::Display) -> Self {
        Error::Failed(error.to_string())
    }
}

/// An app id: not empty, no path separator, no `.` or `..`, no NUL: it becomes a folder name.
pub(crate) fn check_app_id(app_id: &str) -> Result<(), Error> {
    let bad = app_id.is_empty()
        || app_id == "."
        || app_id == ".."
        || app_id.chars().any(|c| matches!(c, '/' | '\\' | '\0'));
    match bad {
        true => Err(Error::BadName {
            what: "the app id",
            value: app_id.to_owned(),
        }),
        false => Ok(()),
    }
}

/// A key: not empty, and not `.` or `..` (those name the settings directory itself, not a key in it).
pub(crate) fn check_key(key: &str) -> Result<(), Error> {
    match key.is_empty() || key == "." || key == ".." {
        true => Err(Error::BadName {
            what: "the key",
            value: key.to_owned(),
        }),
        false => Ok(()),
    }
}
