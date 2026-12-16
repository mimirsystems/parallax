/// Why there is no shortcut.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// This target has no global shortcuts: phones and browsers.
    #[error("global shortcuts are not available on this target")]
    NotAvailable,
    /// The accelerator text is not `Modifiers+Key` (`Ctrl+Shift+K`, `CmdOrCtrl+Alt+Space`).
    #[error("not a shortcut: {0}")]
    BadAccelerator(String),
    /// Another app, or this one, already has the shortcut.
    #[error("another app has the shortcut")]
    TakenByAnotherApp,
    /// The person (or the desktop's portal, on Wayland) refused the shortcut.
    #[error("the shortcut was refused: {0}")]
    Refused(String),
    /// Anything else, in the OS's words.
    #[error("{0}")]
    Failed(String),
}
