//! What every target shares: the cargo profile, the app crate as `cargo metadata` reports it, building it, and
//! running tools with their output on the terminal.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::error::CliError;

pub const CARGO_FIX: &str = "Install Rust from https://rustup.rs";

/// Cargo profile, picked by `--release`. What each target does with it is its `ProfileRow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Profile {
    Debug,
    Release,
}

/// One profile as every tool names and treats it.
pub struct ProfileRow {
    pub cargo_args: &'static [&'static str],
    /// Cargo's output directory, and the build type as Gradle names output directories and files.
    pub dir: &'static str,
    /// The build type as Gradle names tasks and Xcode names configurations.
    pub title: &'static str,
    /// wasm-bindgen flags: `--debug` keeps its JS glue's checks and names, as wasm-pack's dev profile does.
    pub wasm_bindgen: &'static [&'static str],
    /// Run wasm-opt `-O` when it is on PATH.
    pub wasm_opt: bool,
    /// Linker flags of the web build. Debug: an 8 MiB stack (rustc's default is 1 MiB), as unoptimised rav1d, GPUI's
    /// AVIF decoder, needs about 1.5 MiB; the stack is part of the module's memory, so release keeps the default.
    pub wasm_link_args: &'static [&'static str],
}

/// The profiles' rows. To add a tool's view of a profile: add a field to `ProfileRow` and a value to each row.
const DEBUG: ProfileRow = ProfileRow {
    cargo_args: &[],
    dir: "debug",
    title: "Debug",
    wasm_bindgen: &["--debug"],
    wasm_opt: false,
    wasm_link_args: &["-zstack-size=8388608"],
};
const RELEASE: ProfileRow = ProfileRow {
    cargo_args: &["--release"],
    dir: "release",
    title: "Release",
    wasm_bindgen: &[],
    wasm_opt: true,
    wasm_link_args: &[],
};

impl Profile {
    pub fn row(self) -> &'static ProfileRow {
        match self {
            Profile::Debug => &DEBUG,
            Profile::Release => &RELEASE,
        }
    }

    /// `build` flags of a target that can also package the app's native islands for a host app:
    /// `--native-islands-package`, and `--release`.
    pub fn and_native_islands(flags: &[String]) -> Result<(Profile, bool), CliError> {
        let (native_islands, rest): (Vec<_>, Vec<_>) = flags
            .iter()
            .cloned()
            .partition(|flag| flag == "--native-islands-package");
        Ok((Profile::from_flags(&rest)?, !native_islands.is_empty()))
    }

    /// Flags of a command whose only flag is `--release`.
    pub fn from_flags(flags: &[String]) -> Result<Profile, CliError> {
        flags
            .iter()
            .try_fold(Profile::Debug, |_, flag| match flag.as_str() {
                "--release" => Ok(Profile::Release),
                other => Err(CliError::Usage(format!("unknown argument {other:?}"))),
            })
    }
}

/// `cargo metadata --format-version 1`, the parts `cargo parallax` reads.
#[derive(Deserialize)]
pub struct Metadata {
    pub packages: Vec<MetaPackage>,
    pub target_directory: PathBuf,
    /// The dependency graph; `None` only under `--no-deps`, which `App::find` never passes.
    pub resolve: Option<Resolve>,
}

#[derive(Clone, Deserialize)]
pub struct MetaPackage {
    pub name: String,
    pub version: String,
    /// `package.description`; the installers' one line.
    #[serde(default)]
    pub description: Option<String>,
    /// Cargo's package id, what `resolve` names packages by.
    #[serde(default)]
    pub id: String,
    pub manifest_path: PathBuf,
    pub targets: Vec<MetaTarget>,
    /// `[package.metadata]` as JSON (`null` when absent); plugin.rs reads its `parallax` table.
    #[serde(default)]
    pub metadata: serde_json::Value,
}

/// `resolve` of `cargo metadata`: each package's dependencies, by id.
#[derive(Deserialize)]
pub struct Resolve {
    pub nodes: Vec<ResolveNode>,
}

#[derive(Deserialize)]
pub struct ResolveNode {
    pub id: String,
    pub deps: Vec<NodeDep>,
    /// The package's cargo features turned on in this build.
    #[serde(default)]
    pub features: Vec<String>,
}

