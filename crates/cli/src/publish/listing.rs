// Ported from longbridge/nsh crates/nsh-cli/src/store.rs @ e7587d98f (the folder layout, `valid_locale`, `image_kind`) and
// publish_ios.rs (`write_listing`, `upsert`, `app_info`, `write_screenshots`, `validate_operations`). Copyright 2026
// Longbridge. Apache-2.0, see third_party/nsh/LICENSE-APACHE. Ledger: third_party/nsh/PORTED.md. Parallax changes: the
// listing is only the `store/` folder (no `nsh.json` keys); texts are one table of file, store attribute and table; the
// screenshots' upload headers are only Content-Type; iOS only; Google Play's part is play.rs's.
//! The store listing an app ships with: texts and pictures from a `store/` folder beside parallax.toml, uploaded by
//! `cargo parallax publish app-store --public` and `publish play`.
//!
//! ```text
//! store/<locale>/name.txt  subtitle.txt  short_description.txt  description.txt  keywords.txt
//!                promotional_text.txt  release_notes.txt  support_url.txt  marketing_url.txt  privacy_policy_url.txt
//!                screenshots/phone/01.png  screenshots/tablet/01.png
//! ```
//!
//! Locales are BCP 47 tags (`en-US`, `zh-Hans`). A file that is not there leaves that text as the store has it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail, ensure};
use serde_json::{Value, json};

use super::appstore_review::{Asc, id_of, link, resource_id};
use super::microsoft_store::Request;

/// Where a text goes in App Store Connect: the version's localization, or the app's info localization (shared by the
/// versions of a platform).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Table {
    Version,
    Info,
}

/// File (without `.txt`) → its App Store Connect attribute and table. To list another text: add a row.
pub(crate) const APP_STORE_TEXTS: [(&str, &str, Table); 9] = [
    ("description", "description", Table::Version),
    ("keywords", "keywords", Table::Version),
    ("promotional_text", "promotionalText", Table::Version),
    ("release_notes", "whatsNew", Table::Version),
    ("support_url", "supportUrl", Table::Version),
    ("marketing_url", "marketingUrl", Table::Version),
    ("name", "name", Table::Info),
    ("subtitle", "subtitle", Table::Info),
    ("privacy_policy_url", "privacyPolicyUrl", Table::Info),
];

/// File → Google Play's listing field.
pub(crate) const PLAY_TEXTS: [(&str, &str); 3] = [
    ("name", "title"),
    ("short_description", "shortDescription"),
    ("description", "fullDescription"),
];

/// Screenshot folder (a device class) → App Store Connect's display type and Google Play's image type. To add a class:
/// a row (the folder name is the class).
pub(crate) const SCREENSHOTS: [(&str, &str, &str); 2] = [
    ("phone", "APP_IPHONE_67", "phoneScreenshots"),
    ("tablet", "APP_IPAD_PRO_3GEN_129", "tenInchScreenshots"),
];

/// One locale of the folder.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Locale {
    pub tag: String,
    /// File name without `.txt` → its text, trimmed.
    pub texts: BTreeMap<String, String>,
    /// Device class → images in name order.
    pub screenshots: BTreeMap<String, Vec<PathBuf>>,
}

fn valid_locale(tag: &str) -> bool {
    let mut parts = tag.split('-');
    parts
        .next()
        .is_some_and(|p| (2..=3).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_alphabetic()))
        && parts.all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_alphanumeric()))
}

fn image_kind(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

/// The locales of `dir` (`store/`); empty when there is no such folder.
pub(crate) fn read(dir: &Path) -> Result<Vec<Locale>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut locales = Vec::new();
    for entry in entries.flatten().filter(|e| e.path().is_dir()) {
        let tag = entry.file_name().to_string_lossy().into_owned();
        if !valid_locale(&tag) {
            return Err(format!(
                "{}: {tag} is not a locale tag (en-US, zh-Hans)",
                dir.display()
            ));
        }
        let mut locale = Locale {
            tag,
            ..Locale::default()
        };
        for file in std::fs::read_dir(entry.path())
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "txt")
                && let Some(name) = path.file_stem().and_then(|s| s.to_str())
            {
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                locale
                    .texts
                    .insert(name.to_string(), text.trim().to_string());
            }
        }
        for (class, _, _) in SCREENSHOTS {
            let folder = entry.path().join("screenshots").join(class);
            let mut images: Vec<PathBuf> = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| image_kind(p).is_some())
                .collect();
            images.sort();
            if !images.is_empty() {
                locale.screenshots.insert(class.to_string(), images);
            }
        }
        locales.push(locale);
    }
    locales.sort_by(|a, b| a.tag.cmp(&b.tag));
    Ok(locales)
}

