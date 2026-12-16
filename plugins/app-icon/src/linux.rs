//! Linux: the badge number and the progress bar on the launcher's icon, through the Unity LauncherEntry D-Bus signal, which
//! GNOME's Dash to Dock and Ubuntu Dock, KDE's Plasma task manager and others listen to. No library beyond zbus.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use parallax::gpui::Window;
use zbus::blocking::Connection;
use zbus::zvariant::Value;

use crate::{Error, bridge::Answer};

/// Nothing to close.
pub(crate) struct Open;

/// The desktop entry's file name, which is what the launcher knows the app by: the one the desktop launched the app from
/// (`GIO_LAUNCHED_DESKTOP_FILE`), else the executable's own name with `.desktop`.
fn desktop_file() -> Result<String, Error> {
    if let Some(path) = std::env::var_os("GIO_LAUNCHED_DESKTOP_FILE")
        && let Some(name) = std::path::Path::new(&path).file_name()
    {
        return Ok(name.to_string_lossy().into_owned());
    }
    let exe = std::env::current_exe().map_err(|error| Error::Failed(error.to_string()))?;
    let name = exe.file_stem().ok_or(Error::NotAvailable)?;
    Ok(format!("{}.desktop", name.to_string_lossy()))
}

/// Tells the launcher the entry's properties that changed.
fn update(properties: HashMap<&str, Value<'_>>) -> Result<(), Error> {
    let uri = format!("application://{}", desktop_file()?);
    // The object path only has to be valid: launchers match the signal by its interface and member.
    let mut hash = DefaultHasher::new();
    uri.hash(&mut hash);
    let path = format!("/com/canonical/unity/launcherentry/{}", hash.finish());
    let failed = |error: zbus::Error| Error::Failed(error.to_string());
    Connection::session()
        .and_then(|session| {
            session.emit_signal(
                None::<&str>,
                path.as_str(),
                "com.canonical.Unity.LauncherEntry",
                "Update",
                &(uri.as_str(), properties),
            )
        })
        .map_err(failed)
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let argument = argument.unwrap_or_default();
    let properties = match name {
        "set_badge" => {
            let count: i64 = argument
                .parse()
                .map_err(|_| Error::Failed("the count is not a number".into()))?;
            HashMap::from([
                ("count", Value::from(count)),
                ("count-visible", Value::from(count > 0)),
            ])
        }
        // An empty argument takes the bar away.
        "set_progress" => {
            let fraction = argument.parse::<f64>().ok();
            HashMap::from([
                ("progress", Value::from(fraction.unwrap_or_default())),
                ("progress-visible", Value::from(fraction.is_some())),
            ])
        }
        _ => return Err(Error::NotAvailable),
    };
    send.send(update(properties).map(|()| "done".to_owned()))
        .ok();
    Ok(Open)
}

/// Linux has no events of its own here.
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Err(Error::NotAvailable)
}
