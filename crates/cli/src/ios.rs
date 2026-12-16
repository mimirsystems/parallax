//! `cargo parallax run ios` and `build ios`: cargo builds the app's binary, a generated Xcode project (Flutter's
//! Runner template) bundles and signs it, then `simctl` or `devicectl` installs and launches it with its log on the
//! terminal. Step by step in docs/cli-ios.md. Decisions are pure functions over plain values; `command` and the
//! destinations' `list` and `launch` are the thin shell.
//!
//! `xcodebuild_args` and `signing` are ported from flutter/flutter packages/flutter_tools/lib/src/ios/mac.dart
//! (`buildXcodeProject`), `generated_xcconfig` follows ios/xcode_build_settings.dart's Generated.xcconfig, and
//! `CONNECTION_INTERFACES` is ios/core_devices.dart's `IOSCoreDevice.connectionInterface`, all @ 3.50.1. Copyright
//! 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::apple_library::{self, Library, Sdk};
use crate::cargo::{App, Profile, capture, step};
use crate::config::Config;
use crate::error::CliError;
use crate::splash::Splash;
use crate::template::{self, render, write, xml_escape};
use crate::{Verb, home_screen_widgets, icon, ios_extensions, plugin, version};

/// Where the app runs, and how each step treats it (Flutter's `XcodeSdk`). To add one: add a row and put it in
/// `DESTINATIONS`.
struct Destination {
    /// `xcodebuild -sdk`, and the suffix of Xcode's `<Configuration>-<sdk>` products directory.
    sdk: &'static str,
    /// The SDK in a bundle's `CFBundleSupportedPlatforms`.
    platform: &'static str,
    /// `xcodebuild -destination` when no device is picked (`build ios`).
    generic: &'static str,
    /// Host CPU (`std::env::consts::ARCH`) → (Rust target, its clang and swiftc arch for plugins' code). To add a
    /// host: add a row (and `rustup target add` it).
    rust_targets: &'static [(&'static str, &'static str, &'static str)],
    /// The clang and swiftc `-target` suffix after the iOS version (`arm64-apple-ios17.0-simulator`).
    clang_suffix: &'static str,
    /// Whether its builds are signed for `ios.team`; simulators run ad hoc.
    signs: bool,
    /// What errors call one.
    what: &'static str,
    /// What errors call one that `run` can use without being named.
    ready_what: &'static str,
    /// The flag that names one.
    flag: &'static str,
    /// How to get a usable one.
    none_fix: &'static str,
    /// Lists every one there is (the project directory takes devicectl's JSON).
    list: fn(&Path) -> Result<Vec<Candidate>, CliError>,
    /// Installs the built app on the picked one and runs it with its log on the terminal.
    launch: fn(&Candidate, &Path, &str, &[String]) -> Result<(), CliError>,
}

const SIMULATOR: Destination = Destination {
    sdk: "iphonesimulator",
    platform: "iPhoneSimulator",
    generic: "generic/platform=iOS Simulator",
    // An Intel Mac's simulator runs x86_64.
    rust_targets: &[
        ("aarch64", "aarch64-apple-ios-sim", "arm64"),
        ("x86_64", "x86_64-apple-ios", "x86_64"),
    ],
    clang_suffix: "-simulator",
    signs: false,
    what: "iOS simulator",
    ready_what: "booted iOS simulator",
    flag: "--simulator",
    none_fix: "Pick one with --simulator <name|udid> (cargo parallax boots it), or boot one: xcrun simctl boot <name|udid>",
    list: list_simulators,
    launch: launch_simulator,
};

const DEVICE: Destination = Destination {
    sdk: "iphoneos",
    platform: "iPhoneOS",
    generic: "generic/platform=iOS",
    // Devices are arm64 whatever the host.
    rust_targets: &[
        ("aarch64", "aarch64-apple-ios", "arm64"),
        ("x86_64", "aarch64-apple-ios", "arm64"),
    ],
    clang_suffix: "",
    signs: true,
    what: "iOS device",
    ready_what: "connected, paired iOS device",
    flag: "--device",
    none_fix: "Connect an iPhone or iPad by USB, unlock it and trust this Mac (Xcode → Window → Devices and Simulators pairs it, also over Wi-Fi)",
    list: list_devices,
    launch: launch_device,
};

/// Every destination: the Xcode project gets each one's binary.
const DESTINATIONS: [&Destination; 2] = [&SIMULATOR, &DEVICE];

/// Files of the generated Xcode project, written fresh every run. `{{key}}` is filled from `project_vars`. To add
/// a file: put it under `templates/ios/` and add a row.
const PROJECT_FILES: [(&str, &str); 8] = [
    (
        "Runner.xcodeproj/project.pbxproj",
        include_str!("../templates/ios/Runner.xcodeproj/project.pbxproj"),
    ),
    (
        "Runner.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
        include_str!(
            "../templates/ios/Runner.xcodeproj/project.xcworkspace/contents.xcworkspacedata"
        ),
    ),
    (
        "Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        include_str!("../templates/ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme"),
    ),
    ("Runner/Info.plist", INFO_PLIST),
    (
        "Runner/Base.lproj/LaunchScreen.storyboard",
        include_str!("../templates/ios/Runner/Base.lproj/LaunchScreen.storyboard"),
    ),
    (APP_ICON_CONTENTS, APP_ICON_JSON),
    (
        "Parallax/Debug.xcconfig",
        include_str!("../templates/ios/Parallax/Debug.xcconfig"),
    ),
    (
        "Parallax/Release.xcconfig",
        include_str!("../templates/ios/Parallax/Release.xcconfig"),
    ),
];

/// Flutter's Runner Info.plist; plugins add keys it does not set (plugin.rs).
const INFO_PLIST: &str = include_str!("../templates/ios/Runner/Info.plist");

const APP_ICON_CONTENTS: &str = "Runner/Assets.xcassets/AppIcon.appiconset/Contents.json";
/// Flutter's AppIcon set; its `images` are the table of icon files `app.icon` is rendered to.
const APP_ICON_JSON: &str =
    include_str!("../templates/ios/Runner/Assets.xcassets/AppIcon.appiconset/Contents.json");

/// Flutter's `Generated.xcconfig`: the values each run writes, included by `Debug.xcconfig` and `Release.xcconfig`.
const GENERATED_XCCONFIG: &str = "Parallax/Generated.xcconfig";

/// The app's entitlements, merged from plugins and the app (`plugin::entitlements_plist`), relative to the project:
/// `Runner/` is cleared every run, so a dropped entitlement goes.
const ENTITLEMENTS: &str = "Runner/Runner.entitlements";

const XCODE_FIX: &str = "Install Xcode from the App Store, open it once, then: sudo xcode-select -s /Applications/Xcode.app";

