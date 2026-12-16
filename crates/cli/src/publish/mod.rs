//! `cargo parallax publish <store> [--file <package>] [--track <name>] …`: checks a built package against the store's
//! rules, then uploads it to the store's test track. Keys come from the environment or a file named there and are
//! never printed or stored. `--dry-run` checks everything and sends nothing. Releasing to the public needs `--public`.
//! docs/publishing.md. The checks and the store clients are ported from Prism (third_party/prism/PORTED.md); errors
//! there are plain strings, which `CliError::Publish` carries.
// Prism's tests, ported as they are, unwrap.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::panic))]

mod appstore;
mod appstore_review;
mod flathub;
mod jwt;
mod listing;
mod microsoft_store;
pub(crate) mod msix;
mod play;
#[cfg(test)]
mod temp_dir;
mod zip;

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::App;
use crate::config::Config;
use crate::error::CliError;
use crate::version;
use appstore::{AscKey, Expected};

/// Store → (what it takes). To add a store: a row, and its function in `run`.
const STORES: [(&str, &str); 4] = [
    (
        "play",
        "Google Play: an Android App Bundle, to the internal test track",
    ),
    (
        "app-store",
        "App Store Connect: an .ipa, to TestFlight; with --public, then to App Review",
    ),
    (
        "microsoft-store",
        "Microsoft Store: an .msix, as a submission for certification",
    ),
    (
        "flathub",
        "Flathub: the manifest for the .deb, to commit to flathub/<id> (nothing is sent)",
    ),
];

/// Tracks that reach the public: `--public` is needed for them.
const PUBLIC_TRACKS: [&str; 1] = ["production"];

/// Flags after `publish <store>`.
#[derive(Debug, Default, PartialEq)]
pub struct Flags {
    dry_run: bool,
    public: bool,
    draft: bool,
    wait: bool,
    product_id: Option<String>,
    file: Option<PathBuf>,
    track: Option<String>,
    rollout: Option<f64>,
    notes: Option<String>,
    service_account: Option<String>,
    url: Option<String>,
    out: Option<PathBuf>,
}

/// `publish <store> [flags]` → `Some((store, flags))`; `None` when `args` is not `publish`.
pub fn parse(args: &[String]) -> Option<Result<(&'static str, Flags), CliError>> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    let [verb, rest @ ..] = args else {
        return None;
    };
    (verb == "publish").then(|| {
        let usage = || {
            CliError::Usage(format!(
                "publish <{}> [--file <package>] [--track <name>] [--rollout <fraction>] [--draft] [--notes <text>] [--service-account <file>] [--product-id <id>] [--url <https url>] [--out <dir>] [--wait] [--public] [--dry-run]",
                STORES.map(|(name, _)| name).join("|")
            ))
        };
        let [store, flags @ ..] = rest else {
            return Err(usage());
        };
        let (store, _) = STORES
            .iter()
            .find(|(name, _)| name == store)
            .ok_or_else(usage)?;
        let mut parsed = Flags::default();
        let mut rest = flags.iter();
        while let Some(flag) = rest.next() {
            match flag.as_str() {
                "--dry-run" => parsed.dry_run = true,
                "--public" => parsed.public = true,
                "--draft" => parsed.draft = true,
                "--wait" => parsed.wait = true,
                other => {
                    let value = rest.next().ok_or_else(usage)?.clone();
                    match other {
                        "--file" => parsed.file = Some(value.into()),
                        "--track" => parsed.track = Some(value),
                        "--notes" => parsed.notes = Some(value),
                        "--product-id" => parsed.product_id = Some(value),
                        "--url" => parsed.url = Some(value),
                        "--out" => parsed.out = Some(value.into()),
                        "--service-account" => parsed.service_account = Some(value),
                        "--rollout" => {
                            parsed.rollout = Some(value.parse().map_err(|_| {
                                CliError::Usage("--rollout: a fraction like 0.1".into())
                            })?)
                        }
                        _ => return Err(usage()),
                    }
                }
            }
        }
        Ok((*store, parsed))
    })
}