#[derive(Deserialize)]
pub struct NodeDep {
    pub pkg: String,
    pub dep_kinds: Vec<DepKind>,
}

/// One way a package depends on another: `kind` is `None` for a normal dependency, `"dev"` or `"build"` otherwise.
#[derive(Deserialize)]
pub struct DepKind {
    pub kind: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct MetaTarget {
    pub name: String,
    pub crate_types: Vec<String>,
}

/// The cargo that runs us (`CARGO`, set by `cargo parallax`), else `cargo` on PATH.
pub fn cargo() -> std::ffi::OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// The app crate in the current directory: its Cargo.toml, `cargo metadata` of its workspace (dependencies included:
/// Android finds parallax-android in it, the web wasm-bindgen's version) and its own package.
pub struct App {
    pub manifest: PathBuf,
    pub metadata: Metadata,
    pub package: MetaPackage,
}

impl App {
    pub fn find(app_dir: &Path) -> Result<App, CliError> {
        let manifest = app_dir.join("Cargo.toml");
        let out = capture(
            Command::new(cargo())
                .args(["metadata", "--format-version", "1", "--manifest-path"])
                .arg(&manifest),
            "cargo metadata",
            CARGO_FIX,
        )?;
        let metadata: Metadata =
            serde_json::from_slice(&out).map_err(|e| CliError::Metadata(e.to_string()))?;
        // Both sides canonical: on Windows that is a `\\?\` path, which cargo metadata does not write.
        let canonical = manifest.canonicalize().map_err(|source| CliError::Io {
            path: manifest.clone(),
            source,
        })?;
        let package = metadata
            .packages
            .iter()
            .find(|p| {
                p.manifest_path
                    .canonicalize()
                    .is_ok_and(|path| path == canonical)
            })
            .cloned()
            .ok_or(CliError::NoAppPackage(canonical))?;
        Ok(App {
            manifest,
            metadata,
            package,
        })
    }

    /// `cargo build` of the app crate: `kind` picks its target (`--lib`, or `--bin <name>`), one `--target` per
    /// triple, `envs` set for cargo and the build scripts. With `link_args` (plugins' native objects on iOS,
    /// plugin.rs) it is `cargo rustc`, which hands them to the app crate's own link only, so no dependency rebuilds.
    pub fn build(
        &self,
        kind: &[&str],
        profile: Profile,
        triples: &[&str],
        envs: &[(&str, &OsStr)],
        link_args: &[String],
    ) -> Result<(), CliError> {
        let mut cmd = Command::new(cargo());
        cmd.arg(match link_args {
            [] => "build",
            _ => "rustc",
        })
        .args(kind)
        .arg("--manifest-path")
        .arg(&self.manifest)
        .args(profile.row().cargo_args)
        .envs(envs.iter().copied());
        for triple in triples {
            cmd.args(["--target", triple]);
        }
        if !link_args.is_empty() {
            cmd.arg("--");
            for arg in link_args {
                cmd.arg(format!("-Clink-arg={arg}"));
            }
        }
        step(
            &mut cmd,
            "cargo build",
            CARGO_FIX,
            format!(
                "If a target is missing: rustup target add {}",
                triples.join(" ")
            ),
        )
    }

    /// A file `build` made: `<target dir>/<triple>/<profile>/<name>`.
    pub fn artifact(&self, triple: &str, profile: Profile, name: &str) -> PathBuf {
        self.metadata
            .target_directory
            .join(triple)
            .join(profile.row().dir)
            .join(name)
    }

    /// Where a target's generated project or site goes: `<target dir>/parallax/<target>/<package>`.
    pub fn generated(&self, target: &str) -> PathBuf {
        self.metadata
            .target_directory
            .join("parallax")
            .join(target)
            .join(&self.package.name)
    }

