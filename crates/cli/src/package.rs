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
use crate::{icon, macos, publish, template, version};

/// Target → (host OS it runs on, formats it takes, the ones made without `--format`). cargo-packager's names; a
/// format its OS cannot build is left out by cargo-packager itself. To add a target or format: a row.
const TARGETS: [(&str, &str, &[&str], &[&str]); 3] = [
    ("windows", "windows", &["nsis", "wix", "msix"], &["nsis"]),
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
    let (ours, formats): (Vec<&String>, Vec<&String>) = formats.iter().partition(|f| *f == "msix");
    if !ours.is_empty() {
        let msix = msix_package(app_dir, config, &app, &bin, &release)?;
        println!("cargo parallax: package at {}", msix.display());
    }
    if formats.is_empty() {
        return Ok(());
    }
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

/// Files under `dir` as (path in the package under `prefix`, file).
fn walk(
    dir: &Path,
    prefix: &str,
    files: &mut Vec<(String, std::path::PathBuf)>,
) -> Result<(), CliError> {
    let io = |source| CliError::Io {
        path: dir.to_path_buf(),
        source,
    };
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        let name = format!(
            "{prefix}/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        match path.is_dir() {
            true => walk(&path, &name, files)?,
            false => files.push((name, path)),
        }
    }
    Ok(())
}

/// The MSIX's four-part version: `app.version`'s numbers and a 0 (the Store wants the fourth part 0), each up to 65535.
fn msix_version(version: &str) -> Result<String, CliError> {
    let bad = || {
        CliError::Msix(format!(
            "app.version {version:?}: one to three numbers up to 65535 (`1.2.0`)"
        ))
    };
    let core = version::build_name(version)
        .split(['-', '+'])
        .next()
        .unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    let mut numbers = [0u16; 3];
    if parts.len() > 3 {
        return Err(bad());
    }
    for (number, text) in numbers.iter_mut().zip(&parts) {
        *number = text.parse().map_err(|_| bad())?;
    }
    let [a, b, c] = numbers;
    Ok(format!("{a}.{b}.{c}.0"))
}

/// `<release>/packages/<name>.msix`: the executable, the assets and the logos of `app.icon`, with the manifest
/// `[windows]` describes, written without the Windows SDK (publish/msix.rs). Unsigned: the Store signs what it
/// publishes (publishing.md).
fn msix_package(
    app_dir: &Path,
    config: &Config,
    app: &App,
    bin: &str,
    release: &Path,
) -> Result<std::path::PathBuf, CliError> {
    let msix = |reason: String| CliError::Msix(reason);
    let windows = &config.windows;
    let name = windows
        .identity_name
        .clone()
        .map_or_else(|| publish::msix::package_name(&config.id), Ok)
        .map_err(msix)?;
    let publisher = windows
        .publisher
        .clone()
        .ok_or_else(|| msix("[windows] publisher: the Store's Package/Identity/Publisher (Partner Center › Product identity)".into()))?;
    publish::msix::check_publisher(&publisher).map_err(msix)?;
    if windows.wns_app_id.is_some() != windows.wns_remote_id.is_some() {
        return Err(msix("[windows] wns_app_id and wns_remote_id go together (the Entra app registration's application id and object id), or a push could not start the closed app".into()));
    }
    let icon = config
        .icon
        .as_ref()
        .ok_or_else(|| msix("app.icon: the package's logos come from it".into()))?;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    let manifest = publish::msix::Manifest {
        name,
        publisher,
        version: msix_version(config.version(&app.package.version))?,
        arch: arch.into(),
        display_name: config.name.clone(),
        publisher_display_name: windows
            .publisher_display_name
            .clone()
            .unwrap_or_else(|| config.name.clone()),
        description: app
            .package
            .description
            .clone()
            .unwrap_or_else(|| config.name.clone()),
        executable: format!("{bin}.exe"),
        push_app_id: windows.wns_app_id.clone(),
        ..Default::default()
    };
    let mut files = vec![(format!("{bin}.exe"), release.join(format!("{bin}.exe")))];
    if let Some(assets) = &config.assets {
        walk(&app_dir.join(assets), "assets", &mut files)?;
    }
    let sizes: Vec<(String, u32)> = publish::msix::LOGOS
        .iter()
        .map(|(path, px)| (path.to_string(), *px))
        .collect();
    // The app reads this at run time to ask WNS for its channel (`parallax-push-notifications`).
    let remote_id = windows.wns_remote_id.clone().map(String::into_bytes);
    let logos = icon::AppIcon::read(app_dir, icon)?.app_icon_set(&sizes)?;
    // The display name becomes a file name: a `/` (or `..`) would write outside
    // `packages/`, as macOS's bundle_name already refuses for the .app directory.
    if config.name.is_empty()
        || config.name.starts_with('.')
        || config.name.contains(['/', '\\', ':'])
        || config.name.chars().any(char::is_control)
    {
        return Err(CliError::BadBundleName(config.name.clone()));
    }
    let out = release
        .join("packages")
        .join(format!("{}.msix", config.name));
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|source| CliError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let io = |source| CliError::Io {
        path: out.clone(),
        source,
    };
    let file = std::fs::File::create(&out).map_err(io)?;
    let mut pack =
        publish::msix::Packer::new(std::io::BufWriter::new(file), std::time::SystemTime::now());
    for (path, from) in files {
        let data = template::read(&from)?;
        pack.add(&path, &data).map_err(io)?;
    }
    for (path, png) in logos {
        pack.add(&path, &png).map_err(io)?;
    }
    if let Some(id) = remote_id {
        pack.add("parallax-wns-remote-id.txt", &id).map_err(io)?;
    }
    pack.finish(&manifest.xml())
        .and_then(|mut file| std::io::Write::flush(&mut file))
        .map_err(io)?;
    Ok(out)
}
