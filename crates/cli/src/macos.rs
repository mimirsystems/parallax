//! `cargo parallax run|build macos [--release]`: the app crate's bin built per `macos.archs`, wrapped in a real
//! `.app` (Info.plist, AppIcon.icns, ad-hoc signature), then run from inside the bundle so AppKit reads its Info.plist.
//! docs/cli-desktop.md. Decisions are pure functions over plain values; `bundle` is the thin shell.
//!
//! `info_plist`'s settings are ported from flutter/flutter
//! packages/flutter_tools/templates/app/macos.tmpl/Runner/Configs/AppInfo.xcconfig.tmpl @ 3.50.1 (the Info.plist
//! template is templates/macos/Info.plist). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
//! third_party/flutter/LICENSE.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{App, Profile, step};
use crate::config::Config;
use crate::error::CliError;
use crate::macos_sign::{self, Mode, Signing};
use crate::template::{self, render, write, xml_escape};
use crate::{Verb, icon, plugin, version};

/// One macOS CPU architecture.
#[derive(Debug, PartialEq)]
pub struct Arch {
    /// Name in `parallax.toml`, as `lipo`, clang, swiftc and Apple name it.
    pub name: &'static str,
    pub rust_target: &'static str,
}

/// Arch → Rust target. To add one: add a row (and `rustup target add` its Rust target).
pub const ARCHS: [Arch; 2] = [
    Arch {
        name: "arm64",
        rust_target: "aarch64-apple-darwin",
    },
    Arch {
        name: "x86_64",
        rust_target: "x86_64-apple-darwin",
    },
];

/// GPUI's minimum macOS: gpui_apple's build.rs compiles its Metal shaders with `-mmacosx-version-min=12.0`. The Rust
/// and the plugins' Swift are built for it too; Swift reaches newer APIs through `@available`.
const MIN_MACOS: &str = "12.0";

const INFO_PLIST: &str = include_str!("../templates/macos/Info.plist");

/// `build macos [--release] [--notarize <keychain profile>] [--dry-run]` makes, signs and (with a profile) notarizes
/// the bundle; `run macos [--release] [-- <app args>]` also runs it, the app's arguments going to the bundle's
/// executable.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<(), CliError> {
    let flags = parse_flags(verb, flags)?;
    // Checked before the long build.
    let signing = macos_sign::resolve(verb, &config.macos, flags.notarize)?;
    let signing = match flags.dmg {
        true => signing.with_dmg(),
        false => signing,
    };
    let executable = bundle(app_dir, config, flags.profile, &signing, flags.mode)?;
    if verb == Verb::Build {
        return Ok(());
    }
    // Run from inside the bundle (not `open`), so the logs stream here and Ctrl-C stops the app.
    println!("cargo parallax: running {}", executable.display());
    step(
        Command::new(&executable).args(app),
        "the app",
        "Run cargo parallax build macos and check the bundle",
        String::new(),
    )
}

/// `macos` flags after the verb.
#[derive(Debug, PartialEq)]
struct Flags {
    profile: Profile,
    /// `--notarize <keychain profile>`: the notarytool keychain profile's name.
    notarize: Option<String>,
    mode: Mode,
    /// `--dmg` (`build` only): pack the dmg whatever `macos.dmg` says; `cargo parallax package macos` passes it.
    dmg: bool,
}