    /// `path` in the `parallax` crate the app uses: source that goes into an island library.
    pub fn facade(&self, path: &str) -> Result<PathBuf, CliError> {
        self.metadata
            .packages
            .iter()
            .find(|package| package.name == "parallax")
            .and_then(|package| package.manifest_path.parent())
            .map(|dir| dir.join(path))
            .filter(|path| path.exists())
            .ok_or_else(|| CliError::NoIslands(self.package.name.clone()))
    }
}

impl MetaPackage {
    /// The library name of the `cdylib` (Android's `.so`, the web's `.wasm`), `-` as `_`.
    pub fn cdylib(&self) -> Result<String, CliError> {
        self.targets
            .iter()
            .find(|t| t.crate_types.iter().any(|c| c == "cdylib"))
            .map(|t| t.name.replace('-', "_"))
            .ok_or_else(|| CliError::NotCdylib(self.name.clone()))
    }

    /// The binary iOS and macOS bundle: the only bin target, or the one named like the package.
    pub fn bin(&self) -> Result<String, CliError> {
        let bins: Vec<&str> = self
            .targets
            .iter()
            .filter(|t| t.crate_types.iter().any(|c| c == "bin"))
            .map(|t| t.name.as_str())
            .collect();
        match bins[..] {
            [] => Err(CliError::NoBin(self.name.clone())),
            [one] => Ok(one.to_string()),
            _ if bins.contains(&self.name.as_str()) => Ok(self.name.clone()),
            _ => Err(CliError::SeveralBins {
                package: self.name.clone(),
                bins: bins.iter().map(|b| b.to_string()).collect(),
            }),
        }
    }
}

pub fn spawn_error(cmd: &Command, fix: &'static str, source: std::io::Error) -> CliError {
    CliError::ToolMissing {
        tool: cmd.get_program().to_string_lossy().into_owned(),
        fix,
        source,
    }
}

/// Runs `cmd`, returning stdout; stderr goes to the terminal.
pub fn capture(
    cmd: &mut Command,
    step: &'static str,
    fix: &'static str,
) -> Result<Vec<u8>, CliError> {
    let out = cmd
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| spawn_error(cmd, fix, e))?;
    match out.status.success() {
        true => Ok(out.stdout),
        false => Err(CliError::StepFailed {
            step,
            status: out.status,
            hint: String::new(),
        }),
    }
}

/// Runs `cmd` with its output on the terminal. Same argument order as `capture`, then the hint on failure.
pub fn step(
    cmd: &mut Command,
    step: &'static str,
    fix: &'static str,
    hint: String,
) -> Result<(), CliError> {
    let status = cmd.status().map_err(|e| spawn_error(cmd, fix, e))?;
    match status.success() {
        true => Ok(()),
        false => Err(CliError::StepFailed { step, status, hint }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_flags_table() {
        // (row name, flags, expected profile dir or the error variant)
        let cases: [(&str, &[&str], Result<&str, &str>); 4] = [
            ("no flags", &[], Ok("debug")),
            ("release", &["--release"], Ok("release")),
            ("release twice", &["--release", "--release"], Ok("release")),
            ("unknown flag", &["--device"], Err("Usage")),
        ];
        for (name, flags, want) in cases {
            let flags: Vec<String> = flags.iter().map(|s| s.to_string()).collect();
            let got = Profile::from_flags(&flags)
                .map(|p| p.row().dir)
                .map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    #[test]
    fn bin_table() {
        let target = |name: &str, kind: &str| MetaTarget {
            name: name.into(),
            crate_types: vec![kind.into()],
        };
        // (row name, targets, expected bin or the error variant)
        type Case = (
            &'static str,
            Vec<MetaTarget>,
            Result<&'static str, &'static str>,
        );
        let cases: Vec<Case> = vec![
            ("one bin", vec![target("hello", "bin")], Ok("hello")),
            (
                "bin next to a cdylib",
                vec![target("hello", "cdylib"), target("app", "bin")],
                Ok("app"),
            ),
            (
                "several, one named like the package",
                vec![target("tool", "bin"), target("hello", "bin")],
                Ok("hello"),
            ),
            ("no bin", vec![target("hello", "cdylib")], Err("NoBin")),
            (
                "several, none named like the package",
                vec![target("a", "bin"), target("b", "bin")],
                Err("SeveralBins"),
            ),
        ];
        for (name, targets, want) in cases {
            let package = MetaPackage {
                name: "hello".into(),
                version: "0.1.0".into(),
                description: None,
                id: String::new(),
                manifest_path: "/app/Cargo.toml".into(),
                targets,
                metadata: serde_json::Value::Null,
            };
            let got = package.bin().map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
    }
}
