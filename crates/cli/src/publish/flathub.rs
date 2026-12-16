// Ported from longbridge/nsh crates/nsh-cli/src/linux_store.rs @ e7587d98f (`update_manifest`, `id_problem`, the
// manifest's finish-args and shape, the archive mark). Copyright 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE-APACHE. Ledger: third_party/nsh/PORTED.md. Parallax changes: the source is the `.deb` that
// `package linux` makes (nsh builds its own archive with a metainfo), so the module unpacks it; the architecture comes
// from the file's name; no AppStream metainfo, no flatpak-builder run, no status or doctor.
//! `cargo parallax publish flathub --url <https url of the .deb>`: writes the Flathub manifest `<id>.yml` for the `.deb`
//! of `cargo parallax package linux`, or points an existing one at the new release. Flathub takes no uploads: an app is
//! a repository `flathub/<id>` whose manifest names the release by URL and SHA-256, and a release is a pull request
//! changing both. Opening it stays with the maintainer; nothing here reaches the network.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Marks the release package's source, so a manifest the maintainer edited still has its lines found.
pub(crate) const MARK: &str = "# parallax: release package";

/// The GNOME runtime the manifest builds against. To follow a new one: change it here and in docs/publishing.md.
const GNOME_RUNTIME: &str = "49";

/// What a window app asks of the sandbox: Wayland or X11, the GPU, and the network. Anything else is the maintainer's.
const FINISH_ARGS: [&str; 5] = [
    "--share=ipc",
    "--socket=wayland",
    "--socket=fallback-x11",
    "--device=dri",
    "--share=network",
];

/// Flathub's app id rules: at least three parts of letters, digits, `_` and `-` (only in the last), none starting with
/// a digit.
pub(crate) fn id_problem(id: &str) -> Option<&'static str> {
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 3 {
        return Some("needs at least three parts (com.example.App)");
    }
    if id.len() > 255 {
        return Some("is longer than 255 characters");
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || part.starts_with(|c: char| c.is_ascii_digit()) {
            return Some("has an empty part or one starting with a digit");
        }
        let last = i == parts.len() - 1;
        if !part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || (last && c == '-'))
        {
            return Some("may only use letters, digits and `_` (and `-` in the last part)");
        }
    }
    None
}

/// Flatpak's name for the processor of a `.deb` called `<name>_<version>_<arch>.deb`.
pub(crate) fn deb_arch(file: &Path) -> Option<&'static str> {
    let stem = file.file_stem()?.to_str()?;
    match stem.rsplit('_').next()? {
        "amd64" => Some("x86_64"),
        "arm64" => Some("aarch64"),
        _ => None,
    }
}

/// The manifest `<id>.yml`: the GNOME runtime, the sandbox's permissions and one module that unpacks the `.deb`
/// (cargo-packager's: `usr/bin`, a `.desktop` file and PNG icons) and installs it under the app's id.
pub(crate) fn manifest(id: &str, exe: &str, url: &str, sha256: &str, arch: &str) -> String {
    let mut out = format!(
        "id: {id}\nruntime: org.gnome.Platform\nruntime-version: '{GNOME_RUNTIME}'\nsdk: org.gnome.Sdk\ncommand: {exe}\nfinish-args:\n"
    );
    for arg in FINISH_ARGS {
        out.push_str(&format!("  - {arg}\n"));
    }
    out.push_str(&format!(
        "modules:\n  - name: {}\n    buildsystem: simple\n    build-commands:\n",
        exe.to_ascii_lowercase()
    ));
    let commands = [
        "ar x release.deb".to_string(),
        "tar xf data.tar.* -C /tmp".to_string(),
        format!("install -Dm755 /tmp/usr/bin/{exe} /app/bin/{exe}"),
        "if [ -d /tmp/usr/lib ]; then cp -a /tmp/usr/lib/. /app/lib/; fi".to_string(),
        format!(
            "for d in /tmp/usr/share/applications/*.desktop; do sed -e 's|^Exec=.*|Exec={exe}|' -e 's|^Icon=.*|Icon={id}|' \"$d\" > {id}.desktop; break; done"
        ),
        format!("install -Dm644 {id}.desktop /app/share/applications/{id}.desktop"),
        format!(
            "for i in /tmp/usr/share/icons/hicolor/*/apps/*.png; do s=$(basename $(dirname $(dirname $i))); install -Dm644 \"$i\" /app/share/icons/hicolor/$s/apps/{id}.png; done"
        ),
    ];
    for command in commands {
        out.push_str(&format!("      - {command}\n"));
    }
    out.push_str(&format!(
        "    sources:\n      {MARK}\n      - type: file\n        url: {url}\n        sha256: {sha256}\n        dest-filename: release.deb\n        only-arches:\n          - {arch}\n"
    ));
    out
}