/// What each locale would send, one line each, for `--dry-run`.
pub(crate) fn summary(locales: &[Locale]) -> Vec<String> {
    locales
        .iter()
        .map(|l| {
            let images: usize = l.screenshots.values().map(Vec::len).sum();
            format!("{}: {} texts, {images} screenshots", l.tag, l.texts.len())
        })
        .collect()
}

/// Writes every locale to the App Store version `version_id` of app `app_id` (App Store Connect's numeric id).
pub(crate) fn write_app_store(
    asc: &mut Asc,
    locales: &[Locale],
    app_id: &str,
    version_id: &str,
    released_before: bool,
) -> anyhow::Result<()> {
    if locales.is_empty() {
        return Ok(());
    }
    let existing = asc.list(&format!(
        "appStoreVersions/{version_id}/appStoreVersionLocalizations"
    ))?;
    let app_info = app_info(asc, app_id)?;
    let info_existing = match &app_info {
        Some((info, _)) => asc.list(&format!("appInfos/{info}/appInfoLocalizations"))?,
        None => Vec::new(),
    };
    for locale in locales {
        let attributes = |table: Table| {
            let mut map = serde_json::Map::new();
            for (file, attribute, of) in APP_STORE_TEXTS {
                // The first version takes no release notes.
                if of != table || (file == "release_notes" && !released_before) {
                    continue;
                }
                if let Some(text) = locale.texts.get(file) {
                    map.insert(attribute.into(), json!(text));
                }
            }
            map
        };
        let localization_id = upsert(
            asc,
            "appStoreVersionLocalizations",
            &existing,
            &locale.tag,
            attributes(Table::Version),
            ("appStoreVersion", "appStoreVersions", version_id),
        )?;
        let info = attributes(Table::Info);
        match (&app_info, info.is_empty()) {
            (_, true) => {}
            (None, false) => {
                bail!("the app has no App Store info for its name, subtitle or privacy policy URL")
            }
            // A version in review or on sale locks the app info: the rest of the listing still goes.
            (Some((_, false)), false) => println!(
                "  {}: name, subtitle and privacy policy URL stay as they are: the app info is locked",
                locale.tag
            ),
            (Some((info_id, true)), false) => {
                upsert(
                    asc,
                    "appInfoLocalizations",
                    &info_existing,
                    &locale.tag,
                    info,
                    ("appInfo", "appInfos", info_id),
                )?;
            }
        }
        for (class, display, _) in SCREENSHOTS {
            if let Some(paths) = locale.screenshots.get(class) {
                write_screenshots(asc, &localization_id, display, paths)?;
            }
        }
        println!("  App Store listing for {} is up to date", locale.tag);
    }
    Ok(())
}

/// Updates the localization of `locale` among `existing`, or creates it; returns its ID.
fn upsert(
    asc: &mut Asc,
    kind: &str,
    existing: &[Value],
    locale: &str,
    attributes: serde_json::Map<String, Value>,
    (relation, parent_kind, parent): (&str, &str, &str),
) -> anyhow::Result<String> {
    if let Some(found) = existing
        .iter()
        .find(|l| l["attributes"]["locale"].as_str() == Some(locale))
    {
        let id = id_of(found)?.to_owned();
        if !attributes.is_empty() {
            asc.call(
                "PATCH",
                &format!("{kind}/{id}"),
                Some(json!({"data":{"type":kind, "id":id, "attributes":attributes}})),
            )?;
        }
        return Ok(id);
    }
    let mut attributes = attributes;
    attributes.insert("locale".into(), json!(locale));
    let created = asc.call(
        "POST",
        kind,
        Some(json!({"data":{"type":kind, "attributes":attributes,
            "relationships":{relation:link(parent_kind, parent)}}})),
    )?;
    Ok(resource_id(&created)?.to_owned())
}

/// The app info to write names to and whether it can be edited: once a version is in review or on sale it is locked.
fn app_info(asc: &mut Asc, app_id: &str) -> anyhow::Result<Option<(String, bool)>> {
    let infos = asc.list(&format!("apps/{app_id}/appInfos"))?;
    let is_editable = |info: &&Value| {
        let state = info["attributes"]["state"]
            .as_str()
            .or(info["attributes"]["appStoreState"].as_str());
        state.is_some_and(|s| s == "PREPARE_FOR_SUBMISSION" || s == "READY_FOR_REVIEW")
    };
    if let Some(info) = infos.iter().find(is_editable) {
        return Ok(Some((id_of(info)?.to_owned(), true)));
    }
    infos
        .first()
        .map(|info| id_of(info).map(|id| (id.to_owned(), false)))
        .transpose()
}