pub fn command(
    app_dir: &Path,
    config: &Config,
    store: &str,
    flags: &Flags,
) -> Result<(), CliError> {
    let app = App::find(app_dir)?;
    let version = config.version(&app.package.version).to_string();
    let result = listing::read(&app_dir.join("store")).and_then(|listing| match store {
        "play" => google_play(&app, config, &version, flags, &listing),
        "microsoft-store" => microsoft_store(config, flags),
        "flathub" => flathub(&app, config, flags),
        _ => app_store(config, &version, flags, &listing),
    });
    result.map_err(CliError::Publish)
}

fn heading(dry_run: bool, what: &str) {
    println!(
        "\n{}{what}",
        match dry_run {
            true => "Dry run (no network): ",
            false => "",
        }
    );
}

/// The package to send: `--file`, else what `build` wrote (`default`).
fn package(flags: &Flags, default: Option<PathBuf>, how: &str) -> Result<PathBuf, String> {
    let file = flags
        .file
        .clone()
        .or(default)
        .ok_or_else(|| format!("no package: pass --file, or {how}"))?;
    file.exists()
        .then_some(file.clone())
        .ok_or_else(|| format!("{} does not exist", file.display()))
}

// --- Google Play ---------------------------------------------------------------------

/// The service account's key: `--service-account <file>`, else `PARALLAX_PLAY_SERVICE_ACCOUNT` (a path or the JSON).
/// A command line is visible to every user of the machine, so the flag takes a path only.
fn service_account(flags: &Flags) -> Result<play::ServiceAccount, String> {
    if flags
        .service_account
        .as_deref()
        .is_some_and(|s| s.trim_start().starts_with('{'))
    {
        return Err("--service-account takes the JSON key's path, not its contents (a command line is visible to other users)".into());
    }
    let source = flags
        .service_account
        .clone()
        .or_else(|| std::env::var("PARALLAX_PLAY_SERVICE_ACCOUNT").ok())
        .filter(|s| !s.is_empty())
        .ok_or(
            "set PARALLAX_PLAY_SERVICE_ACCOUNT to the service account's JSON key (a path or its contents), or pass its path with --service-account",
        )?;
    let json = match source.trim_start().starts_with('{') {
        true => source,
        false => std::fs::read_to_string(&source).map_err(|e| format!("{source}: {e}"))?,
    };
    play::ServiceAccount::parse(&json)
}

/// The release bundle `build android --release` wrote under the generated Gradle project, if there is one.
fn built_bundle(app: &App) -> Option<PathBuf> {
    let dir = app
        .generated("android")
        .join("build/outputs/bundle/release");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|e| e == "aab"))
}

fn google_play(
    app: &App,
    config: &Config,
    version: &str,
    flags: &Flags,
    listing: &[listing::Locale],
) -> Result<(), String> {
    let aab = package(
        flags,
        built_bundle(app),
        "run cargo parallax build android --release --aab",
    )?;
    let track = flags.track.clone().unwrap_or_else(|| "internal".into());
    if PUBLIC_TRACKS.contains(&track.as_str()) && !flags.public {
        return Err(format!(
            "the {track} track reaches the public: add --public to say so (the default is the internal test track)"
        ));
    }
    let bundletool = std::env::var_os("PARALLAX_BUNDLETOOL")
        .map(PathBuf::from)
        .unwrap_or_else(|| "bundletool".into());
    let info = play::inspect(&aab, &bundletool)?;
    heading(flags.dry_run, &format!("Google Play: {}", aab.display()));
    println!(
        "  bundle   {} {} ({}), API {}–{}, signed by {}",
        info.package,
        info.version_name,
        info.version_code,
        info.min_sdk,
        info.target_sdk,
        info.signer.as_deref().unwrap_or("nobody Play takes")
    );
    for (lib, align) in &info.native_libs {
        let pages = align.map_or("not a 64-bit library".to_string(), |a| {
            format!("{a}-byte pages")
        });
        println!("  native   {lib} ({pages})");
    }
    info.check(&config.id)?;
    let status = match (flags.draft, flags.rollout) {
        (true, Some(_)) => return Err("--draft and --rollout do not go together".into()),
        (true, None) => "draft",
        (false, Some(_)) => "inProgress",
        (false, None) => "completed",
    };
    let release = play::Release {
        package: info.package.clone(),
        version_code: info.version_code,
        version_name: info.version_name.clone(),
        track,
        status: status.into(),
        user_fraction: flags.rollout,
        notes: flags.notes.clone(),
    };
    release.check()?;
    let account = service_account(flags)?;
    let endpoints = play::Endpoints::google();
    // Signing the token request proves the key works before any upload.
    account.assertion(jwt::now(), &endpoints.token)?;
    println!("  account  {}", account.client_email);
    println!("  release  {} on the {} track", status, release.track);
    let _ = version;
    let size = std::fs::metadata(&aab).map(|m| m.len()).unwrap_or(0);
    if flags.dry_run {
        println!("  would send:");
        for step in endpoints.plan(&release, size) {
            println!("    {step}");
        }
        for line in listing::summary(listing) {
            println!("    listing {line} (in the same edit)");
        }
        println!("Everything checks out. Run without --dry-run to upload.");
        return Ok(());
    }
    let edit = play::publish_listed(&account, &endpoints, &release, &aab, listing)?;
    println!(
        "Released {} ({}) on the {} track (edit {edit}).",
        release.version_name, release.version_code, release.track
    );
    if status == "draft" {
        println!("It is a draft: roll it out in the Play Console.");
    }
    Ok(())
}

