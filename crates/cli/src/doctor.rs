//! `cargo parallax doctor`, and the tool checks `run` and `build` make before their long builds: one table, [`ROWS`].
//! Each row is a tool, how it is found, the version wanted and the command that fixes it; `doctor` prints them all,
//! [`require`] fails on the rows its target needs. To check another tool: add a row. docs/cli-doctor.md.

use std::process::Command;

use crate::config::{ANDROID_DEFAULTS, Config, MACOS_DEFAULTS};
use crate::error::CliError;
use crate::template::render;

/// What a row's probe checks against: the Rust targets to have, and the wasm-bindgen version the app's lock file asks
/// for (`None` outside an app: any version).
pub struct Needs {
    pub triples: Vec<String>,
    pub bindgen: Option<String>,
}

/// A probe's answer: what it found, or what is wrong (the text fills `{{have}}` in the row's `fix`).
type Probe = Result<String, String>;

/// One target's Rust targets.
struct TripleRow {
    /// `COMMANDS`' name.
    target: &'static str,
    /// The host OS that builds it; empty: any.
    hosts: &'static [&'static str],
    /// What its build hands cargo's `--target`, for the app's parallax.toml (`None` outside an app: its defaults) on
    /// host CPU `std::env::consts::ARCH`.
    triples: fn(Option<&Config>, &str) -> Vec<&'static str>,
}

/// Target → host → the Rust targets its build passes to cargo, each read from the target's own table
/// (`android::ABIS`, ios.rs' destinations, `macos::ARCHS`). linux and windows build for the host itself, with no
/// `--target`: no row. To add a target: add a row.
const TRIPLES: [TripleRow; 4] = [
    TripleRow {
        target: "android",
        hosts: &[],
        triples: |config, _| match config {
            Some(config) => config
                .android
                .abis
                .iter()
                .map(|abi| abi.rust_target)
                .collect(),
            None => crate::android::ABIS
                .iter()
                .filter(|abi| ANDROID_DEFAULTS.abis.contains(&abi.name))
                .map(|abi| abi.rust_target)
                .collect(),
        },
    },
    TripleRow {
        target: "ios",
        hosts: &["macos"],
        // Simulator and device: `run` builds one, `build ios --native-islands-package` both.
        triples: |_, arch| crate::ios::rust_targets(arch),
    },
    TripleRow {
        target: "macos",
        hosts: &["macos"],
        triples: |config, _| match config {
            Some(config) => config
                .macos
                .archs
                .iter()
                .map(|arch| arch.rust_target)
                .collect(),
            None => crate::macos::ARCHS
                .iter()
                .filter(|arch| MACOS_DEFAULTS.archs.contains(&arch.name))
                .map(|arch| arch.rust_target)
                .collect(),
        },
    },
    TripleRow {
        target: "web",
        hosts: &[],
        triples: |_, _| vec!["wasm32-unknown-unknown"],
    },
];

/// One tool.
pub struct Row {
    pub tool: &'static str,
    /// How it is found.
    pub find: &'static str,
    /// The version wanted.
    pub want: &'static str,
    /// The command that fixes it; `{{have}}` is what the probe reported, `{{bindgen}}` the version wanted.
    pub fix: &'static str,
    /// The host OS it applies to; empty: any.
    pub hosts: &'static [&'static str],
    /// The targets (`COMMANDS`' names) that fail without it; empty: `doctor` only reports it.
    pub needed_by: &'static [&'static str],
    pub probe: fn(&Needs) -> Probe,
}