/// Points the release package's source in an existing manifest at `url`, `sha256` and the package's `arch`, leaving the
/// rest as the maintainer wrote it; `None` when the manifest has no marked source.
pub(crate) fn update_manifest(text: &str, url: &str, sha256: &str, arch: &str) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mark = lines.iter().position(|l| l.trim() == MARK)?;
    let mut url_done = false;
    let mut sha_done = false;
    let mut in_arches = false;
    for line in lines.iter_mut().skip(mark + 1) {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        if in_arches && trimmed.starts_with("- ") {
            *line = format!("{indent}- {arch}");
            in_arches = false;
            continue;
        }
        if trimmed.starts_with("- ") && (url_done || sha_done) {
            break;
        }
        if trimmed == "only-arches:" {
            in_arches = true;
            continue;
        }
        if trimmed.starts_with("url:") || trimmed.starts_with("path:") {
            *line = format!("{indent}url: {url}");
            url_done = true;
        } else if trimmed.starts_with("sha256:") {
            *line = format!("{indent}sha256: {sha256}");
            sha_done = true;
        }
    }
    if !url_done {
        return None;
    }
    if !sha_done {
        let at = lines
            .iter()
            .position(|l| l.trim_start().starts_with("url: "))?;
        let indent: String = lines[at].chars().take_while(|c| *c == ' ').collect();
        lines.insert(at + 1, format!("{indent}sha256: {sha256}"));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    Some(out)
}

/// `.deb` files in `dir`, the newest first.
fn debs(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "deb"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    found.into_iter().map(|(_, path)| path).collect()
}

/// `--file`, else the newest `.deb` `package linux` left in `release_dir` or its `packages` folder.
pub(crate) fn deb(file: Option<&Path>, release_dir: &Path) -> Result<PathBuf, String> {
    match file {
        Some(file) => Ok(file.to_path_buf()),
        None => [release_dir.join("packages"), release_dir.to_path_buf()]
            .iter()
            .find_map(|dir| debs(dir).into_iter().next())
            .ok_or_else(|| {
                format!(
                    "no .deb in {}: run cargo parallax package linux --format deb, or pass --file",
                    release_dir.display()
                )
            }),
    }
}

fn sha256_of(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Writes `<out>/<id>.yml` for `deb`, which Flathub downloads from `url`.
pub(crate) fn write(
    id: &str,
    exe: &str,
    deb: &Path,
    url: &str,
    out: &Path,
) -> Result<PathBuf, String> {
    if let Some(problem) = id_problem(id) {
        return Err(format!(
            "app.id {id} {problem}: Flathub names the app by it"
        ));
    }
    if !url.starts_with("https://") {
        return Err(
            "Flathub downloads the package over HTTPS: the URL must start with https://".into(),
        );
    }
    // The URL is written raw into the manifest YAML: whitespace or a newline would
    // inject keys of its own.
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Flathub download URL contains whitespace or control characters".into());
    }
    let arch = deb_arch(deb)
        .ok_or_else(|| format!("{}: not <name>_<version>_<amd64|arm64>.deb", deb.display()))?;
    let sha256 = sha256_of(deb)?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let path = out.join(format!("{id}.yml"));
    let existing = std::fs::read_to_string(&path).ok();
    let text = match existing
        .as_deref()
        .and_then(|text| update_manifest(text, url, &sha256, arch))
    {
        Some(text) => text,
        None => {
            if existing.is_some() {
                println!(
                    "  {} has no `{MARK}` source: writing it anew",
                    path.display()
                );
            }
            manifest(id, exe, url, &sha256, arch)
        }
    };
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("  {} ({arch}, sha256 {})", path.display(), &sha256[..12]);
    Ok(path)
}
