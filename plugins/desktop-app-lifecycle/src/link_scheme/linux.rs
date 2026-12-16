//! Linux: a `.desktop` file in the person's applications folder that handles `x-scheme-handler/<scheme>`, made the
//! default with `xdg-mime`.
//!
//! Ported from tauri-apps/plugins-workspace plugins/deep-link/src/lib.rs @ e469f01 (`register`, `unregister`,
//! `is_registered`, Linux parts, and their helpers) and its template.desktop. Copyright 2019-2023 Tauri Programme within
//! The Commons Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see third_party/tauri/LICENSE-APACHE. Changed:
//! `dirs` for Tauri's path resolver, `$APPIMAGE` read directly, the app's name given by the caller, `Error` for
//! `std::io::Error`. Dropped: `tracing`.

use std::fs::{File, create_dir_all};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Error;

const TEMPLATE: &str = "[Desktop Entry]
Type=Application
Name={name}
Exec={qualified_exec}
Terminal=false
MimeType={mime_type}
NoDisplay=true
";

fn io(error: std::io::Error) -> Error {
    Error::failed(error)
}

fn exe() -> Result<PathBuf, Error> {
    std::env::current_exe().map_err(io)
}

fn file_name() -> Result<String, Error> {
    let exe = exe()?;
    let name = exe
        .file_name()
        .ok_or_else(|| Error::Failed("the executable has no file name".into()))?;
    Ok(format!("{}-handler.desktop", name.to_string_lossy()))
}

fn applications_dir() -> Result<PathBuf, Error> {
    dirs::data_dir()
        .map(|dir| dir.join("applications"))
        .ok_or_else(|| Error::Failed("no data directory".into()))
}

pub(crate) fn register(_app_id: &str, app_name: &str, scheme: &str) -> Result<(), Error> {
    let file_name = file_name()?;
    let exec =
        std::env::var_os("APPIMAGE").map_or_else(exe, |appimage| Ok(PathBuf::from(appimage)))?;
    let qualified_exec = format!("\"{}\" %u", exec.to_string_lossy());
    let target = applications_dir()?;
    create_dir_all(&target).map_err(io)?;
    let target_file = target.join(&file_name);
    let mime_type = format!("x-scheme-handler/{scheme}");

    // A file without a [Desktop Entry] section is no handler either: fall through and rewrite it.
    let mut existing = load_desktop_ini(&target_file)
        .ok()
        .filter(|desktop_file| desktop_file.section(Some("Desktop Entry")).is_some());
    if let Some(desktop_file) = existing.as_mut() {
        if let Some(section) = desktop_file.section_mut(Some("Desktop Entry")) {
            // A new scheme joins the list; a moved executable replaces `Exec`.
            let mut change = add_list_entry(section, "MimeType", &mime_type);
            if section.get("Exec") != Some(qualified_exec.as_str()) {
                section.insert("Exec", qualified_exec);
                change = true;
            }
            if change {
                desktop_file
                    .write_to_file_policy(&target_file, ini::EscapePolicy::Nothing)
                    .map_err(io)?;
            }
        }
    } else {
        let text = TEMPLATE
            .replace(
                "{name}",
                if app_name.is_empty() {
                    &file_name
                } else {
                    app_name
                },
            )
            .replace("{qualified_exec}", &qualified_exec)
            .replace("{mime_type}", &mime_type);
        File::create(target_file)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(io)?;
    }

    update_desktop_database(&target)?;
    run_command(Command::new("xdg-mime").args(["default", &file_name, &mime_type]))
}

pub(crate) fn unregister(scheme: &str) -> Result<(), Error> {
    let file_name = file_name()?;
    let scheme = format!("x-scheme-handler/{scheme}");
    // Drop the defaults first so a failed cache refresh below cannot leave them behind.
    let config = dirs::config_dir().ok_or_else(|| Error::Failed("no config directory".into()))?;
    let mimeapps_path = config.join("mimeapps.list");
    match std::fs::read_to_string(&mimeapps_path) {
        Ok(mimeapps) => {
            if let Some(mimeapps) = remove_mimeapps_association(&mimeapps, &scheme, &file_name) {
                std::fs::write(&mimeapps_path, mimeapps).map_err(io)?;
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io(error)),
    }

    let target = applications_dir()?;
    let desktop_path = target.join(&file_name);
    let mut desktop_changed = false;
    match load_desktop_ini(&desktop_path) {
        Ok(mut desktop) => {
            if let Some(section) = desktop.section_mut(Some("Desktop Entry"))
                && remove_list_entry(section, "MimeType", &scheme)
            {
                desktop
                    .write_to_file_policy(&desktop_path, ini::EscapePolicy::Nothing)
                    .map_err(io)?;
                desktop_changed = true;
            }
        }
        Err(ini::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(Error::failed(error)),
    }

    // Also clear stale cache entries left by a failed update or a removed desktop file.
    let cached = std::fs::read_to_string(target.join("mimeinfo.cache")).is_ok_and(|cache| {
        cache.lines().any(|line| {
            line.split_once('=').is_some_and(|(key, value)| {
                key == scheme && value.split(';').any(|entry| entry == file_name)
            })
        })
    });
    if desktop_changed || cached {
        update_desktop_database(&target)?;
    }
    Ok(())
}

pub(crate) fn is_registered(scheme: &str) -> Result<bool, Error> {
    let file_name = file_name()?;
    let output = Command::new("xdg-mime")
        .args(["query", "default", &format!("x-scheme-handler/{scheme}")])
        .output()
        .map_err(io)?;
    // xdg-utils exits with 4 ("action failed") when no default handler exists.
    if output.status.code() == Some(4) {
        return Ok(false);
    }
    check_command_status("xdg-mime", output.status)?;
    // Backends may pad the name or print more lines, so only the first is compared.
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.lines().next().map(str::trim) == Some(file_name.as_str()))
}

/// Runs the command, failing if it cannot be spawned or exits unsuccessfully.
fn run_command(command: &mut Command) -> Result<(), Error> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(io)?;
    check_command_status(&name, status)
}

