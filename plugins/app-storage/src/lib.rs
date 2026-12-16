//! What every app needs and no crate should ask the person for: settings in files, the right folders, and secrets in
//! the OS's keychain. Nothing here shows the person anything. Per target: README.md.

mod error;
mod folders;
mod secrets;
mod settings;

pub use error::Error;
pub use folders::{AppFolders, app_folders};
pub use secrets::{get_secret, remove_secret, set_secret};
pub use settings::Settings;