/// `[--release]`; `build` also `[--notarize <keychain profile>] [--dry-run] [--dmg]` (`run` only signs, for this Mac).
fn parse_flags(verb: Verb, args: &[String]) -> Result<Flags, CliError> {
    let mut flags = Flags {
        profile: Profile::Debug,
        notarize: None,
        mode: Mode::Execute,
        dmg: false,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match (verb, arg.as_str()) {
            (_, "--release") => flags.profile = Profile::Release,
            (Verb::Build, "--notarize") => {
                let profile = rest.next().filter(|p| !p.starts_with("--"));
                flags.notarize = Some(profile.ok_or(CliError::NoKeychainProfile)?.clone());
            }
            (Verb::Build, "--dry-run") => flags.mode = Mode::DryRun,
            (Verb::Build, "--dmg") => flags.dmg = true,
            (Verb::Run, "--notarize" | "--dry-run" | "--dmg") => {
                return Err(CliError::Usage(format!(
                    "{arg} is for build macos; run macos signs for this Mac only"
                )));
            }
            (_, other) => return Err(CliError::Usage(format!("unknown argument {other:?}"))),
        }
    }
    Ok(flags)
}

/// Builds, assembles and signs the bundle (and, for `build`, notarizes and packs it as `signing` says); returns the
/// executable inside it.
fn bundle(
    app_dir: &Path,
    config: &Config,
    profile: Profile,
    signing: &Signing,
    mode: Mode,
) -> Result<PathBuf, CliError> {
    // Checked before the long build, like the icon.
    bundle_name(&config.name)?;
    // Rendered before the long build so a bad SVG fails fast.
    let icon = match &config.icon {
        Some(icon) => Some(icon::AppIcon::read(app_dir, icon)?.icns()?),
        None => None,
    };
    let cargo_app = App::find(app_dir)?;
    let bin = cargo_app.package.bin()?;
    let bin = bin.as_str();

    let archs = &config.macos.archs;
    let plugins = plugin::plugins(&cargo_app.metadata, &cargo_app.package)?;
    let mut native = plugin::apple(&plugins, &plugin::MACOS, &plugin::plist_keys(INFO_PLIST))?;
    for (key, value) in crate::file_types::plist(&config.file_types, &config.id) {
        native.set_info_plist(key, value);
    }
    let mut built = Vec::new();
    // One cargo build per arch: each links its own arch's plugin objects.
    for arch in archs {
        let link_args = plugin::link_apple(
            &native,
            &plugin::MACOS,
            "macosx",
            &format!("{}-apple-macos{MIN_MACOS}", arch.name),
            &cargo_app.artifact(arch.rust_target, profile, "parallax-plugins"),
        )?;
        cargo_app.build(
            &["--bin", bin],
            profile,
            &[arch.rust_target],
            &[("MACOSX_DEPLOYMENT_TARGET", OsStr::new(MIN_MACOS))],
            &link_args,
        )?;
        built.push(cargo_app.artifact(arch.rust_target, profile, bin));
    }

    let app = cargo_app
        .generated("macos")
        .join(bundle_name(&config.name)?);
    template::clear(&app)?;
    let contents = app.join("Contents");
    let plist = info_plist(
        config,
        bin,
        config.version(&cargo_app.package.version),
        icon.is_some(),
        plugin::plist_entries(&native),
    );
    write(&contents.join("Info.plist"), plist.as_bytes())?;
    if let Some(icns) = &icon {
        write(&contents.join("Resources/AppIcon.icns"), icns)?;
    }
    write(
        &contents.join("Resources/PrivacyInfo.xcprivacy"),
        config.privacy.plist().as_bytes(),
    )?;
    template::copy_assets(app_dir, config, &contents.join("Resources/assets"))?;
    let macos_dir = contents.join("MacOS");
    std::fs::create_dir_all(&macos_dir).map_err(|source| CliError::Io {
        path: macos_dir.clone(),
        source,
    })?;
    let executable = macos_dir.join(bin);
    match built.as_slice() {
        [one] => std::fs::copy(one, &executable)
            .map(|_| ())
            .map_err(|source| CliError::Io {
                path: one.clone(),
                source,
            })?,
        several => step(
            Command::new("lipo")
                .arg("-create")
                .args(several)
                .arg("-output")
                .arg(&executable),
            "lipo -create",
            XCODE_FIX,
            String::new(),
        )?,
    }
    if native.has_swift() {
        // Xcode's own step: copies in the Swift libraries macOS `MIN_MACOS` lacks, only those the binary needs (the
        // rest are in /usr/lib/swift). The signing plan below covers them.
        step(
            Command::new("xcrun")
                .args(["swift-stdlib-tool", "--copy", "--platform", "macosx"])
                .arg("--scan-executable")
                .arg(&executable)
                .arg("--destination")
                .arg(contents.join("Frameworks")),
            "swift-stdlib-tool",
            XCODE_FIX,
            String::new(),
        )?;
    }
    println!("cargo parallax: bundle at {}", app.display());
    let mut nested = Vec::new();
    macos_sign::nested_code(&contents, &mut nested);
    macos_sign::run(&macos_sign::plan(signing, app_dir, &app, &nested), mode)?;
    Ok(executable)
}

