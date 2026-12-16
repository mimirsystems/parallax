/// Why nothing was printed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No print dialog on this target (Windows and Linux are not here yet).
    #[error("printing is not available on this target")]
    NotAvailable,
    /// The person closed the print dialog.
    #[error("the person cancelled")]
    CancelledByPerson,
    /// The file could not be read as a PDF.
    #[error("the PDF could not be read: {0}")]
    BadFile(String),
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
            "cancelled" => Self::CancelledByPerson,
            "bad_file" => Self::BadFile(words),
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
