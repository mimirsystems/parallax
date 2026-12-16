//! `cargo parallax package <windows|linux|macos> [--format <name>]…`: the release build wrapped in what people install.
//! Windows (NSIS `.exe`, MSI) and Linux (`.deb`, AppImage, pacman) go through cargo-packager (CrabNebula and Tauri,
//! Apache-2.0 OR MIT, 0.11), configured from parallax.toml and the Cargo package; the Mac's dmg is `build macos`'s own
//! (macos.rs: it keeps the plugins' Info.plist and the signature cargo-packager's `.app` would drop). docs/cli.md.

use std::path::Path;

use cargo_packager::{Config as PackagerConfig, PackageOutput};
use serde_json::json;

use crate::Verb;
use crate::cargo::{self, App, Profile};
use crate::config::Config;
use crate::error::CliError;
use crate::{icon, macos, template, version};

/// Target → (host OS it runs on, formats it takes, the ones made without `--format`). cargo-packager's names; a
/// format its OS cannot build is left out by cargo-packager itself. To add a target or format: a row.
const TARGETS: [(&str, &str, &[&str], &[&str]); 3] = [
    ("windows", "windows", &["nsis", "wix"], &["nsis"]),
    (
        "linux",
        "linux",
        &["deb", "appimage", "pacman"],
        &["deb", "appimage"],
    ),
    ("macos", "macos", &["dmg"], &["dmg"]),
];

/// `package <target> [--format <name>]…` → `Some((target, formats))`; `None` when `args` is not `package`.
pub fn parse(args: &[String]) -> Option<Result<(&'static str, Vec<String>), CliError>> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    let [verb, target, flags @ ..] = args else {
        return (args.first().map(String::as_str) == Some("package"))
            .then(|| Err(CliError::Usage("package: name a target".into())));
    };
    (verb == "package").then(|| {
        let (name, host, formats, default) = TARGETS
            .iter()
            .find(|row| row.0 == target)
            .ok_or_else(|| CliError::Usage(format!("package: no target {target:?}")))?;
        if *host != std::env::consts::OS {
            return Err(CliError::WrongHost {
                target: name,
                needed: host,
                host: std::env::consts::OS.to_string(),
            });
        }
        let mut chosen = Vec::new();
        let mut rest = flags.iter();
        while let Some(flag) = rest.next() {
            let format = match (flag.as_str(), rest.next()) {
                ("--format", Some(format)) if formats.contains(&format.as_str()) => format,
                _ => {
                    return Err(CliError::Usage(format!(
                        "package {name}: [--format {}]",
                        formats.join("|")
                    )));
                }
            };
            chosen.push(format.clone());
        }
        if chosen.is_empty() {
            chosen = default.iter().map(|format| format.to_string()).collect();
        }
        Ok((*name, chosen))
    })
}

pub fn command(
    app_dir: &Path,
    config: &Config,
    target: &str,
    formats: &[String],
) -> Result<(), CliError> {
    if target == "macos" {
        let flags = ["--release".to_string(), "--dmg".to_string()];
        return macos::command(Verb::Build, app_dir, config, &flags, &[]);
    }
    let app = App::find(app_dir)?;
    let bin = app.package.bin()?;
    cargo::step(
        std::process::Command::new(cargo::cargo())
            .args(["build", "--manifest-path"])
            .arg(app_dir.join("Cargo.toml"))
            .args(Profile::Release.row().cargo_args),
        "cargo build --release",
        cargo::CARGO_FIX,
        String::new(),
    )?;
    let release = app
        .metadata
        .target_directory
        .join(Profile::Release.row().dir);
    template::copy_assets(app_dir, config, &release.join("assets"))?;
    // cargo-packager takes PNGs: the launcher icon's, when the app has an icon.
    let mut icons = Vec::new();
    if let Some(source) = &config.icon {
        for (path, bytes) in icon::AppIcon::read(app_dir, source)?.launcher_icon()? {
            if path.ends_with("/ic_launcher.png") {
                let file = release.join("icons").join(path.replace('/', "_"));
                template::write(&file, &bytes)?;
                icons.push(file);
            }
        }
    }
    let description = app.package.description.clone().unwrap_or_default();
    let resources = match config.assets {
        Some(_) => json!([{ "src": "assets", "target": "assets" }]),
        None => json!([]),
    };
    let packager: PackagerConfig = serde_json::from_value(json!({
        "productName": config.name,
        "version": version::build_name(config.version(&app.package.version)),
        "identifier": config.id,
        "description": description,
        "formats": formats,
        "outDir": release,
        "binaries": [{ "path": bin, "main": true }],
        "icons": icons,
        "resources": resources,
    }))
    .map_err(|error| CliError::Packager(error.to_string()))?;
    let outputs = cargo_packager::package(&packager)
        .map_err(|error| CliError::Packager(error.to_string()))?;
    for PackageOutput { paths, .. } in outputs {
        for path in paths {
            println!("cargo parallax: package at {}", path.display());
        }
    }
    Ok(())
}
