/// Why there is no tray icon.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no tray (phones, the web), or the Linux desktop shows none.
    #[error("a tray icon is not available on this target")]
    NotAvailable,
    /// One tray icon at a time: drop the first [`Tray`](crate::Tray) before showing another.
    #[error("a tray icon is already shown")]
    AlreadyShown,
    /// The icon's pixels are not `width * height * 4` bytes of RGBA.
    #[error("the icon is not valid RGBA: {0}")]
    BadIcon(String),
    /// Anything else, in the OS's words.
    #[error("the tray icon failed: {0}")]
    Failed(String),
}