/// Tool → how it is found → version wanted → fix. The order is `doctor`'s.
pub const ROWS: [Row; 11] = [
    Row {
        tool: "Rust targets",
        find: "rustc --print sysroot, lib/rustlib/<triple>",
        want: "each target the build uses",
        fix: "rustup target add {{have}}",
        hosts: &[],
        needed_by: &["android", "ios", "macos", "web"],
        probe: rust_targets,
    },
    Row {
        tool: "Android SDK",
        find: "$ANDROID_HOME",
        want: "a directory",
        fix: "Install Android Studio or the command-line tools, and set ANDROID_HOME to the SDK ({{have}})",
        hosts: &[],
        needed_by: &["android"],
        probe: |_| crate::android::probe(crate::android::Tool::Sdk),
    },
    Row {
        tool: "Android NDK",
        find: "$ANDROID_NDK_HOME, else the only one in $ANDROID_HOME/ndk",
        want: "any one, complete",
        fix: "sdkmanager \"ndk;27.1.12297006\", or set ANDROID_NDK_HOME ({{have}})",
        hosts: &[],
        needed_by: &["android"],
        probe: |_| crate::android::probe(crate::android::Tool::Ndk),
    },
    Row {
        tool: "adb",
        find: "$ANDROID_HOME/platform-tools",
        want: "any",
        fix: "sdkmanager \"platform-tools\"",
        hosts: &[],
        needed_by: &[],
        probe: |_| crate::android::probe(crate::android::Tool::Adb),
    },
    Row {
        tool: "JDK",
        find: "$JAVA_HOME/bin/java, else java on PATH",
        want: "17 or newer",
        fix: "Install a JDK 17 or newer and put java on PATH, or set JAVA_HOME ({{have}})",
        hosts: &[],
        needed_by: &["android"],
        probe: |_| crate::android::probe(crate::android::Tool::Jdk),
    },
    Row {
        tool: "Xcode",
        find: "xcodebuild -version",
        want: "any",
        fix: "Install Xcode from the App Store, then sudo xcode-select -s /Applications/Xcode.app",
        hosts: &["macos"],
        needed_by: &["ios", "macos"],
        probe: |_| first_line(Command::new("xcodebuild").arg("-version")),
    },
    Row {
        tool: "iOS simulators",
        find: "xcrun simctl list devices available",
        want: "an iOS runtime",
        fix: "xcodebuild -downloadPlatform iOS",
        hosts: &["macos"],
        needed_by: &[],
        probe: ios_runtime,
    },
    Row {
        tool: "Metal Toolchain",
        find: "xcrun metal --version",
        want: "any",
        fix: "xcodebuild -downloadComponent MetalToolchain",
        hosts: &["macos"],
        needed_by: &["ios", "macos"],
        probe: |_| first_line(Command::new("xcrun").args(["metal", "--version"])),
    },
    Row {
        tool: "wasm-bindgen",
        find: "wasm-bindgen --version on PATH",
        want: "the wasm-bindgen crate's version in Cargo.lock",
        fix: "cargo install wasm-bindgen-cli --version {{bindgen}} (on PATH: {{have}})",
        hosts: &[],
        needed_by: &["web"],
        probe: wasm_bindgen,
    },
    Row {
        tool: "wasm-opt",
        find: "wasm-opt --version on PATH",
        want: "any (optional: release web builds skip it)",
        fix: "cargo install wasm-opt, or install binaryen",
        hosts: &[],
        needed_by: &[],
        probe: |_| first_line(Command::new("wasm-opt").arg("--version")),
    },
    Row {
        tool: "Linux packages",
        find: "pkg-config --exists <each library>",
        want: "fontconfig, freetype2, wayland-client, x11-xcb, xkbcommon-x11",
        fix: "Install the -dev packages of {{have}}: docs/getting-started-linux.md",
        hosts: &["linux"],
        needed_by: &["linux"],
        probe: linux_packages,
    },
];

/// The pkg-config names GPUI's Linux build links.
const LINUX_LIBRARIES: [&str; 5] = [
    "fontconfig",
    "freetype2",
    "wayland-client",
    "x11-xcb",
    "xkbcommon-x11",
];

/// The first line of `cmd`'s output (stderr when stdout is empty: `java -version`); an error when it cannot run or
/// fails.
fn first_line(cmd: &mut Command) -> Probe {
    let out = cmd.output().map_err(|e| format!("not found ({e})"))?;
    match out.status.success() {
        true => {
            let text = [out.stdout, out.stderr]
                .iter()
                .map(|bytes| String::from_utf8_lossy(bytes).trim().to_string())
                .find(|text| !text.is_empty())
                .unwrap_or_default();
            Ok(text.lines().next().unwrap_or_default().to_string())
        }
        false => Err(format!(
            "{} failed ({})",
            cmd.get_program().to_string_lossy(),
            out.status
        )),
    }
}

fn rust_targets(needs: &Needs) -> Probe {
    let sysroot = first_line(Command::new("rustc").args(["--print", "sysroot"]))?;
    let missing: Vec<&str> = needs
        .triples
        .iter()
        .map(String::as_str)
        .filter(|triple| {
            !std::path::Path::new(&sysroot)
                .join("lib/rustlib")
                .join(triple)
                .exists()
        })
        .collect();
    match missing.is_empty() {
        true => Ok(format!("{} installed", needs.triples.len())),
        false => Err(missing.join(" ")),
    }
}

