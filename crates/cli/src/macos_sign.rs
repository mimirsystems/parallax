//! Signing, notarizing and packing the macOS bundle (docs/cli-desktop.md). `resolve` checks what the config and flags
//! ask for before the build; `plan` turns it into Apple tool calls (both pure, tested on any host); `run` executes the
//! calls or, with `--dry-run`, prints them. Credentials never pass through here: codesign gets a certificate's name
//! and finds it in the developer's keychain; notarytool gets a keychain profile's name (`notarytool store-credentials`).
//!
//! Ported from tauri-apps/tauri @ bd9e9fd08f9339e5d32aaf9147d3eed768d1a72c: crates/tauri-bundler/src/bundle/macos/app.rs
//! (the nested code walk `add_nested_code_sign_path`, `NESTED_CODE_FOLDER`, inside-out order, `xattr -crs` before
//! signing), crates/tauri-bundler/src/bundle/macos/dmg/mod.rs (an ad-hoc dmg is not signed),
//! crates/tauri-macos-sign/src/keychain.rs (`Keychain::sign`'s codesign arguments) and
//! crates/tauri-macos-sign/src/lib.rs (`notarize_inner`: the `ditto` zip, `notarytool submit --wait --output-format
//! json`, the log on rejection, `staple_app`). Copyright 2016-2019 Cargo-Bundle developers; Copyright 2019-2024 Tauri
//! Programme within The Commons Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see third_party/tauri/.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::Verb;
use crate::cargo::{capture, step};
use crate::config::{Macos, Sign};
use crate::error::CliError;
use crate::macos::XCODE_FIX;

/// Whether `run` executes the plan or only prints it (`--dry-run`: no keychain, no Apple account touched).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Execute,
    DryRun,
}

impl Signing<'_> {
    /// Also pack the dmg, whatever `macos.dmg` says (`cargo parallax package macos`).
    pub fn with_dmg(mut self) -> Self {
        self.dmg = true;
        self
    }
}

/// What this command signs, notarizes and packs, checked before the build.
#[derive(Debug, PartialEq)]
pub struct Signing<'a> {
    sign: &'a Sign,
    /// The notarytool keychain profile's name.
    notarize: Option<String>,
    dmg: bool,
}

/// `run` signs only (the bundle runs on this Mac); `build` also notarizes (`--notarize <profile>`, else
/// `macos.notarize`) and packs the dmg (`macos.dmg`).
pub fn resolve<'a>(
    verb: Verb,
    macos: &'a Macos,
    notarize_flag: Option<String>,
) -> Result<Signing<'a>, CliError> {
    let (notarize, dmg) = match verb {
        Verb::Run => (None, false),
        Verb::Build => (notarize_flag.or_else(|| macos.notarize.clone()), macos.dmg),
    };
    match (&macos.sign, &notarize) {
        (_, Some(profile)) if profile.is_empty() => Err(CliError::NoKeychainProfile),
        (Sign::Unsigned | Sign::AdHoc, Some(_)) => Err(CliError::NotarizeNeedsIdentity),
        (sign, notarize) => Ok(Signing {
            sign,
            notarize: notarize.clone(),
            dmg,
        }),
    }
}

/// Code inside the bundle, signed before the bundle itself.
#[derive(Debug, PartialEq)]
pub struct Nested {
    pub path: PathBuf,
    /// Executables get the hardened runtime; libraries and frameworks do not.
    pub executable: bool,
}

/// The folders of a bundle's `Contents` (or a framework's current version) that hold code. To sign code kept
/// elsewhere: add its folder.
const NESTED_CODE_FOLDER: [&str; 6] = [
    "MacOS",
    "Frameworks",
    "Plugins",
    "Helpers",
    "XPCServices",
    "Libraries",
];

/// Nested bundle extension → (the folder inside it that holds its code, whether it is an executable). To sign another
/// kind of bundle: add a row.
const NESTED_BUNDLES: [(&str, &str, bool); 3] = [
    // Several versions: the current one is signed.
    ("framework", "Versions/Current", false),
    ("xpc", "Contents", true),
    ("app", "Contents", true),
];