struct IosArgs {
    profile: Profile,
    destination: &'static Destination,
    /// `--simulator <name|udid>` / `--device <name|udid>`; `None` takes the only ready one.
    pick: Option<String>,
}

/// How xcodebuild signs.
#[derive(Debug, PartialEq)]
enum Signing {
    /// `CODE_SIGNING_ALLOWED=NO`: simulators, and `build ios` without `ios.team`.
    Off,
    /// Automatic signing for this team, with the account signed in to Xcode.
    Team(String),
}

/// One simulator or device: `udid` names it to xcodebuild and simctl, `id` to devicectl.
#[derive(Debug, PartialEq)]
struct Candidate {
    name: String,
    udid: String,
    id: String,
    /// A simulator's iOS runtime (`iOS 26.5`), which tells two simulators of one name apart; empty for a device.
    runtime: String,
    /// Booted (simulator) or connected and paired (device): what `run` picks from when none is named.
    ready: bool,
}

/// `run ios` flags: `[--release] [--simulator <name|udid> | --device [<name|udid>]]`.
fn parse_run(args: &[String]) -> Result<IosArgs, CliError> {
    let mut profile = Profile::Debug;
    // The destination a flag named, and the name or udid it gave.
    let mut chosen: Option<(&'static Destination, Option<String>)> = None;
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.next() {
        let named = match arg.as_str() {
            "--release" => {
                profile = Profile::Release;
                None
            }
            "--simulator" => {
                let name = rest
                    .next()
                    .ok_or_else(|| CliError::Usage("--simulator needs a name or udid".into()))?;
                Some((&SIMULATOR, Some(name.clone())))
            }
            "--device" => Some((&DEVICE, rest.next_if(|a| !a.starts_with("--")).cloned())),
            other => return Err(CliError::Usage(format!("unknown argument {other:?}"))),
        };
        if let Some(named) = named {
            if chosen.is_some() {
                return Err(CliError::Usage(
                    "pass one of --simulator and --device".into(),
                ));
            }
            chosen = Some(named);
        }
    }
    let (destination, pick) = chosen.unwrap_or((&SIMULATOR, None));
    Ok(IosArgs {
        profile,
        destination,
        pick,
    })
}

/// `run ios … [-- <app args>]` builds, installs and launches, the app's arguments going to its process (`simctl
/// launch` / `devicectl … launch` arguments after the bundle id); `build ios [--release]` builds for devices only.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app_args: &[String],
) -> Result<(), CliError> {
    if !is_bundle_id(&config.id) {
        return Err(CliError::BadBundleId(config.id.clone()));
    }
    let args = match verb {
        Verb::Run => parse_run(flags)?,
        Verb::Build => match Profile::and_native_islands(flags)? {
            (profile, true) => {
                return apple_library::command(app_dir, config, profile, &library(config)?);
            }
            (profile, false) => IosArgs {
                profile,
                destination: &DEVICE,
                pick: None,
            },
        },
    };
    let row = args.destination;
    let signing = signing(verb, row, config.ios.team.as_deref())?;
    // Rendered before the long build so a bad SVG fails fast; written with the other project files.
    let icon_files = match &config.icon {
        Some(icon) => {
            icon::AppIcon::read(app_dir, icon)?.app_icon_set(&icon_sizes(APP_ICON_JSON)?)?
        }
        None => Vec::new(),
    };
    // Likewise the splash; its storyboard is written over the template's plain LaunchScreen.storyboard.
    let splash_files = match &config.splash {
        Some(splash) => Splash::read(app_dir, splash)?.ios()?,
        None => Vec::new(),
    };

    let cargo_app = App::find(app_dir)?;
    let bin = cargo_app.package.bin()?;
    let project = cargo_app.generated("ios");

    // Fail on a missing simulator or device before the long build.
    let picked = match verb {
        Verb::Build => None,
        Verb::Run => Some(pick((row.list)(&project)?, row, args.pick.as_deref())?),
    };

    let arch = std::env::consts::ARCH;
    let (triple, clang_arch) = rust_target(row, arch).ok_or(CliError::UnsupportedIosHost(arch))?;
    // Plugins' Swift and Objective-C, compiled and linked into the app's binary, which is what Xcode bundles.
    let plugins = plugin::plugins(&cargo_app.metadata, &cargo_app.package)?;
    let mut native = plugin::apple(&plugins, &plugin::IOS, &plugin::plist_keys(INFO_PLIST))?;
    // The tracking prompt's text, which only plugins' and the app's Info.plist can hold.
    if config.privacy.tracking && !native.has_plist_key("NSUserTrackingUsageDescription") {
        return Err(CliError::BadPrivacy(
            "parallax.toml [privacy] tracking = true: a plugin or the app must set NSUserTrackingUsageDescription (the App Tracking Transparency prompt)".into(),
        ));
    }
    // The widget bundle and App Group: fails before the long build when [[widgets]] has nothing to draw it.
    let widget_files = home_screen_widgets::ios(
        &config.widgets,
        &config.controls,
        &mut native.extensions,
        &project,
    )?;
    for (key, value) in crate::file_types::plist(&config.file_types, &config.id) {
        native.set_info_plist(key, value);
    }
    let clang_target = format!(
        "{clang_arch}-apple-ios{}{}",
        config.ios.min_ios, row.clang_suffix
    );
    let plugins_out = cargo_app.artifact(triple, args.profile, "parallax-plugins");
    let link_args =
        plugin::link_apple(&native, &plugin::IOS, row.sdk, &clang_target, &plugins_out)?;
    cargo_app.build(
        &["--bin", &bin],
        args.profile,
        &[triple],
        &[(
            "IPHONEOS_DEPLOYMENT_TARGET",
            OsStr::new(&config.ios.min_ios),
        )],
        &link_args,
    )?;

    let runner = project.join("Runner");
    template::clear(&runner)?;
    write(
        &runner.join("PrivacyInfo.xcprivacy"),
        config.privacy.plist().as_bytes(),
    )?;
    let vars = project_vars(config, plugin::plist_entries(&native), &native.extensions);
    for (path, text) in &PROJECT_FILES {
        write(&project.join(path), render(text, &vars).as_bytes())?;
    }
    let icon_dir = Path::new(APP_ICON_CONTENTS)
        .parent()
        .unwrap_or(Path::new(""));
    for (name, bytes) in &icon_files {
        write(&project.join(icon_dir).join(name), bytes)?;
    }
    for (path, bytes) in &splash_files {
        write(&project.join(path), bytes)?;
    }
    template::copy_assets(app_dir, config, &project.join("assets"))?;
    let extensions = project.join("Extensions");
    template::clear(&extensions)?;
    for (path, text) in ios_extensions::files(&native.extensions, &config.name)
        .into_iter()
        .chain(widget_files)
    {
        write(&project.join(path), text.as_bytes())?;
    }
    // The plugins' App Intents, which the Xcode build phase copies into the app's bundle.
    plugin::app_intents_metadata(
        &native,
        row.sdk,
        &clang_target,
        &config.ios.min_ios,
        &config.id,
        &plugins_out,
        &project,
    )?;
    let entitlements = plugin::entitlements_plist(&native);
    if let Some(text) = &entitlements {
        write(&project.join(ENTITLEMENTS), text.as_bytes())?;
    }
    let binaries: Vec<(&str, PathBuf)> = DESTINATIONS
        .iter()
        .filter_map(|d| {
            let (target, _) = rust_target(d, arch)?;
            Some((d.sdk, cargo_app.artifact(target, args.profile, &bin)))
        })
        .collect();
    write(
        &project.join(GENERATED_XCCONFIG),
        generated_xcconfig(
            &config.id,
            &binaries,
            &version::apple(config.version(&cargo_app.package.version)),
            &signing,
            entitlements.is_some(),
        )
        .as_bytes(),
    )?;
    println!("cargo parallax: Xcode project in {}", project.display());

    let build_dir = project.join("build");
    let configuration = args.profile.row().title;
    step(
        Command::new("xcrun")
            .arg("xcodebuild")
            .args(xcodebuild_args(
                &build_dir,
                configuration,
                row,
                picked.as_ref().map(|c| c.udid.as_str()),
                &signing,
            ))
            .current_dir(&project),
        "xcodebuild",
        XCODE_FIX,
        format!(
            "See Xcode's output above; open {} in Xcode for details",
            project.join("Runner.xcodeproj").display()
        ),
    )?;
    let app = build_dir.join(format!("{configuration}-{}/Runner.app", row.sdk));
    // Simulators run what is signed ad hoc, and an App Group is read from the signature's entitlements: without it a
    // widget cannot read what the app wrote for it.
    if !row.signs {
        let mut parts = vec![(
            app.clone(),
            entitlements.is_some().then(|| project.join(ENTITLEMENTS)),
        )];
        for extension in &native.extensions {
            parts.insert(
                0,
                (
                    app.join(format!("PlugIns/{}.appex", extension.name)),
                    (!extension.entitlements.is_empty())
                        .then(|| project.join(ios_extensions::entitlements_path(extension))),
                ),
            );
        }
        adhoc_sign(&parts, &config.id, &build_dir)?;
    }
    let Some(target) = picked else {
        let signed = match &signing {
            Signing::Off => "unsigned (set ios.team in parallax.toml to sign)".to_string(),
            Signing::Team(team) => format!("signed for team {team}"),
        };
        println!("cargo parallax: built {}, {signed}", app.display());
        return Ok(());
    };
    (row.launch)(&target, &app, &config.id, app_args)
}