fn ios_runtime(_: &Needs) -> Probe {
    let list = stdout_of(Command::new("xcrun").args(["simctl", "list", "devices", "available"]))?;
    match list.contains("-- iOS ") {
        true => Ok("an iOS runtime".into()),
        false => Err("none".into()),
    }
}

/// All of `cmd`'s stdout.
fn stdout_of(cmd: &mut Command) -> Probe {
    let out = cmd.output().map_err(|e| format!("not found ({e})"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn wasm_bindgen(needs: &Needs) -> Probe {
    let output = first_line(Command::new("wasm-bindgen").arg("--version"))?;
    let have = crate::web::cli_version(&output).ok_or(output)?;
    match needs.bindgen.as_deref() {
        Some(want) if want != have => Err(have),
        _ => Ok(have),
    }
}

fn linux_packages(_: &Needs) -> Probe {
    // Without pkg-config there is nothing to ask: not a failure.
    if Command::new("pkg-config")
        .arg("--version")
        .output()
        .is_err()
    {
        return Ok("pkg-config not installed: not checked".into());
    }
    let missing: Vec<&str> = LINUX_LIBRARIES
        .into_iter()
        .filter(|lib| {
            !Command::new("pkg-config")
                .args(["--exists", lib])
                .status()
                .is_ok_and(|status| status.success())
        })
        .collect();
    match missing.is_empty() {
        true => Ok("all found".into()),
        false => Err(missing.join(" ")),
    }
}

/// How a row's fix reads for what its probe said.
fn fix(row: &Row, have: &str, needs: &Needs) -> String {
    render(
        row.fix,
        &[
            ("have", have.to_string()),
            (
                "bindgen",
                needs
                    .bindgen
                    .clone()
                    .unwrap_or_else(|| "<the lock file's version>".into()),
            ),
        ],
    )
}

/// `doctor`: every row for this host, as a table; fails when a row needed by some target is not met.
pub fn doctor(host: &str, needs: &Needs) -> Result<(), CliError> {
    let mut failing = 0;
    println!(
        "{:<8} {:<16} {:<34} {:<40} found by",
        "status", "tool", "found", "want"
    );
    for row in ROWS
        .iter()
        .filter(|row| row.hosts.is_empty() || row.hosts.contains(&host))
    {
        let (status, found, how_to_fix) = match (row.probe)(needs) {
            Ok(found) => ("ok", found, None),
            Err(have) => {
                let level = if row.needed_by.is_empty() {
                    "optional"
                } else {
                    "FIX"
                };
                failing += usize::from(!row.needed_by.is_empty());
                (level, have.clone(), Some(fix(row, &have, needs)))
            }
        };
        println!(
            "{status:<8} {:<16} {found:<34.34} {:<40.40} {}",
            row.tool, row.want, row.find
        );
        if let Some(how_to_fix) = how_to_fix {
            println!("         fix: {how_to_fix}");
        }
    }
    match failing {
        0 => Ok(()),
        count => Err(CliError::DoctorFailed(count)),
    }
}

/// Before `target`'s build: its rows must be met. Every problem is listed with its fix, not the first only.
pub fn require(target: &str, host: &str, needs: &Needs) -> Result<(), CliError> {
    let problems: Vec<String> = ROWS
        .iter()
        .filter(|row| row.needed_by.contains(&target))
        .filter(|row| row.hosts.is_empty() || row.hosts.contains(&host))
        .filter_map(|row| {
            (row.probe)(needs)
                .err()
                .map(|have| format!("{}: {have}. Fix: {}", row.tool, fix(row, &have, needs)))
        })
        .collect();
    match problems.is_empty() {
        true => Ok(()),
        false => Err(CliError::ToolsMissing(problems)),
    }
}

/// The Rust targets `target`'s build passes to cargo (`TRIPLES`), for the app's parallax.toml on host CPU `arch`.
pub fn triples(target: &str, config: &Config, arch: &str) -> Vec<String> {
    TRIPLES
        .iter()
        .filter(|row| row.target == target)
        .flat_map(|row| (row.triples)(Some(config), arch))
        .map(String::from)
        .collect()
}

/// What `doctor` checks outside any build: the Rust targets of every target host OS `host` builds, for the app's
/// parallax.toml when there is one.
pub fn all_triples(host: &str, config: Option<&Config>, arch: &str) -> Vec<String> {
    let mut all: Vec<String> = TRIPLES
        .iter()
        .filter(|row| row.hosts.is_empty() || row.hosts.contains(&host))
        .flat_map(|row| (row.triples)(config, arch))
        .map(String::from)
        .collect();
    all.sort();
    all.dedup();
    all
}