/// The code under `dir`'s code folders, inside out: a nested bundle's own code comes before the bundle. Symlinks and
/// hidden files are skipped; a file with no extension is an executable, a `.dylib` a library.
pub fn nested_code(dir: &Path, out: &mut Vec<Nested>) {
    for folder in NESTED_CODE_FOLDER.map(|f| dir.join(f)) {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        // Sorted, so the plan (and a dry run's output) is the same on every run.
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let hidden = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if path.is_symlink() || hidden {
                continue;
            }
            let ext = path.extension().and_then(OsStr::to_str);
            if path.is_dir() {
                if let Some((_, inner, executable)) =
                    NESTED_BUNDLES.iter().find(|(e, ..)| Some(*e) == ext)
                {
                    let inner_dir = path.join(inner);
                    nested_code(
                        if inner_dir.exists() {
                            &inner_dir
                        } else {
                            &path
                        },
                        out,
                    );
                    out.push(Nested {
                        path,
                        executable: *executable,
                    });
                }
            } else if path.is_file() && matches!(ext, None | Some("dylib")) {
                out.push(Nested {
                    executable: ext.is_none(),
                    path,
                });
            }
        }
    }
}

/// One Apple tool call.
#[derive(Debug, PartialEq)]
pub struct Cmd {
    /// The step's name in an error.
    what: &'static str,
    program: &'static str,
    args: Vec<OsString>,
    /// What to check when it fails.
    hint: &'static str,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    /// Runs; a failure stops the plan.
    Run(Cmd),
    /// `notarytool submit --wait`: Apple's verdict must be `Accepted`; otherwise `notarytool log` is fetched and shown.
    Notarize {
        submit: Cmd,
        file: PathBuf,
        profile: String,
    },
}

const IDENTITY_HINT: &str = "Check macos.signing_identity against the certificates in your keychain: security find-identity -v -p codesigning";
const PROFILE_HINT: &str = "Check the keychain profile: create it once with xcrun notarytool store-credentials <name> (docs/getting-started-macos.md)";
const STAPLE_HINT: &str = "Notarization was accepted; stapling needs Apple's ticket service: retry, or check xcrun stapler validate";
const SPCTL_HINT: &str = "Gatekeeper rejects the signed bundle; see the spctl output above";

fn cmd(what: &'static str, program: &'static str, args: Vec<OsString>, hint: &'static str) -> Cmd {
    Cmd {
        what,
        program,
        args,
        hint,
    }
}

fn os<const N: usize>(args: [&OsStr; N]) -> Vec<OsString> {
    args.iter().map(|a| a.to_os_string()).collect()
}

/// `codesign` with a Developer ID: forced over the linker's ad-hoc signature, timestamped (notarization requires
/// it), the hardened runtime on executables.
fn codesign(identity: &str, path: &Path, executable: bool, entitlements: Option<&Path>) -> Step {
    let mut args = os(["--force".as_ref(), "--timestamp".as_ref()]);
    if executable {
        args.extend(os(["--options".as_ref(), "runtime".as_ref()]));
    }
    if let Some(entitlements) = entitlements {
        args.extend(os(["--entitlements".as_ref(), entitlements.as_os_str()]));
    }
    args.extend(os(["--sign".as_ref(), identity.as_ref(), path.as_os_str()]));
    Step::Run(cmd("codesign", "codesign", args, IDENTITY_HINT))
}

/// Submit `submit` to Apple, staple the ticket to `staple` (the app for a zip, the dmg itself), then check the ticket
/// and Gatekeeper's verdict (`spctl_type`: `execute` for an app; `open` with the primary signature for a dmg).
fn notarize(
    steps: &mut Vec<Step>,
    submit: &Path,
    staple: &Path,
    profile: &str,
    spctl_type: &[&str],
) {
    let staple_os = staple.as_os_str();
    steps.push(Step::Notarize {
        submit: cmd(
            "notarytool submit",
            "xcrun",
            os([
                "notarytool".as_ref(),
                "submit".as_ref(),
                submit.as_os_str(),
                "--keychain-profile".as_ref(),
                profile.as_ref(),
                "--wait".as_ref(),
                "--output-format".as_ref(),
                "json".as_ref(),
            ]),
            PROFILE_HINT,
        ),
        file: submit.to_path_buf(),
        profile: profile.to_string(),
    });
    let staple_args = os([
        "stapler".as_ref(),
        "staple".as_ref(),
        "-v".as_ref(),
        staple_os,
    ]);
    let validate_args = os(["stapler".as_ref(), "validate".as_ref(), staple_os]);
    steps.push(Step::Run(cmd(
        "stapler staple",
        "xcrun",
        staple_args,
        STAPLE_HINT,
    )));
    steps.push(Step::Run(cmd(
        "stapler validate",
        "xcrun",
        validate_args,
        STAPLE_HINT,
    )));
    let mut spctl = os(["--assess".as_ref(), "--type".as_ref()]);
    spctl.extend(spctl_type.iter().map(OsString::from));
    spctl.extend(os(["-vv".as_ref(), staple_os]));
    steps.push(Step::Run(cmd("spctl --assess", "spctl", spctl, SPCTL_HINT)));
}