/// Signs each of `parts` ad hoc (`codesign -s -`), extensions first and the app last, with its entitlements when it has
/// them: the file, `$(PARALLAX_APP_ID)` expanded as Xcode would for a signed build. A bundle that is not there (an
/// extension the build left out) is skipped.
fn adhoc_sign(
    parts: &[(PathBuf, Option<PathBuf>)],
    app_id: &str,
    build_dir: &Path,
) -> Result<(), CliError> {
    for (bundle, entitlements) in parts.iter().filter(|(bundle, _)| bundle.exists()) {
        let mut cmd = Command::new("codesign");
        cmd.args(["--force", "--sign", "-"]);
        if let Some(source) = entitlements {
            let text = template::read(source)?;
            let expanded = build_dir.join("entitlements").join(
                bundle
                    .file_stem()
                    .map(|name| format!("{}.entitlements", name.to_string_lossy()))
                    .unwrap_or_default(),
            );
            write(
                &expanded,
                String::from_utf8_lossy(&text)
                    .replace("$(PARALLAX_APP_ID)", app_id)
                    .as_bytes(),
            )?;
            cmd.arg("--entitlements").arg(&expanded);
        }
        step(
            cmd.arg(bundle),
            "codesign (ad hoc)",
            XCODE_FIX,
            format!("The simulator needs {} signed", bundle.display()),
        )?;
    }
    Ok(())
}

/// `build ios --native-islands-package`: a framework for devices and one for this Mac's simulators.
fn library(config: &Config) -> Result<Library<'_>, CliError> {
    let arch = std::env::consts::ARCH;
    let min_ios = &config.ios.min_ios;
    let sdks = DESTINATIONS
        .iter()
        .map(|row| {
            let (triple, clang) =
                rust_target(row, arch).ok_or(CliError::UnsupportedIosHost(arch))?;
            let target = format!("{clang}-apple-ios{min_ios}{}", row.clang_suffix);
            Ok(Sdk {
                name: row.sdk,
                platform: row.platform,
                archs: vec![(triple, target)],
            })
        })
        .collect::<Result<_, CliError>>()?;
    Ok(Library {
        directory: "ios-native-islands",
        os: &plugin::IOS,
        platforms: format!(".iOS(\"{min_ios}\")"),
        minimum_key: "MinimumOSVersion",
        minimum: min_ios,
        deployment_env: "IPHONEOS_DEPLOYMENT_TARGET",
        sdks,
    })
}

/// Boots the simulator if needed (and waits for it), installs the app and runs it with its stdout and stderr on
/// the terminal until it exits (Ctrl-C stops it). The simulator's window is Xcode's app (Simulator, DeviceHub in
/// Xcode 27), which the user opens; the app runs without it.
fn launch_simulator(
    sim: &Candidate,
    app: &Path,
    bundle_id: &str,
    app_args: &[String],
) -> Result<(), CliError> {
    let simctl = |args: &[&str]| {
        let mut cmd = Command::new("xcrun");
        cmd.arg("simctl").args(args);
        cmd
    };
    step(
        &mut simctl(&["bootstatus", &sim.udid, "-b"]),
        "xcrun simctl bootstatus -b",
        XCODE_FIX,
        String::new(),
    )?;
    step(
        simctl(&["install", &sim.udid]).arg(app),
        "xcrun simctl install",
        XCODE_FIX,
        "This is sometimes caused by a malformed Info.plist".into(),
    )?;
    println!(
        "cargo parallax: launching {bundle_id} on {} ({}); its log follows, Ctrl-C stops it",
        sim.name, sim.udid
    );
    step(
        simctl(&[
            "launch",
            "--console-pty",
            "--terminate-running-process",
            &sim.udid,
            bundle_id,
        ])
        .args(app_args),
        "xcrun simctl launch",
        XCODE_FIX,
        String::new(),
    )
}