// --- App Store Connect ---------------------------------------------------------------

fn xcrun_line(args: &[String]) -> String {
    // For display (copy-paste): single-quote any arg holding a character outside the
    // shell-safe set, escaping embedded single quotes the shell way. Execution always
    // uses argv, never this.
    let safe = |c: char| c.is_ascii_alphanumeric() || "_./=:,@+-".contains(c);
    let quoted: Vec<String> = args
        .iter()
        .map(|a| match a.is_empty() || !a.chars().all(safe) {
            true => format!("'{}'", a.replace('\'', "'\\''")),
            false => a.clone(),
        })
        .collect();
    format!("xcrun {}", quoted.join(" "))
}

/// The App Store Connect API key, from the environment (`PARALLAX_ASC_KEY_ID`, `…_ISSUER_ID`, `…_KEY`: a `.p8` path).
fn asc_key() -> Result<AscKey, String> {
    let key = AscKey::from_env()?.ok_or(
        "set PARALLAX_ASC_KEY_ID, PARALLAX_ASC_ISSUER_ID and PARALLAX_ASC_KEY (an App Store Connect API key: Users and Access › Integrations)",
    )?;
    key.check()?;
    Ok(key)
}

/// An .ipa goes to TestFlight; with `--public`, its build is then put on the App Store version and submitted for App
/// Review, and Apple releases it when it approves.
fn app_store(
    config: &Config,
    version: &str,
    flags: &Flags,
    listing: &[listing::Locale],
) -> Result<(), String> {
    let ipa = package(
        flags,
        None,
        "export an .ipa from Xcode's archive of the build",
    )?;
    let (build_name, build) = version::apple(version);
    heading(
        flags.dry_run,
        &format!("App Store Connect: {}", ipa.display()),
    );
    let key = asc_key()?;
    println!("  api key  {} (issuer {})", key.id, key.issuer);
    let expected = Expected {
        bundle_id: &config.id,
        version: &build_name,
        build: &build,
        identities: &["Apple Distribution", "iPhone Distribution"],
        strict: !flags.dry_run,
    };
    let report = appstore::check_ipa(&ipa, &expected)?;
    report.print();
    if !report.problems.is_empty() {
        return Err(format!(
            "{} problem(s): fix them first",
            report.problems.len()
        ));
    }
    let args = appstore::altool_upload(&ipa, &key);
    if flags.dry_run {
        println!("  would run: {}", xcrun_line(&args));
        if flags.public {
            println!("  would then submit {build_name} ({build}) for App Review");
            for line in listing::summary(listing) {
                println!("  listing  {line}");
            }
        }
        println!("Everything checks out. Run without --dry-run to upload.");
        return Ok(());
    }
    let status = Command::new("xcrun")
        .args(&args)
        .status()
        .map_err(|e| format!("xcrun altool: {e}"))?;
    if !status.success() {
        return Err(format!("altool --upload-package failed ({status})"));
    }
    println!(
        "Uploaded {build_name} ({build}). App Store Connect processes it, then it shows in TestFlight."
    );
    if flags.public {
        review(&key, &config.id, &build_name, &build, listing)?;
    }
    Ok(())
}