/// The Apple tool calls for `app` (`app_dir` is parallax.toml's directory; `nested` the bundle's inner code, from
/// `nested_code`): sign inside out and verify; notarize the zipped app, staple and assess it; then the dmg, which a
/// Developer ID bundle gets signed and notarized the same way.
pub fn plan(signing: &Signing, app_dir: &Path, app: &Path, nested: &[Nested]) -> Vec<Step> {
    let app_os = app.as_os_str();
    let verify = Step::Run(cmd(
        "codesign --verify",
        "codesign",
        os([
            "--verify".as_ref(),
            "--deep".as_ref(),
            "--strict".as_ref(),
            "--verbose=2".as_ref(),
            app_os,
        ]),
        IDENTITY_HINT,
    ));
    let mut steps = Vec::new();
    let identity = match signing.sign {
        Sign::Unsigned => None,
        Sign::AdHoc => {
            steps.push(Step::Run(cmd(
                "codesign --sign -",
                "codesign",
                os(["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), app_os]),
                "Or set macos.codesign = false in parallax.toml",
            )));
            steps.push(verify);
            None
        }
        Sign::DeveloperId {
            identity,
            entitlements,
        } => {
            // Extended attributes (Finder info, resource forks) make codesign fail (Apple QA1940).
            steps.push(Step::Run(cmd(
                "xattr -crs",
                "xattr",
                os(["-crs".as_ref(), app_os]),
                "",
            )));
            steps.extend(
                nested
                    .iter()
                    .map(|n| codesign(identity, &n.path, n.executable, None)),
            );
            let entitlements = entitlements.as_ref().map(|e| app_dir.join(e));
            steps.push(codesign(identity, app, true, entitlements.as_deref()));
            steps.push(verify);
            Some(identity)
        }
    };
    if let Some(profile) = &signing.notarize {
        // ditto makes the zip Finder would; notarytool takes a zip, dmg or pkg, not a bare .app.
        let zip = app.with_extension("zip");
        steps.push(Step::Run(cmd(
            "ditto",
            "ditto",
            os([
                "-c".as_ref(),
                "-k".as_ref(),
                "--keepParent".as_ref(),
                "--sequesterRsrc".as_ref(),
                app_os,
                zip.as_os_str(),
            ]),
            "",
        )));
        notarize(&mut steps, &zip, app, profile, &["execute"]);
    }
    if signing.dmg {
        let dmg = app.with_extension("dmg");
        steps.push(Step::Run(cmd(
            "hdiutil create",
            "hdiutil",
            os([
                "create".as_ref(),
                "-volname".as_ref(),
                app.file_stem().unwrap_or(app_os),
                "-srcfolder".as_ref(),
                app_os,
                "-ov".as_ref(),
                "-format".as_ref(),
                "UDZO".as_ref(),
                dmg.as_os_str(),
            ]),
            "",
        )));
        if let Some(identity) = identity {
            steps.push(codesign(identity, &dmg, false, None));
        }
        if let Some(profile) = &signing.notarize {
            let open = ["open", "--context", "context:primary-signature"];
            notarize(&mut steps, &dmg, &dmg, profile, &open);
        }
    }
    steps
}

/// Executes `steps` in order, or prints them (`Mode::DryRun`).
pub fn run(steps: &[Step], mode: Mode) -> Result<(), CliError> {
    for s in steps {
        match mode {
            Mode::DryRun => println!("cargo parallax: dry run: {s}"),
            Mode::Execute => execute(s)?,
        }
    }
    Ok(())
}

fn execute(s: &Step) -> Result<(), CliError> {
    match s {
        Step::Run(c) => step(&mut c.command(), c.what, XCODE_FIX, c.hint.into()),
        Step::Notarize {
            submit,
            file,
            profile,
        } => {
            println!("cargo parallax: {submit} (waits for Apple, usually a few minutes)");
            let out =
                capture(&mut submit.command(), submit.what, XCODE_FIX).map_err(|e| match e {
                    CliError::StepFailed { step, status, .. } => CliError::StepFailed {
                        step,
                        status,
                        hint: PROFILE_HINT.into(),
                    },
                    other => other,
                })?;
            let submission = Submission::parse(&out)?;
            println!(
                "cargo parallax: notarization {} for {} ({}: {})",
                submission.status.as_deref().unwrap_or("Pending"),
                file.display(),
                submission.id,
                submission.message
            );
            if submission.accepted() {
                return Ok(());
            }
            let log = capture(
                Command::new("xcrun")
                    .args(["notarytool", "log", &submission.id, "--keychain-profile"])
                    .arg(profile),
                "notarytool log",
                XCODE_FIX,
            )?;
            Err(CliError::NotarizeRejected {
                file: file.clone(),
                status: submission.status.unwrap_or_default(),
                id: submission.id,
                log: String::from_utf8_lossy(&log).into_owned(),
            })
        }
    }
}

impl Cmd {
    fn command(&self) -> Command {
        let mut command = Command::new(self.program);
        command.args(&self.args);
        command
    }
}

/// The command as a shell would take it: arguments with spaces or quotes single-quoted.
impl fmt::Display for Cmd {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.program)?;
        for arg in &self.args {
            let arg = arg.to_string_lossy();
            let plain = !arg.is_empty()
                && arg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./:=+,@".contains(c));
            match plain {
                true => write!(f, " {arg}")?,
                false => write!(f, " '{}'", arg.replace('\'', r"'\''"))?,
            }
        }
        Ok(())
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Step::Run(c) => write!(f, "{c}"),
            Step::Notarize {
                submit, profile, ..
            } => write!(
                f,
                "{submit}   (not Accepted: xcrun notarytool log <id> --keychain-profile {profile})"
            ),
        }
    }
}