/// Refreshes the desktop entry MIME cache. `update-desktop-database` is not installed on every distro and the cache is
/// only an optimisation, so a missing binary is not an error.
fn update_desktop_database(target: &Path) -> Result<(), Error> {
    match Command::new("update-desktop-database").arg(target).status() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io(error)),
        Ok(status) => check_command_status("update-desktop-database", status),
    }
}

fn check_command_status(command: &str, status: std::process::ExitStatus) -> Result<(), Error> {
    match status.success() {
        true => Ok(()),
        false => Err(Error::Failed(format!("`{command}` failed: {status}"))),
    }
}

/// Loads a desktop entry file keeping its values in desktop-file syntax, so quotes and escapes (in `Exec`) survive a
/// rewrite with [`ini::EscapePolicy::Nothing`].
fn load_desktop_ini(path: &Path) -> Result<ini::Ini, ini::Error> {
    ini::Ini::load_from_file_opt(
        path,
        #[allow(clippy::needless_update, reason = "rust-ini 0.21.3 added fields")]
        ini::ParseOption {
            enabled_quote: false,
            enabled_escape: false,
            ..Default::default()
        },
    )
}

/// Adds `item` to the front of the `;`-separated list in `key`. Returns whether it changed.
fn add_list_entry(section: &mut ini::Properties, key: &str, item: &str) -> bool {
    let value = section.get(key).unwrap_or_default();
    if value.split(';').any(|entry| entry == item) {
        return false;
    }
    let entries = std::iter::once(item)
        .chain(value.split(';').filter(|entry| !entry.is_empty()))
        .collect::<Vec<_>>()
        .join(";");
    section.insert(key, format!("{entries};"));
    true
}

/// Removes `item` from the `;`-separated list in `key`, dropping the key once it is empty. Returns whether it changed.
fn remove_list_entry(section: &mut ini::Properties, key: &str, item: &str) -> bool {
    let Some(remaining) = section
        .get(key)
        .and_then(|value| remove_from_list(value, item))
    else {
        return false;
    };
    match remaining.is_empty() {
        true => {
            section.remove(key);
        }
        false => {
            section.insert(key, remaining);
        }
    }
    true
}

/// The `;`-separated `list` without `item`, or `None` if it does not contain it.
fn remove_from_list(list: &str, item: &str) -> Option<String> {
    if !list.split(';').any(|entry| entry == item) {
        return None;
    }
    let remaining = list
        .split(';')
        .filter(|entry| !entry.is_empty() && *entry != item)
        .collect::<Vec<_>>()
        .join(";");
    Some(match remaining.is_empty() {
        true => remaining,
        false => format!("{remaining};"),
    })
}

/// Removes `desktop_file` from the `mime_type` associations of a `mimeapps.list`. Edits it line by line so the person's
/// comments and formatting survive. `None` if nothing changed.
fn remove_mimeapps_association(
    mimeapps: &str,
    mime_type: &str,
    desktop_file: &str,
) -> Option<String> {
    let mut group = "";
    let mut changed = false;
    let mut out = String::with_capacity(mimeapps.len());
    for line in mimeapps.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = name;
        } else if matches!(group, "Default Applications" | "Added Associations")
            && let Some((key, value)) = trimmed.split_once('=')
            && key.trim_end() == mime_type
            && let Some(remaining) = remove_from_list(value.trim_start(), desktop_file)
        {
            changed = true;
            if !remaining.is_empty() {
                out.push_str(&format!("{key}={remaining}"));
                if line.ends_with('\n') {
                    out.push('\n');
                }
            }
            continue;
        }
        out.push_str(line);
    }
    changed.then_some(out)
}