/// Installs the app on the device and runs it with its stdout and stderr on the terminal until it exits.
fn launch_device(
    device: &Candidate,
    app: &Path,
    bundle_id: &str,
    app_args: &[String],
) -> Result<(), CliError> {
    step(
        Command::new("xcrun")
            .args(["devicectl", "device", "install", "app", "--device", &device.id])
            .arg(app),
        "xcrun devicectl device install app",
        XCODE_FIX,
        "Unlock the device; the first time, trust the developer in Settings → General → VPN & Device Management"
            .into(),
    )?;
    println!(
        "cargo parallax: launching {bundle_id} on {}; its log follows, Ctrl-C stops it",
        device.name
    );
    step(
        Command::new("xcrun")
            .args([
                "devicectl",
                "device",
                "process",
                "launch",
                "--console",
                "--terminate-existing",
                "--device",
                &device.id,
                bundle_id,
            ])
            .args(app_args),
        "xcrun devicectl device process launch",
        XCODE_FIX,
        "Unlock the device and run again".into(),
    )
}

/// Every available simulator, from `simctl`.
fn list_simulators(_project: &Path) -> Result<Vec<Candidate>, CliError> {
    simulators(&capture(
        Command::new("xcrun").args(["simctl", "list", "devices", "available", "--json"]),
        "xcrun simctl list",
        XCODE_FIX,
    )?)
}

/// Every device devicectl knows, connected or not.
fn list_devices(project: &Path) -> Result<Vec<Candidate>, CliError> {
    // devicectl prints its table on stdout; the JSON goes to a file.
    let json = project.join("devicectl-devices.json");
    write(&json, b"")?;
    capture(
        Command::new("xcrun")
            .args(["devicectl", "list", "devices", "--quiet", "--json-output"])
            .arg(&json),
        "xcrun devicectl list devices",
        XCODE_FIX,
    )?;
    devices(&template::read(&json)?)
}

/// The Rust targets of every destination on host CPU `arch` (doctor.rs's `TRIPLES`): none on an unknown host, which
/// the build itself reports.
pub fn rust_targets(arch: &str) -> Vec<&'static str> {
    DESTINATIONS
        .iter()
        .filter_map(|destination| rust_target(destination, arch))
        .map(|(target, _)| target)
        .collect()
}

/// (Rust target, clang arch) of `destination` on host CPU `arch`.
fn rust_target(destination: &Destination, arch: &str) -> Option<(&'static str, &'static str)> {
    destination
        .rust_targets
        .iter()
        .find(|(a, _, _)| *a == arch)
        .map(|&(_, target, clang)| (target, clang))
}

/// Simulators sign ad hoc; a device needs the team, except for `build ios`, which then builds unsigned.
fn signing(verb: Verb, destination: &Destination, team: Option<&str>) -> Result<Signing, CliError> {
    match (destination.signs, team, verb) {
        (false, _, _) => Ok(Signing::Off),
        (true, Some(team), _) => Ok(Signing::Team(team.to_string())),
        (true, None, Verb::Build) => Ok(Signing::Off),
        (true, None, Verb::Run) => Err(CliError::TeamMissing),
    }
}

/// Flutter's `buildXcodeProject` arguments (mac.dart), less its plugins, result bundle and output pipe.
fn xcodebuild_args(
    build_dir: &Path,
    configuration: &str,
    row: &Destination,
    udid: Option<&str>,
    signing: &Signing,
) -> Vec<String> {
    let mut args: Vec<String> = ["-project", "Runner.xcodeproj", "-scheme", "Runner"]
        .map(String::from)
        .into();
    args.extend([
        "-configuration".into(),
        configuration.into(),
        "-quiet".into(),
    ]);
    if let Signing::Team(_) = signing {
        args.extend([
            "-allowProvisioningUpdates".into(),
            "-allowProvisioningDeviceRegistration".into(),
        ]);
    }
    args.push(format!("BUILD_DIR={}", build_dir.display()));
    args.extend(["-sdk".into(), row.sdk.into(), "-destination".into()]);
    args.push(match udid {
        Some(udid) => format!("id={udid}"),
        None => row.generic.into(),
    });
    if let Signing::Off = signing {
        args.extend([
            "CODE_SIGNING_ALLOWED=NO".into(),
            "CODE_SIGNING_REQUIRED=NO".into(),
            "CODE_SIGNING_IDENTITY=\"\"".into(),
        ]);
    }
    args.extend(["COMPILER_INDEX_STORE_ENABLE=NO".into(), "build".into()]);
    args
}

/// `Parallax/Generated.xcconfig`: the binary per SDK, the bundle version, the app's id (`$(PARALLAX_APP_ID)`, which an
/// extension's entitlements and Info.plist name an App Group by) and the team.
fn generated_xcconfig(
    app_id: &str,
    binaries: &[(&str, PathBuf)],
    (build_name, build_number): &(String, String),
    signing: &Signing,
    entitlements: bool,
) -> String {
    let mut text = String::from(
        "// Generated by cargo-parallax every run, as flutter_tools writes Flutter/Generated.xcconfig. Do not edit.\n",
    );
    for (sdk, path) in binaries {
        text += &format!("PARALLAX_BINARY[sdk={sdk}*] = {}\n", path.display());
    }
    text +=
        &format!("PARALLAX_BUILD_NAME = {build_name}\nPARALLAX_BUILD_NUMBER = {build_number}\n");
    // The app's id, for what the app and its extensions share (`group.$(PARALLAX_APP_ID)`, home_screen_widgets.rs).
    text += &format!("PARALLAX_APP_ID = {app_id}\n");
    if let Signing::Team(team) = signing {
        text += &format!("DEVELOPMENT_TEAM = {team}\n");
    }
    if entitlements {
        text += &format!("CODE_SIGN_ENTITLEMENTS = {ENTITLEMENTS}\n");
    }
    text
}

