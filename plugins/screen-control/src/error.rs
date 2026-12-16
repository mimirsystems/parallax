/// Why the screen was not controlled.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target cannot do that: rotation locks are Android's, screen-on is the phones', hiding is Android's, the
    /// Mac's and Windows'.
    #[error("this screen control is not available on this target")]
    NotAvailable,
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
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