/// `notarytool submit --wait --output-format json`'s answer (tauri-macos-sign's `NotarytoolSubmitOutput`).
#[derive(Debug, Deserialize, PartialEq)]
struct Submission {
    id: String,
    #[serde(default)]
    status: Option<String>,
    message: String,
}

impl Submission {
    fn parse(json: &[u8]) -> Result<Submission, CliError> {
        serde_json::from_slice(json).map_err(|e| CliError::ToolOutput {
            tool: "notarytool submit",
            reason: format!("{e}: {}", String::from_utf8_lossy(json)),
        })
    }

    /// With `--wait`, anything but `Accepted` (`Invalid`, `Rejected`, no status) is a failure.
    fn accepted(&self) -> bool {
        self.status.as_deref() == Some("Accepted")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const APP: &str = "[app]\nname = \"Hello\"\nid = \"io.github.xuckless.parallax.hello\"\n";
    const DEV_ID: &str = "signing_identity = \"Developer ID Application: Jane Doe (ABCDE12345)\"\n";
    const ID: &str = "'Developer ID Application: Jane Doe (ABCDE12345)'";
    const BUNDLE: &str = "/t/Hello.app";

    #[test]
    fn plan_table() {
        let verify = "codesign --verify --deep --strict --verbose=2 /t/Hello.app".to_string();
        // The entitlements path is `Path::join`ed onto the app's directory, so it takes the host's separator (a CLI
        // test on Windows; signing itself only runs on macOS).
        let entitlements = match cfg!(windows) {
            true => r"'/app\macos/app.entitlements'",
            false => "/app/macos/app.entitlements",
        };
        let ad_hoc = vec![
            "codesign --force --sign - /t/Hello.app".to_string(),
            verify.clone(),
        ];
        let sign_app =
            format!("codesign --force --timestamp --options runtime --sign {ID} /t/Hello.app");
        let developer_id = vec![
            "xattr -crs /t/Hello.app".to_string(),
            sign_app.clone(),
            verify.clone(),
        ];
        let notarize = |submit: &str, staple: &str, spctl: &str| {
            vec![
                format!(
                    "xcrun notarytool submit {submit} --keychain-profile notary --wait --output-format json   (not Accepted: xcrun notarytool log <id> --keychain-profile notary)"
                ),
                format!("xcrun stapler staple -v {staple}"),
                format!("xcrun stapler validate {staple}"),
                format!("spctl --assess --type {spctl} -vv {staple}"),
            ]
        };
        let zip = "ditto -c -k --keepParent --sequesterRsrc /t/Hello.app /t/Hello.zip".to_string();
        let notarize_app = [
            vec![zip],
            notarize("/t/Hello.zip", "/t/Hello.app", "execute"),
        ]
        .concat();
        let hdiutil =
            "hdiutil create -volname Hello -srcfolder /t/Hello.app -ov -format UDZO /t/Hello.dmg"
                .to_string();
        let sign_dmg = format!("codesign --force --timestamp --sign {ID} /t/Hello.dmg");
        let nested = [
            Nested {
                path: "/t/Hello.app/Contents/Frameworks/A.framework/Versions/Current/A".into(),
                executable: true,
            },
            Nested {
                path: "/t/Hello.app/Contents/Frameworks/A.framework".into(),
                executable: false,
            },
        ];
        // (row name, verb, [macos] lines, --notarize flag, nested code, expected commands or the error variant)
        type Case<'a> = (
            &'a str,
            Verb,
            String,
            Option<&'a str>,
            &'a [Nested],
            Result<Vec<String>, &'a str>,
        );
        let cases: Vec<Case> = vec![
            (
                "ad-hoc (default)",
                Verb::Build,
                String::new(),
                None,
                &[],
                Ok(ad_hoc.clone()),
            ),
            (
                "unsigned",
                Verb::Build,
                "codesign = false\n".into(),
                None,
                &[],
                Ok(vec![]),
            ),
            (
                "unsigned + dmg",
                Verb::Build,
                "codesign = false\ndmg = true\n".into(),
                None,
                &[],
                Ok(vec![hdiutil.clone()]),
            ),
            (
                "ad-hoc + dmg: the dmg is not signed",
                Verb::Build,
                "dmg = true\n".into(),
                None,
                &[],
                Ok([ad_hoc.clone(), vec![hdiutil.clone()]].concat()),
            ),
            (
                "Developer ID",
                Verb::Build,
                DEV_ID.into(),
                None,
                &[],
                Ok(developer_id.clone()),
            ),
            (
                "Developer ID + entitlements, relative to parallax.toml",
                Verb::Build,
                format!("{DEV_ID}entitlements = \"macos/app.entitlements\"\n"),
                None,
                &[],
                Ok(vec![
                    "xattr -crs /t/Hello.app".into(),
                    format!(
                        "codesign --force --timestamp --options runtime --entitlements {entitlements} --sign {ID} /t/Hello.app"
                    ),
                    verify.clone(),
                ]),
            ),
            (
                "Developer ID, nested code inside out, runtime on executables only",
                Verb::Build,
                DEV_ID.into(),
                None,
                &nested,
                Ok(vec![
                    "xattr -crs /t/Hello.app".into(),
                    format!(
                        "codesign --force --timestamp --options runtime --sign {ID} /t/Hello.app/Contents/Frameworks/A.framework/Versions/Current/A"
                    ),
                    format!(
                        "codesign --force --timestamp --sign {ID} /t/Hello.app/Contents/Frameworks/A.framework"
                    ),
                    sign_app.clone(),
                    verify.clone(),
                ]),
            ),
            (
                "Developer ID + --notarize",
                Verb::Build,
                DEV_ID.into(),
                Some("notary"),
                &[],
                Ok([developer_id.clone(), notarize_app.clone()].concat()),
            ),
            (
                "Developer ID + macos.notarize",
                Verb::Build,
                format!("{DEV_ID}notarize = {{ keychain_profile = \"notary\" }}\n"),
                None,
                &[],
                Ok([developer_id.clone(), notarize_app.clone()].concat()),
            ),
            (
                "--notarize overrides macos.notarize",
                Verb::Build,
                format!("{DEV_ID}notarize = {{ keychain_profile = \"other\" }}\n"),
                Some("notary"),
                &[],
                Ok([developer_id.clone(), notarize_app.clone()].concat()),
            ),
            (
                "Developer ID + notarize + dmg",
                Verb::Build,
                format!("{DEV_ID}dmg = true\n"),
                Some("notary"),
                &[],
                Ok([
                    developer_id.clone(),
                    notarize_app.clone(),
                    vec![hdiutil.clone(), sign_dmg.clone()],
                    notarize(
                        "/t/Hello.dmg",
                        "/t/Hello.dmg",
                        "open --context context:primary-signature",
                    ),
                ]
                .concat()),
            ),
            (
                "Developer ID + dmg, not notarized",
                Verb::Build,
                format!("{DEV_ID}dmg = true\n"),
                None,
                &[],
                Ok([
                    developer_id.clone(),
                    vec![hdiutil.clone(), sign_dmg.clone()],
                ]
                .concat()),
            ),
            (
                "run signs only: no notarization, no dmg",
                Verb::Run,
                format!("{DEV_ID}notarize = {{ keychain_profile = \"notary\" }}\ndmg = true\n"),
                None,
                &[],
                Ok(developer_id.clone()),
            ),
            (
                "--notarize, ad-hoc: no identity",
                Verb::Build,
                String::new(),
                Some("notary"),
                &[],
                Err("NotarizeNeedsIdentity"),
            ),
            (
                "--notarize, unsigned: no identity",
                Verb::Build,
                "codesign = false\n".into(),
                Some("notary"),
                &[],
                Err("NotarizeNeedsIdentity"),
            ),
            (
                "--notarize with an empty profile",
                Verb::Build,
                DEV_ID.into(),
                Some(""),
                &[],
                Err("NoKeychainProfile"),
            ),
        ];
        for (name, verb, macos, flag, nested, want) in cases {
            let config = Config::parse(&format!("{APP}[macos]\n{macos}")).expect(name);
            let got = resolve(verb, &config.macos, flag.map(String::from))
                .map(|signing| {
                    plan(&signing, Path::new("/app"), Path::new(BUNDLE), nested)
                        .iter()
                        .map(Step::to_string)
                        .collect::<Vec<_>>()
                })
                .map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    #[test]
    fn nested_code_table() {
        // A bundle laid out on disk; the walk must list its code inside out, skipping resources, hidden files and
        // symlinks.
        let root =
            std::env::temp_dir().join(format!("parallax-nested-code-{}", std::process::id()));
        let contents = root.join("Hello.app/Contents");
        let files = [
            "MacOS/hello",
            "MacOS/.hidden",
            "Resources/AppIcon.icns",
            "Frameworks/libfoo.dylib",
            "Frameworks/notes.txt",
            "Frameworks/A.framework/Versions/A/A",
            "Frameworks/A.framework/Versions/A/Helpers/tool",
            "Helpers/Helper.app/Contents/MacOS/helper",
            "Helpers/Helper.app/Contents/Info.plist",
        ];
        for file in files {
            let path = contents.join(file);
            std::fs::create_dir_all(path.parent().expect("has a parent")).expect("test dir");
            std::fs::write(&path, b"").expect("test file");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                "A",
                contents.join("Frameworks/A.framework/Versions/Current"),
            )
            .expect("symlink");
            std::os::unix::fs::symlink(
                "Versions/Current/A",
                contents.join("Frameworks/A.framework/A"),
            )
            .expect("symlink");
        }
        let mut got = Vec::new();
        nested_code(&contents, &mut got);
        let got: Vec<(PathBuf, bool)> = got
            .into_iter()
            .map(|n| {
                (
                    n.path
                        .strip_prefix(&contents)
                        .expect("inside")
                        .to_path_buf(),
                    n.executable,
                )
            })
            .collect();
        let _ = std::fs::remove_dir_all(&root);
        // (path under Contents, executable)
        let want = [
            ("MacOS/hello", true),
            #[cfg(unix)]
            ("Frameworks/A.framework/Versions/Current/Helpers/tool", true),
            ("Frameworks/A.framework", false),
            ("Frameworks/libfoo.dylib", false),
            ("Helpers/Helper.app/Contents/MacOS/helper", true),
            ("Helpers/Helper.app", true),
        ];
        // Compared as paths: the walk joins with the host's separator.
        let want: Vec<(PathBuf, bool)> = want.iter().map(|(p, e)| (PathBuf::from(p), *e)).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn submission_table() {
        // (row name, notarytool's stdout, accepted or the error variant)
        let cases = [
            (
                "accepted",
                r#"{"id":"2efe2717","message":"Processing complete","status":"Accepted"}"#,
                Ok(true),
            ),
            (
                "invalid",
                r#"{"id":"2efe2717","message":"Processing complete","status":"Invalid"}"#,
                Ok(false),
            ),
            (
                "no status",
                r#"{"id":"2efe2717","message":"Successfully uploaded file"}"#,
                Ok(false),
            ),
            (
                "not json",
                "Error: HTTP status code: 401",
                Err("ToolOutput"),
            ),
        ];
        for (name, json, want) in cases {
            let got = Submission::parse(json.as_bytes())
                .map(|s| s.accepted())
                .map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }
}