/// Apple's rule: dot-separated segments of letters, digits and `-` (no `_`, which Android allows).
fn is_bundle_id(id: &str) -> bool {
    id.split('.')
        .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// `{{key}}` values for the templates, escaped for the files they land in.
/// `plugin_plist`: the plugins' Info.plist entries, already escaped; `extensions`: the plugins' iPhone extensions.
fn project_vars(
    config: &Config,
    plugin_plist: String,
    extensions: &[plugin::Extension],
) -> Vec<(&'static str, String)> {
    let mut vars = vec![
        ("plugin_plist", plugin_plist),
        ("name", xml_escape(&config.name)),
        // A bundle id (checked by is_bundle_id) needs no quoting in project.pbxproj.
        ("id", config.id.clone()),
        ("min_ios", config.ios.min_ios.clone()),
    ];
    vars.extend(ios_extensions::project_vars(
        extensions,
        &config.id,
        &config.ios.min_ios,
    ));
    vars
}

#[derive(Deserialize)]
struct IconSet {
    images: Vec<IconImage>,
}

#[derive(Deserialize)]
struct IconImage {
    size: String,
    scale: String,
    filename: String,
}

/// (file name, pixel size) of every file in an AppIcon `Contents.json`: `size` points times `scale`, each file once.
fn icon_sizes(contents_json: &str) -> Result<Vec<(String, u32)>, CliError> {
    let bad = |reason: String| CliError::ToolOutput {
        tool: "AppIcon Contents.json",
        reason,
    };
    let set: IconSet = serde_json::from_str(contents_json).map_err(|e| bad(e.to_string()))?;
    let mut sizes: Vec<(String, u32)> = Vec::new();
    for image in set.images {
        let points = image
            .size
            .split('x')
            .next()
            .and_then(|w| w.parse::<f32>().ok());
        let scale = image
            .scale
            .strip_suffix('x')
            .and_then(|s| s.parse::<f32>().ok());
        let (Some(points), Some(scale)) = (points, scale) else {
            return Err(bad(format!(
                "{}: size {:?} scale {:?}",
                image.filename, image.size, image.scale
            )));
        };
        if !sizes.iter().any(|(name, _)| *name == image.filename) {
            sizes.push((image.filename, (points * scale).round() as u32));
        }
    }
    Ok(sizes)
}

#[derive(Deserialize)]
struct SimctlList {
    devices: std::collections::BTreeMap<String, Vec<SimctlDevice>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimctlDevice {
    udid: String,
    name: String,
    state: String,
    is_available: bool,
}

/// iOS simulators from `xcrun simctl list devices available --json` (watchOS, tvOS and visionOS ones skipped).
fn simulators(json: &[u8]) -> Result<Vec<Candidate>, CliError> {
    let list: SimctlList = serde_json::from_slice(json).map_err(|e| CliError::ToolOutput {
        tool: "xcrun simctl list",
        reason: e.to_string(),
    })?;
    Ok(list
        .devices
        .into_iter()
        .filter_map(|(runtime, sims)| Some((runtime_name(&runtime)?, sims)))
        .flat_map(|(runtime, sims)| sims.into_iter().map(move |sim| (runtime.clone(), sim)))
        .filter(|(_, sim)| sim.is_available)
        .map(|(runtime, sim)| Candidate {
            ready: sim.state == "Booted",
            id: sim.udid.clone(),
            udid: sim.udid,
            name: sim.name,
            runtime,
        })
        .collect())
}

/// `iOS 26.5` from simctl's runtime key `com.apple.CoreSimulator.SimRuntime.iOS-26-5`; `None` for another platform.
fn runtime_name(key: &str) -> Option<String> {
    let (_, version) = key.split_once(".SimRuntime.iOS-")?;
    Some(format!("iOS {}", version.replace('-', ".")))
}

#[derive(Deserialize)]
struct DevicectlList {
    result: DevicectlResult,
}

#[derive(Deserialize)]
struct DevicectlResult {
    devices: Vec<DevicectlDevice>,
}

#[derive(Deserialize)]
struct DevicectlDevice {
    identifier: String,
    properties: DevicectlProperties,
}

#[derive(Deserialize)]
struct DevicectlProperties {
    hardware: DevicectlHardware,
    state: DevicectlState,
    /// Missing for a device devicectl only remembers.
    #[serde(default)]
    connection: DevicectlConnection,
}

/// `properties.connection` (jsonVersion 5; Flutter reads the same keys from the older `connectionProperties`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DevicectlConnection {
    pairing_state: Option<String>,
    transport_type: Option<String>,
}

/// Flutter's `IOSCoreDevice.connectionInterface` (flutter_tools lib/src/ios/core_devices.dart @ 3.50.1):
/// `transportType`, lower-cased → how the Mac reaches the device. Any other value, or none, is a device that is not
/// connected. To follow a new transport: add a row.
const CONNECTION_INTERFACES: [(&str, &str); 2] =
    [("localnetwork", "wireless"), ("wired", "attached")];

impl DevicectlConnection {
    /// Paired with this Mac and reached over a known interface: `run ios --device` can use it unnamed.
    fn ready(&self) -> bool {
        let interface = self.transport_type.as_deref().and_then(|transport| {
            CONNECTION_INTERFACES
                .iter()
                .find(|(t, _)| t.eq_ignore_ascii_case(transport))
        });
        self.pairing_state.as_deref() == Some("paired") && interface.is_some()
    }
}

#[derive(Deserialize)]
struct DevicectlHardware {
    platform: String,
    reality: String,
    udid: String,
}

#[derive(Deserialize)]
struct DevicectlState {
    name: String,
}

/// Physical iOS devices (iPhone, iPad) from `xcrun devicectl list devices --json-output` (jsonVersion 5), ready when
/// connected and paired. devicectl also lists simulators (`reality` "simulated") and other platforms; both are
/// skipped.
fn devices(json: &[u8]) -> Result<Vec<Candidate>, CliError> {
    let list: DevicectlList = serde_json::from_slice(json).map_err(|e| CliError::ToolOutput {
        tool: "xcrun devicectl list devices",
        reason: e.to_string(),
    })?;
    Ok(list
        .result
        .devices
        .into_iter()
        .filter(|d| {
            d.properties.hardware.platform == "iOS" && d.properties.hardware.reality == "physical"
        })
        .map(|d| Candidate {
            ready: d.properties.connection.ready(),
            name: d.properties.state.name,
            udid: d.properties.hardware.udid,
            id: d.identifier,
            runtime: String::new(),
        })
        .collect())
}

/// A named candidate (by name, udid or devicectl id) must exist once (a simulator name can be in two iOS runtimes:
/// then its udid picks one); without a name exactly one must be ready.
fn pick(
    candidates: Vec<Candidate>,
    row: &Destination,
    requested: Option<&str>,
) -> Result<Candidate, CliError> {
    let names = |c: &[Candidate]| c.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    if let Some(requested) = requested {
        let available = names(&candidates);
        let mut matches: Vec<Candidate> = candidates
            .into_iter()
            .filter(|c| c.name == requested || c.udid == requested || c.id == requested)
            .collect();
        return match matches.len() {
            0 => Err(CliError::IosTargetNotFound {
                what: row.what,
                requested: requested.to_string(),
                available,
            }),
            1 => Ok(matches.remove(0)),
            _ => Err(CliError::IosTargetAmbiguous {
                what: row.what,
                requested: requested.to_string(),
                matches: matches
                    .iter()
                    .map(|c| match c.runtime.as_str() {
                        "" => c.udid.clone(),
                        runtime => format!("{} ({runtime})", c.udid),
                    })
                    .collect(),
            }),
        };
    }
    let available = names(&candidates);
    let mut ready: Vec<Candidate> = candidates.into_iter().filter(|c| c.ready).collect();
    match ready.len() {
        0 => Err(CliError::NoIosTarget {
            what: row.ready_what,
            fix: row.none_fix,
            available,
        }),
        1 => Ok(ready.remove(0)),
        _ => Err(CliError::SeveralIosTargets {
            what: row.ready_what,
            flag: row.flag,
            names: names(&ready),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_run_table() {
        // (row name, flags after `run ios`, expected (profile dir, destination's flag, pick) or a usage error)
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            Result<(&'a str, &'a str, Option<&'a str>), ()>,
        );
        let cases: [Case; 11] = [
            (
                "no flags: a booted simulator",
                &[],
                Ok(("debug", "--simulator", None)),
            ),
            (
                "release",
                &["--release"],
                Ok(("release", "--simulator", None)),
            ),
            (
                "simulator by name",
                &["--simulator", "iPad Pro 11-inch (M5)"],
                Ok(("debug", "--simulator", Some("iPad Pro 11-inch (M5)"))),
            ),
            (
                "simulator then release",
                &["--simulator", "B03F", "--release"],
                Ok(("release", "--simulator", Some("B03F"))),
            ),
            ("simulator without name", &["--simulator"], Err(())),
            (
                "device alone",
                &["--device"],
                Ok(("debug", "--device", None)),
            ),
            (
                "device then flag",
                &["--device", "--release"],
                Ok(("release", "--device", None)),
            ),
            (
                "device by name",
                &["--device", "Ali's iPad"],
                Ok(("debug", "--device", Some("Ali's iPad"))),
            ),
            (
                "simulator and device",
                &["--simulator", "x", "--device"],
                Err(()),
            ),
            ("device twice", &["--device", "--device"], Err(())),
            ("unknown flag", &["--fast"], Err(())),
        ];
        for (name, flags, want) in cases {
            let got = parse_run(&args(flags))
                .map(|a| (a.profile.row().dir, a.destination.flag, a.pick))
                .map_err(|e| e.variant());
            let want = want
                .map(|(p, d, pick)| (p, d, pick.map(String::from)))
                .map_err(|()| "Usage".to_string());
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn destination_table() {
        // (destination, sdk, generic destination, signs, clang suffix, (rust target, clang arch) on arm64, on x86_64)
        let cases = [
            (
                &SIMULATOR,
                "iphonesimulator",
                "generic/platform=iOS Simulator",
                false,
                "-simulator",
                ("aarch64-apple-ios-sim", "arm64"),
                ("x86_64-apple-ios", "x86_64"),
            ),
            (
                &DEVICE,
                "iphoneos",
                "generic/platform=iOS",
                true,
                "",
                ("aarch64-apple-ios", "arm64"),
                ("aarch64-apple-ios", "arm64"),
            ),
        ];
        assert_eq!(
            DESTINATIONS.len(),
            cases.len(),
            "every destination has a case"
        );
        for (row, sdk, generic, signs, suffix, arm, intel) in cases {
            assert_eq!(
                (
                    row.sdk,
                    row.generic,
                    row.signs,
                    row.clang_suffix,
                    rust_target(row, "aarch64"),
                    rust_target(row, "x86_64")
                ),
                (sdk, generic, signs, suffix, Some(arm), Some(intel)),
                "{}",
                row.flag
            );
        }
        assert_eq!(rust_target(&DEVICE, "riscv64"), None, "unknown host");
    }

    #[test]
    fn signing_table() {
        // (row name, verb, destination, team, expected)
        type Case<'a> = (
            &'a str,
            Verb,
            &'a Destination,
            Option<&'a str>,
            Result<Signing, &'a str>,
        );
        let team = || Signing::Team("ABCDE12345".into());
        let cases: [Case; 6] = [
            (
                "simulator run ignores the team",
                Verb::Run,
                &SIMULATOR,
                Some("ABCDE12345"),
                Ok(Signing::Off),
            ),
            (
                "simulator run without team",
                Verb::Run,
                &SIMULATOR,
                None,
                Ok(Signing::Off),
            ),
            (
                "device run signs",
                Verb::Run,
                &DEVICE,
                Some("ABCDE12345"),
                Ok(team()),
            ),
            (
                "device run needs a team",
                Verb::Run,
                &DEVICE,
                None,
                Err("TeamMissing"),
            ),
            (
                "device build signs with a team",
                Verb::Build,
                &DEVICE,
                Some("ABCDE12345"),
                Ok(team()),
            ),
            (
                "device build without team is unsigned",
                Verb::Build,
                &DEVICE,
                None,
                Ok(Signing::Off),
            ),
        ];
        for (name, verb, destination, team, want) in cases {
            let got = signing(verb, destination, team).map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    #[test]
    fn xcodebuild_args_table() {
        let build = Path::new("/t/parallax/ios/hello/build");
        let common = |tail: &[&str]| -> Vec<String> {
            let mut v = args(&["-project", "Runner.xcodeproj", "-scheme", "Runner"]);
            v.extend(args(tail));
            v
        };
        let off = [
            "CODE_SIGNING_ALLOWED=NO",
            "CODE_SIGNING_REQUIRED=NO",
            "CODE_SIGNING_IDENTITY=\"\"",
        ];
        let tail = ["COMPILER_INDEX_STORE_ENABLE=NO", "build"];
        // (row name, configuration, destination, picked udid, signing, expected arguments)
        type Case<'a> = (
            &'a str,
            &'a str,
            &'a Destination,
            Option<&'a str>,
            Signing,
            Vec<String>,
        );
        let cases: [Case; 3] = [
            (
                "simulator run",
                "Debug",
                &SIMULATOR,
                Some("B03F"),
                Signing::Off,
                common(
                    &[
                        &[
                            "-configuration",
                            "Debug",
                            "-quiet",
                            "BUILD_DIR=/t/parallax/ios/hello/build",
                        ][..],
                        &["-sdk", "iphonesimulator", "-destination", "id=B03F"],
                        &off,
                        &tail,
                    ]
                    .concat(),
                ),
            ),
            (
                "signed device run",
                "Release",
                &DEVICE,
                Some("00008112-AB"),
                Signing::Team("ABCDE12345".into()),
                common(
                    &[
                        &["-configuration", "Release", "-quiet"][..],
                        &[
                            "-allowProvisioningUpdates",
                            "-allowProvisioningDeviceRegistration",
                        ],
                        &["BUILD_DIR=/t/parallax/ios/hello/build", "-sdk", "iphoneos"],
                        &["-destination", "id=00008112-AB"],
                        &tail,
                    ]
                    .concat(),
                ),
            ),
            (
                "unsigned device build",
                "Release",
                &DEVICE,
                None,
                Signing::Off,
                common(
                    &[
                        &[
                            "-configuration",
                            "Release",
                            "-quiet",
                            "BUILD_DIR=/t/parallax/ios/hello/build",
                        ][..],
                        &["-sdk", "iphoneos", "-destination", "generic/platform=iOS"],
                        &off,
                        &tail,
                    ]
                    .concat(),
                ),
            ),
        ];
        for (name, configuration, destination, udid, signing, want) in cases {
            let got = xcodebuild_args(build, configuration, destination, udid, &signing);
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn generated_xcconfig_table() {
        let binaries = [
            (
                "iphonesimulator",
                PathBuf::from("/t/aarch64-apple-ios-sim/debug/hello"),
            ),
            (
                "iphoneos",
                PathBuf::from("/t/aarch64-apple-ios/debug/hello"),
            ),
        ];
        let head = "// Generated by cargo-parallax every run, as flutter_tools writes Flutter/Generated.xcconfig. Do not edit.\n\
            PARALLAX_BINARY[sdk=iphonesimulator*] = /t/aarch64-apple-ios-sim/debug/hello\n\
            PARALLAX_BINARY[sdk=iphoneos*] = /t/aarch64-apple-ios/debug/hello\n\
            PARALLAX_BUILD_NAME = 1.2.3\nPARALLAX_BUILD_NUMBER = 4\nPARALLAX_APP_ID = a.b\n";
        let cases = [
            ("unsigned", Signing::Off, head.to_string()),
            (
                "team",
                Signing::Team("ABCDE12345".into()),
                format!("{head}DEVELOPMENT_TEAM = ABCDE12345\n"),
            ),
        ];
        for (name, signing, want) in cases {
            assert_eq!(
                generated_xcconfig(
                    "a.b",
                    &binaries,
                    &version::apple("1.2.3+4"),
                    &signing,
                    false
                ),
                want,
                "{name}"
            );
        }
    }

    #[test]
    fn bundle_id_table() {
        let cases = [
            (
                "Parallax example",
                "io.github.xuckless.parallax.hello",
                true,
            ),
            ("dash", "com.example.my-app", true),
            ("underscore is Android only", "com.example.my_app", false),
            ("empty segment", "com..app", false),
            ("space", "com.my app", false),
        ];
        for (name, id, want) in cases {
            assert_eq!(is_bundle_id(id), want, "{name}");
        }
    }

    #[test]
    fn icon_sizes_from_flutter_contents_json() -> Result<(), CliError> {
        // Flutter's AppIcon set: 19 slots, 15 files (the 20pt@2x, 29pt@1x/@2x and 40pt@2x files serve iPhone and iPad).
        let want = [
            ("Icon-App-20x20@2x.png", 40),
            ("Icon-App-20x20@3x.png", 60),
            ("Icon-App-29x29@1x.png", 29),
            ("Icon-App-29x29@2x.png", 58),
            ("Icon-App-29x29@3x.png", 87),
            ("Icon-App-40x40@2x.png", 80),
            ("Icon-App-40x40@3x.png", 120),
            ("Icon-App-60x60@2x.png", 120),
            ("Icon-App-60x60@3x.png", 180),
            ("Icon-App-20x20@1x.png", 20),
            ("Icon-App-40x40@1x.png", 40),
            ("Icon-App-76x76@1x.png", 76),
            ("Icon-App-76x76@2x.png", 152),
            ("Icon-App-83.5x83.5@2x.png", 167),
            ("Icon-App-1024x1024@1x.png", 1024),
        ]
        .map(|(f, px)| (f.to_string(), px));
        assert_eq!(icon_sizes(APP_ICON_JSON)?, want);
        assert_eq!(
            icon_sizes(r#"{"images":[{"size":"20","scale":"2x","filename":"a.png"}]}"#)?,
            [("a.png".to_string(), 40)],
            "size without height"
        );
        let bad = icon_sizes(r#"{"images":[{"size":"20x20","scale":"two","filename":"a.png"}]}"#)
            .map_err(|e| e.variant());
        assert_eq!(bad, Err("ToolOutput".to_string()), "bad scale");
        Ok(())
    }

    const SIMCTL: &str = r#"{"devices":{
        "com.apple.CoreSimulator.SimRuntime.iOS-26-5":[
            {"udid":"B03F","isAvailable":true,"state":"Shutdown","name":"iPhone 17 Pro","dataPath":"/x"},
            {"udid":"9267","isAvailable":true,"state":"Booted","name":"iPad Pro 13-inch (M5)"},
            {"udid":"DEAD","isAvailable":false,"state":"Shutdown","name":"iPhone 15"}],
        "com.apple.CoreSimulator.SimRuntime.iOS-18-6":[
            {"udid":"OLD1","isAvailable":true,"state":"Shutdown","name":"iPhone 17 Pro"}],
        "com.apple.CoreSimulator.SimRuntime.watchOS-26-0":[
            {"udid":"WATCH","isAvailable":true,"state":"Booted","name":"Apple Watch Ultra 3"}]}}"#;

    /// Trimmed from Xcode 27.2's `devicectl list devices --json-output` (jsonVersion 5): a simulator, a phone on USB,
    /// one over Wi-Fi, one devicectl only remembers (no transport), one not paired, and a TV.
    const DEVICECTL: &str = r#"{"info":{"jsonVersion":5,"outcome":"success"},"result":{"devices":[
        {"identifier":"CB81","properties":{"hardware":{"platform":"iOS","reality":"simulated","udid":"CB81"},
            "connection":{"pairingState":"paired","state":"disconnected","transportType":"sameMachine"},
            "state":{"bootState":"shutdown","name":"iPad Air 11-inch (M4)"}}},
        {"identifier":"4F2A-UUID","properties":{"hardware":{"platform":"iOS","reality":"physical","udid":"00008112-AB"},
            "connection":{"pairingState":"paired","state":"connected","transportType":"wired"},
            "state":{"name":"Ali's iPad"}}},
        {"identifier":"77C1-UUID","properties":{"hardware":{"platform":"iOS","reality":"physical","udid":"00008120-CD"},
            "connection":{"pairingState":"paired","state":"disconnected","transportType":"localNetwork"},
            "state":{"name":"Ali's iPhone"}}},
        {"identifier":"0D0E-UUID","properties":{"hardware":{"platform":"iOS","reality":"physical","udid":"00008030-EF"},
            "connection":{"pairingState":"paired","state":"disconnected"},
            "state":{"name":"Old iPhone"}}},
        {"identifier":"5A5A-UUID","properties":{"hardware":{"platform":"iOS","reality":"physical","udid":"00008101-GH"},
            "connection":{"pairingState":"unpaired","transportType":"wired"},
            "state":{"name":"Shop iPad"}}},
        {"identifier":"9B9B-UUID","properties":{"hardware":{"platform":"iOS","reality":"physical","udid":"00008027-IJ"},
            "state":{"name":"No connection key"}}},
        {"identifier":"TV","properties":{"hardware":{"platform":"tvOS","reality":"physical","udid":"TVUDID"},
            "state":{"name":"Living Room"}}}]}}"#;

    #[test]
    fn listing_table() -> Result<(), CliError> {
        let sims: Vec<(String, String, String, bool)> = simulators(SIMCTL.as_bytes())?
            .into_iter()
            .map(|c| (c.name, c.udid, c.runtime, c.ready))
            .collect();
        let sim = |name: &str, udid: &str, runtime: &str, ready| {
            (
                name.to_string(),
                udid.to_string(),
                runtime.to_string(),
                ready,
            )
        };
        assert_eq!(
            sims,
            [
                sim("iPhone 17 Pro", "OLD1", "iOS 18.6", false),
                sim("iPhone 17 Pro", "B03F", "iOS 26.5", false),
                sim("iPad Pro 13-inch (M5)", "9267", "iOS 26.5", true),
            ],
            "iOS runtimes only, available only, Booted is ready, each with its runtime"
        );
        // (name, udid, devicectl id, ready): physical iOS devices only, ready when paired and on a known transport.
        let devices: Vec<(String, String, String, bool)> = devices(DEVICECTL.as_bytes())?
            .into_iter()
            .map(|c| (c.name, c.udid, c.id, c.ready))
            .collect();
        let device = |name: &str, udid: &str, id: &str, ready| {
            (name.to_string(), udid.to_string(), id.to_string(), ready)
        };
        assert_eq!(
            devices,
            [
                device("Ali's iPad", "00008112-AB", "4F2A-UUID", true),
                device("Ali's iPhone", "00008120-CD", "77C1-UUID", true),
                device("Old iPhone", "00008030-EF", "0D0E-UUID", false),
                device("Shop iPad", "00008101-GH", "5A5A-UUID", false),
                device("No connection key", "00008027-IJ", "9B9B-UUID", false),
            ],
            "devicectl state filter"
        );
        assert_eq!(
            simulators(b"not json").map_err(|e| e.variant()),
            Err("ToolOutput".to_string())
        );
        Ok(())
    }

    #[test]
    fn connection_ready_table() {
        // (row name, pairingState, transportType, ready): Flutter's connectionInterface, plus pairing.
        let cases = [
            ("USB", Some("paired"), Some("wired"), true),
            ("Wi-Fi", Some("paired"), Some("localNetwork"), true),
            (
                "transport any case",
                Some("paired"),
                Some("LOCALNETWORK"),
                true,
            ),
            ("remembered, not connected", Some("paired"), None, false),
            (
                "simulator transport",
                Some("paired"),
                Some("sameMachine"),
                false,
            ),
            ("not paired", Some("unpaired"), Some("wired"), false),
            ("no state at all", None, None, false),
        ];
        for (name, pairing, transport, want) in cases {
            let connection = DevicectlConnection {
                pairing_state: pairing.map(String::from),
                transport_type: transport.map(String::from),
            };
            assert_eq!(connection.ready(), want, "{name}");
        }
    }

    #[test]
    fn runtime_name_table() {
        let cases = [
            (
                "com.apple.CoreSimulator.SimRuntime.iOS-26-5",
                Some("iOS 26.5"),
            ),
            (
                "com.apple.CoreSimulator.SimRuntime.iOS-18-6",
                Some("iOS 18.6"),
            ),
            ("com.apple.CoreSimulator.SimRuntime.watchOS-26-0", None),
            ("com.apple.CoreSimulator.SimRuntime.xrOS-26-0", None),
        ];
        for (key, want) in cases {
            assert_eq!(runtime_name(key).as_deref(), want, "{key}");
        }
    }

    #[test]
    fn pick_table() {
        let candidate = |name: &str, udid: &str, ready: bool| Candidate {
            name: name.into(),
            udid: udid.into(),
            id: format!("id-{udid}"),
            runtime: format!("iOS {}", udid.len()),
            ready,
        };
        let none_booted = || {
            vec![
                candidate("iPhone 17", "A", false),
                candidate("iPad", "B", false),
            ]
        };
        let one_booted = || {
            vec![
                candidate("iPhone 17", "A", false),
                candidate("iPad", "B", true),
            ]
        };
        let two_booted = || {
            vec![
                candidate("iPhone 17", "A", true),
                candidate("iPad", "B", true),
            ]
        };
        // (row name, candidates, requested, expected udid or error variant)
        type Case = (
            &'static str,
            Vec<Candidate>,
            Option<&'static str>,
            Result<&'static str, &'static str>,
        );
        let two_runtimes = || {
            vec![
                candidate("iPhone 17", "A", false),
                candidate("iPhone 17", "AA", false),
            ]
        };
        let cases: [Case; 11] = [
            ("one booted", one_booted(), None, Ok("B")),
            ("none booted", none_booted(), None, Err("NoIosTarget")),
            ("nothing at all", vec![], None, Err("NoIosTarget")),
            ("two booted", two_booted(), None, Err("SeveralIosTargets")),
            (
                "by name, not booted",
                none_booted(),
                Some("iPhone 17"),
                Ok("A"),
            ),
            ("by udid", two_booted(), Some("B"), Ok("B")),
            ("by devicectl id", two_booted(), Some("id-A"), Ok("A")),
            (
                "unknown name",
                one_booted(),
                Some("iPhone 4"),
                Err("IosTargetNotFound"),
            ),
            (
                "name is exact",
                one_booted(),
                Some("iphone 17"),
                Err("IosTargetNotFound"),
            ),
            (
                "name in two runtimes",
                two_runtimes(),
                Some("iPhone 17"),
                Err("IosTargetAmbiguous"),
            ),
            (
                "udid picks one of two runtimes",
                two_runtimes(),
                Some("AA"),
                Ok("AA"),
            ),
        ];
        let row = &SIMULATOR;
        for (name, candidates, requested, want) in cases {
            let got = pick(candidates, row, requested)
                .map(|c| c.udid)
                .map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
    }

    #[test]
    fn templates_have_no_unfilled_placeholders() {
        let config = Config::parse("[app]\nname = \"Tom & Jerry\"\nid = \"a.b\"\n")
            .expect("test parallax.toml");
        let vars = project_vars(&config, String::new(), &[]);
        let texts = PROJECT_FILES
            .iter()
            .map(|(path, text)| (*path, render(text, &vars)));
        template::assert_filled("iOS project", texts, "Tom & Jerry");
        let pbxproj = render(PROJECT_FILES[0].1, &vars);
        assert!(
            pbxproj.matches("TARGETED_DEVICE_FAMILY = \"1,2\";").count() == 2,
            "iPhone and iPad in both configurations: an iPad runs the app natively, not scaled"
        );
        assert!(pbxproj.contains("IPHONEOS_DEPLOYMENT_TARGET = 17.0;"));
        assert!(pbxproj.contains("PRODUCT_BUNDLE_IDENTIFIER = a.b;"));
    }
}