/// One part of an uploaded file, as App Store Connect asks for it.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadOperation {
    method: String,
    url: String,
    offset: u64,
    length: u64,
    #[serde(default)]
    request_headers: Vec<UploadHeader>,
}

#[derive(serde::Deserialize)]
struct UploadHeader {
    name: String,
    value: String,
}

/// The parts cover the file exactly, over HTTPS, each by PUT.
fn validate_operations(operations: &[UploadOperation], size: u64) -> anyhow::Result<()> {
    let mut ranges = Vec::new();
    for op in operations {
        ensure!(op.url.starts_with("https://"), "upload URL must use HTTPS");
        ensure!(op.method == "PUT", "unsupported upload method");
        let end = op
            .offset
            .checked_add(op.length)
            .context("upload range overflow")?;
        ensure!(
            op.length > 0 && end <= size,
            "upload range exceeds the file"
        );
        ranges.push((op.offset, end));
    }
    ranges.sort_unstable();
    let mut cursor = 0;
    for (start, end) in ranges {
        ensure!(
            start == cursor,
            "upload ranges must cover the file without gaps or overlaps"
        );
        cursor = end;
    }
    ensure!(
        cursor == size && size > 0,
        "upload operations do not cover the file"
    );
    Ok(())
}

/// Replaces a screenshot set with `paths`, unless it already holds the same images in the same order.
fn write_screenshots(
    asc: &mut Asc,
    localization_id: &str,
    display: &str,
    paths: &[PathBuf],
) -> anyhow::Result<()> {
    let mut images = Vec::new();
    for path in paths {
        let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .context("screenshot file name must be UTF-8")?
            .to_owned();
        let sum = format!("{:x}", md5::compute(&bytes));
        images.push((name, bytes, sum));
    }
    let sets = asc.list(&format!(
        "appStoreVersionLocalizations/{localization_id}/appScreenshotSets?filter[screenshotDisplayType]={display}"
    ))?;
    let set_id = match sets.first() {
        Some(set) => id_of(set)?.to_owned(),
        None => {
            let created = asc.call(
                "POST",
                "appScreenshotSets",
                Some(json!({"data":{"type":"appScreenshotSets",
                    "attributes":{"screenshotDisplayType":display},
                    "relationships":{"appStoreVersionLocalization":link("appStoreVersionLocalizations", localization_id)}}})),
            )?;
            resource_id(&created)?.to_owned()
        }
    };
    let current = asc.list(&format!("appScreenshotSets/{set_id}/appScreenshots"))?;
    let same = current.len() == images.len()
        && current.iter().zip(&images).all(|(shot, (_, _, sum))| {
            shot["attributes"]["sourceFileChecksum"].as_str() == Some(sum)
        });
    if same {
        return Ok(());
    }
    for shot in &current {
        asc.call("DELETE", &format!("appScreenshots/{}", id_of(shot)?), None)?;
    }
    for (name, bytes, sum) in images {
        let reserved = asc.call(
            "POST",
            "appScreenshots",
            Some(json!({"data":{"type":"appScreenshots",
                "attributes":{"fileName":name, "fileSize":bytes.len()},
                "relationships":{"appScreenshotSet":link("appScreenshotSets", &set_id)}}})),
        )?;
        let shot_id = resource_id(&reserved)?.to_owned();
        let operations: Vec<UploadOperation> =
            serde_json::from_value(reserved["data"]["attributes"]["uploadOperations"].clone())
                .context("read screenshot upload operations")?;
        validate_operations(&operations, bytes.len() as u64)?;
        let kind = image_kind(Path::new(&name)).unwrap_or("application/octet-stream");
        for op in &operations {
            let start = op.offset as usize;
            // Delivery requests never carry the API token; of Apple's headers only Content-Type is sent.
            let content_type = op
                .request_headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case("content-type"))
                .map_or_else(|| kind.to_owned(), |h| h.value.clone());
            let response = asc.transport.send(Request {
                method: "PUT",
                url: op.url.clone(),
                headers: vec![("Content-Type", content_type)],
                body: bytes[start..start + op.length as usize].to_vec(),
            });
            ensure!(
                response.is_ok_and(|r| (200..300).contains(&r.status)),
                "screenshot {name} transfer failed"
            );
        }
        asc.call(
            "PATCH",
            &format!("appScreenshots/{shot_id}"),
            Some(json!({"data":{"type":"appScreenshots", "id":shot_id,
                "attributes":{"uploaded":true, "sourceFileChecksum":sum}}})),
        )?;
    }
    println!("  uploaded {} {display} screenshots", paths.len());
    Ok(())
}
