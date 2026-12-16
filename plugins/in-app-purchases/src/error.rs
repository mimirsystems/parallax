/// Why a store call failed.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No store on this target (Windows, Linux and the web are not here yet).
    #[error("in-app purchases are not available on this target")]
    NotAvailable,
    /// The device may not buy (parental controls, no account signed in).
    #[error("this device may not make purchases")]
    NotAllowed,
    /// The store has no such product for this app.
    #[error("the store has no product {0}")]
    NoSuchProduct(String),
    /// The store could not be reached.
    #[error("the store could not be reached: {0}")]
    Network(String),
    /// Anything else, in the store's words.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    /// From the name a native side gives and the store's words.
    #[cfg_attr(
        not(any(target_vendor = "apple", target_os = "android")),
        allow(dead_code)
    )]
    pub(crate) fn from_native(name: &str, words: String) -> Self {
        match name {
            "not_allowed" => Self::NotAllowed,
            "no_such_product" => Self::NoSuchProduct(words),
            "network" => Self::Network(words),
            "unsupported" => Self::NotAvailable,
            _ => Self::Failed(words),
        }
    }
}