/// `--public`: waits for Apple to process the build, then submits it for App Review.
fn review(
    key: &AscKey,
    bundle_id: &str,
    version: &str,
    build: &str,
    listing: &[listing::Locale],
) -> Result<(), String> {
    let mut transport = microsoft_store::http();
    let mut asc = appstore_review::Asc {
        transport: &mut transport,
        key,
        now: jwt::now,
    };
    let wait = appstore_review::Wait {
        timeout: std::time::Duration::from_secs(30 * 60),
        poll: std::time::Duration::from_secs(30),
        sleep: std::thread::sleep,
    };
    appstore_review::submit_for_review(
        &mut asc,
        &wait,
        bundle_id,
        version,
        build,
        |asc, app, version_id, released_before| {
            listing::write_app_store(asc, listing, app, version_id, released_before)
        },
    )
    .map_err(|e| format!("{e:#}"))
}

// --- Flathub -------------------------------------------------------------------------

/// Flathub takes no uploads: an app is a repository whose manifest names the release `.deb` by URL and SHA-256. This
/// writes (or updates) that manifest; the pull request to `flathub/<id>` is the maintainer's.
fn flathub(app: &App, config: &Config, flags: &Flags) -> Result<(), String> {
    let release = app
        .metadata
        .target_directory
        .join(crate::cargo::Profile::Release.row().dir);
    let deb = flathub::deb(flags.file.as_deref(), &release)?;
    let url = flags.url.clone().ok_or(
        "pass --url, the https address the .deb will be downloaded from (a GitHub release's asset)",
    )?;
    let exe = app.package.bin().map_err(|e| e.to_string())?;
    let out = flags
        .out
        .clone()
        .unwrap_or_else(|| release.join("flathub").join(&config.id));
    heading(flags.dry_run, &format!("Flathub: {}", deb.display()));
    if flags.dry_run {
        let arch = flathub::deb_arch(&deb).ok_or("the .deb's name has no amd64 or arm64")?;
        println!(
            "  would write {}/{}.yml for {arch}, from {url}",
            out.display(),
            config.id
        );
        return Ok(());
    }
    let manifest = flathub::write(&config.id, &exe, &deb, &url, &out)?;
    println!(
        "Commit {} to flathub/{} and open a pull request: Flathub builds and publishes it once merged.",
        manifest.display(),
        config.id
    );
    Ok(())
}

// --- Microsoft Store -----------------------------------------------------------------

/// An `.msix` goes in as a new submission, a copy of the last published one, and the Store certifies it. The Store
/// signs what it publishes, so the package is unsigned. A submission is for the public once certified: `--public`
/// says so, and without a `--dry-run` it is needed.
fn microsoft_store(config: &Config, flags: &Flags) -> Result<(), String> {
    let msix = package(
        flags,
        None,
        "run cargo parallax package windows --format msix",
    )?;
    if msix.extension().is_none_or(|e| e != "msix") {
        return Err(format!(
            "{} is not an MSIX package: cargo parallax package windows --format msix makes one",
            msix.display()
        ));
    }
    let product_id = flags
        .product_id
        .clone()
        .or_else(|| config.windows.store_product_id.clone())
        .ok_or("set [windows] store_product_id in parallax.toml to the app's Store ID (Partner Center › Product identity), or pass --product-id")?;
    heading(
        flags.dry_run,
        &format!("Microsoft Store: {}", msix.display()),
    );
    if flags.dry_run {
        let name = microsoft_store::app_name(&product_id).map_err(|e| format!("{e:#}"))?;
        println!("  app      {product_id}: {name}");
        println!("Credentials and the app check out. Run without --dry-run to submit.");
        return Ok(());
    }
    if !flags.public {
        return Err("a Store submission is published when it passes certification: add --public to say so (--dry-run checks the credentials and the app first)".into());
    }
    let notes: Vec<_> = flags.notes.iter().map(|n| (None, n.clone())).collect();
    microsoft_store::send(&microsoft_store::Send {
        package: &msix,
        product_id: &product_id,
        notes: &notes,
        wait: flags.wait,
    })
    .map_err(|e| format!("{e:#}"))
}