pub const XCODE_FIX: &str = "Install the Xcode command line tools: xcode-select --install";

/// `<app.name>.app`, the bundle's directory and the name Finder shows. A `/` would put it outside the build directory,
/// a `:` is Finder's `/`, a leading `.` hides it (and `..` climbs), and control characters break paths: each is refused.
fn bundle_name(name: &str) -> Result<String, CliError> {
    match name.is_empty()
        || name.starts_with('.')
        || name.contains(['/', ':'])
        || name.chars().any(char::is_control)
    {
        true => Err(CliError::BadBundleName(name.to_string())),
        false => Ok(format!("{name}.app")),
    }
}

/// Info.plist from the template; every value XML-escaped. `plugin_plist`: the plugins' entries (plugin.rs).
fn info_plist(
    config: &Config,
    executable: &str,
    version: &str,
    has_icon: bool,
    plugin_plist: String,
) -> String {
    let (build_name, build_number) = version::apple(version);
    let vars = [
        ("executable", xml_escape(executable)),
        ("icon_file", if has_icon { "AppIcon" } else { "" }.into()),
        ("id", xml_escape(&config.id)),
        ("name", xml_escape(&config.name)),
        ("build_name", build_name),
        ("build_number", build_number),
        ("min_macos", MIN_MACOS.into()),
        (
            "touch_native",
            if config.macos.touch_native {
                "<true/>"
            } else {
                "<false/>"
            }
            .into(),
        ),
        ("plugin_plist", plugin_plist),
    ];
    render(INFO_PLIST, &vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_table() {
        // (parallax.toml name, Rust target): `lipo -archs` names.
        let cases = [
            ("arm64", "aarch64-apple-darwin"),
            ("x86_64", "x86_64-apple-darwin"),
        ];
        assert_eq!(ARCHS.len(), cases.len(), "every arch row has a case");
        for (arch, (name, target)) in ARCHS.iter().zip(cases) {
            assert_eq!((arch.name, arch.rust_target), (name, target));
        }
    }

    #[test]
    fn parse_flags_table() {
        // (row name, verb, flags, expected (profile dir, --notarize profile, mode) or the error variant)
        type Case = (
            &'static str,
            Verb,
            &'static [&'static str],
            Result<(&'static str, Option<&'static str>, Mode), &'static str>,
        );
        let cases: [Case; 9] = [
            ("none", Verb::Build, &[], Ok(("debug", None, Mode::Execute))),
            (
                "release",
                Verb::Run,
                &["--release"],
                Ok(("release", None, Mode::Execute)),
            ),
            (
                "release, notarize, dry run",
                Verb::Build,
                &["--release", "--notarize", "notary", "--dry-run"],
                Ok(("release", Some("notary"), Mode::DryRun)),
            ),
            (
                "--notarize without a name",
                Verb::Build,
                &["--notarize"],
                Err("NoKeychainProfile"),
            ),
            (
                "--notarize followed by a flag",
                Verb::Build,
                &["--notarize", "--release"],
                Err("NoKeychainProfile"),
            ),
            (
                "--notarize on run",
                Verb::Run,
                &["--notarize", "notary"],
                Err("Usage"),
            ),
            ("--dry-run on run", Verb::Run, &["--dry-run"], Err("Usage")),
            ("unknown flag", Verb::Build, &["--sign"], Err("Usage")),
            (
                "no --signing-identity flag: the identity lives in parallax.toml",
                Verb::Build,
                &["--signing-identity", "x"],
                Err("Usage"),
            ),
        ];
        for (name, verb, args, want) in cases {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let got = parse_flags(verb, &args)
                .map(|f| (f.profile.row().dir, f.notarize, f.mode))
                .map_err(|e| e.variant());
            let want = want
                .map(|(dir, notarize, mode)| (dir, notarize.map(String::from), mode))
                .map_err(String::from);
            assert_eq!(got, want, "{name}");
        }
    }

    fn config(name: &str, touch_native: bool) -> Config {
        let mut config =
            Config::parse("[app]\nname = \"x\"\nid = \"io.github.xuckless.parallax.hello\"\n")
                .expect("test parallax.toml");
        config.name = name.into();
        config.macos.touch_native = touch_native;
        config
    }

    #[test]
    fn bundle_name_table() {
        // (row name, app.name, expected bundle directory or the error variant)
        let cases = [
            ("plain", "Hello", Ok("Hello.app")),
            ("spaces and &", "Tom & Jerry", Ok("Tom & Jerry.app")),
            ("dots inside", "Hello 2.0", Ok("Hello 2.0.app")),
            ("slash", "AC/DC", Err("BadBundleName")),
            ("parent path", "../../evil", Err("BadBundleName")),
            ("colon", "Hello: World", Err("BadBundleName")),
            ("hidden", ".Hello", Err("BadBundleName")),
            ("dot dot", "..", Err("BadBundleName")),
            ("empty", "", Err("BadBundleName")),
            ("newline", "Hello\nWorld", Err("BadBundleName")),
            ("nul", "Hello\0", Err("BadBundleName")),
        ];
        for (row, name, want) in cases {
            let got = bundle_name(name).map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{row}");
        }
    }

    #[test]
    fn info_plist_table() {
        // (row name, app.name, touch_native, has icon, strings the plist must hold)
        type Case<'a> = (&'a str, &'a str, bool, bool, &'a [&'a str]);
        let cases: [Case; 4] = [
            (
                "defaults: emulation, no icon",
                "Hello",
                false,
                false,
                &[
                    "<key>CFBundleExecutable</key>\n\t<string>hello</string>",
                    "<key>CFBundleIdentifier</key>\n\t<string>io.github.xuckless.parallax.hello</string>",
                    "<key>CFBundleName</key>\n\t<string>Hello</string>",
                    "<key>CFBundleIconFile</key>\n\t<string></string>",
                    "<key>CFBundleShortVersionString</key>\n\t<string>0.1.10</string>",
                    "<key>LSMinimumSystemVersion</key>\n\t<string>12.0</string>",
                    "<key>NSHighResolutionCapable</key>\n\t<true/>",
                    "<key>NSIsTouchNative</key>\n\t<false/>",
                ],
            ),
            (
                "touch_native = true",
                "Hello",
                true,
                false,
                &["<key>NSIsTouchNative</key>\n\t<true/>"],
            ),
            (
                "icon set",
                "Hello",
                false,
                true,
                &["<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>"],
            ),
            (
                "name escaped",
                "Tom & Jerry",
                false,
                false,
                &["<string>Tom &amp; Jerry</string>"],
            ),
        ];
        for (name, app_name, touch_native, has_icon, wants) in cases {
            let plist = info_plist(
                &config(app_name, touch_native),
                "hello",
                "0.1.10",
                has_icon,
                String::new(),
            );
            template::assert_filled(name, [("Info.plist", plist.clone())], "Tom & Jerry");
            for want in wants {
                assert!(plist.contains(want), "{name}: no {want:?} in\n{plist}");
            }
        }
    }
}
