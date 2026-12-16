//! cargo parallax: build and run GPUI apps on Android, iOS, the web, macOS, Linux and Windows from parallax.toml.
//! Reference: docs/cli.md.

mod android;
mod apple_library;
mod cargo;
mod config;
mod desktop;
mod doctor;
mod error;
mod file_types;
mod home_screen_widgets;
mod icon;
mod inlays;
mod ios;
mod ios_extensions;
mod macos;
mod macos_sign;
mod new;
mod package;
mod plugin;
mod privacy;
mod publish;
mod shot;
mod splash;
mod template;
mod version;
mod web;

use std::path::Path;

use config::Config;
use error::CliError;

/// What a command does with its target: `run` builds, installs and launches; `build` stops at the package.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verb {
    Run,
    Build,
}

/// Every verb, in the order of each command's `flags`.
const VERBS: [Verb; 2] = [Verb::Run, Verb::Build];

impl Verb {
    /// The verb as typed, also cargo's own subcommand for it (desktop.rs).
    pub fn name(self) -> &'static str {
        match self {
            Verb::Run => "run",
            Verb::Build => "build",
        }
    }
}

/// Where a target builds, and whether `<verb>` with no target picks it.
enum Kind {
    /// Android, iOS and the web: always named. `host` is the `std::env::consts::OS` it builds on (no cross builds);
    /// `None`: any host.
    Mobile { host: Option<&'static str> },
    /// A desktop: built only on its own OS `host`, and what `<verb>` with no target picks there.
    Desktop { host: &'static str },
}

impl Kind {
    fn host(&self) -> Option<&'static str> {
        match self {
            Kind::Mobile { host } => *host,
            Kind::Desktop { host } => Some(host),
        }
    }
}

/// A command's work: the verb, the app directory, its parsed `parallax.toml`, the flags after `<verb> <target>` and
/// the app's own arguments (after `--`, `run` only). Each handler parses its own flags.
type Handler = fn(Verb, &Path, &Config, &[String], &[String]) -> Result<(), CliError>;

struct Command {
    /// The target's name on the command line.
    name: &'static str,
    kind: Kind,
    handler: Handler,
    /// The flags of `run <name>` and `build <name>`, in `VERBS` order, for the usage text. docs/cli.md's command table
    /// mirrors them: change both together.
    flags: [&'static str; 2],
}

/// Target → where it builds, its handler and its flags. To add a target: add a row.
const COMMANDS: [Command; 6] = [
    Command {
        name: "android",
        kind: Kind::Mobile { host: None },
        handler: android::command,
        flags: [
            "[--release] [--device <serial>]",
            "[--release] [--apk|--aab|--native-islands-package]",
        ],
    },
    Command {
        name: "ios",
        kind: Kind::Mobile {
            host: Some("macos"),
        },
        handler: ios::command,
        flags: [
            "[--release] [--simulator <name|udid> | --device [<name|udid>]]",
            "[--release] [--native-islands-package]",
        ],
    },
    Command {
        name: "web",
        kind: Kind::Mobile { host: None },
        handler: web::command,
        flags: [
            "[--release] [--port <n>] [--host <address>] [--open]",
            "[--release]",
        ],
    },
    Command {
        name: "macos",
        kind: Kind::Desktop { host: "macos" },
        handler: macos::command,
        flags: [
            "[--release]",
            "[--release] [--notarize <keychain profile>] [--dry-run]",
        ],
    },
    Command {
        name: "linux",
        kind: Kind::Desktop { host: "linux" },
        handler: desktop::command,
        flags: ["[--release]", "[--release]"],
    },
    Command {
        name: "windows",
        kind: Kind::Desktop { host: "windows" },
        handler: desktop::command,
        flags: ["[--release]", "[--release]"],
    },
];

/// Usage lines that are no single command.
const USAGE_NOTES: [&str; 10] = [
    "  cargo parallax publish play|app-store|microsoft-store|flathub [--file <package>] [--track <name>] [--url <https url>] [--public] [--dry-run] …   (the stores' test tracks, docs/publishing.md)",
    "  cargo parallax package windows|linux|macos [--format nsis|wix|msix|deb|appimage|pacman|dmg]…   (the installers, docs/cli.md)",
    "  cargo parallax run|build [--release]   (no target: this machine's desktop)",
    "  cargo parallax run <target> … -- <app args>   (the app's own arguments)",
    "  cargo parallax doctor   (every tool the targets need, how each is found and the command that fixes it, docs/cli-doctor.md)",
    "  cargo parallax new <name>            (an app crate in ./<name>, docs/new-app.md)",
    "  cargo parallax new --plugin <name>   (a plugin crate in ./<name>, docs/plugins.md)",
    "  cargo parallax inlays [--check]   (a plugin's inlay kinds, generated from inlays/*.toml, docs/cli-inlays.md)",
    "  cargo parallax shot [--release] [--out <file.png>] [--wait <ms>] [--crop x,y,w,h] [--size <w>x<h>] [--scale <n>] [--weston <dir>] [-- <app args>]   (Linux, docs/cli-shot.md)",
    "  cargo parallax record [--release] [--frames <n> | --duration <ms>] [--fps <n>] [--out <dir|file.mp4|.webm|.gif>] [--crop x,y,w,h] [--size <w>x<h>] [--scale <n>] [--weston <dir>]",
];

/// The spellings of a request for the usage text, which prints it and exits 0. To add one: a row.
const HELP: [&str; 3] = ["--help", "-h", "help"];

/// Every command and its flags, one line each, from `COMMANDS`, then `USAGE_NOTES`.
pub fn usage() -> String {
    COMMANDS
        .iter()
        .flat_map(|command| {
            VERBS.iter().zip(command.flags).map(|(verb, flags)| {
                format!("  cargo parallax {} {} {flags}", verb.name(), command.name)
            })
        })
        .chain(USAGE_NOTES.iter().map(|note| note.to_string()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if wants_help(&args) {
        println!("usage:\n{}", usage());
        return Ok(());
    }
    // `new` makes a crate, so it runs before there is a parallax.toml to read.
    if let Some(made) = new::parse(&args) {
        let (kind, name) = made?;
        new::create(&std::env::current_dir()?, kind, name)?;
        return Ok(());
    }
    let app_dir = std::env::current_dir()?;
    // `inlays` works on a plugin crate, which has no parallax.toml.
    if let Some(mode) = inlays::parse(&args) {
        inlays::command(&app_dir, mode?)?;
        return Ok(());
    }
    if let Some(parsed) = publish::parse(&args) {
        let (store, flags) = parsed?;
        publish::command(&app_dir, &read_config(&app_dir)?, store, &flags)?;
        return Ok(());
    }
    if let Some(parsed) = package::parse(&args) {
        let (target, formats) = parsed?;
        package::command(&app_dir, &read_config(&app_dir)?, target, &formats)?;
        return Ok(());
    }
    if let Some(parsed) = shot::parse(&args) {
        match parsed? {
            shot::Parsed::Help => println!("usage:\n{}", usage()),
            shot::Parsed::Capture(request) => {
                shot::command(&app_dir, &read_config(&app_dir)?, request)?
            }
        }
        return Ok(());
    }
    if args_after_parallax(&args).first().map(String::as_str) == Some("doctor") {
        return Ok(doctor_command(&app_dir)?);
    }
    let (command, verb, flags, app_args) = parse(&args, std::env::consts::OS)?;
    let config = read_config(&app_dir)?;
    // The target's tools, before any long build (doctor.rs's table).
    doctor::require(
        command.name,
        std::env::consts::OS,
        &doctor::Needs {
            triples: match command.name {
                "android" => config
                    .android
                    .abis
                    .iter()
                    .map(|abi| abi.rust_target.to_string())
                    .collect(),
                "web" => vec!["wasm32-unknown-unknown".to_string()],
                _ => Vec::new(),
            },
            bindgen: None,
        },
    )?;
    (command.handler)(verb, &app_dir, &config, flags, app_args)?;
    Ok(())
}

/// `args` without cargo's leading `parallax`.
fn args_after_parallax(args: &[String]) -> &[String] {
    match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    }
}

/// `doctor`: every tool's row. In an app directory the wasm-bindgen row asks for the version its lock file names.
fn doctor_command(app_dir: &Path) -> Result<(), CliError> {
    doctor::doctor(
        std::env::consts::OS,
        &doctor::Needs {
            triples: doctor::all_triples(),
            bindgen: web::locked_bindgen_version(app_dir),
        },
    )
}

/// The app directory's `parallax.toml`, parsed and checked.
fn read_config(app_dir: &Path) -> Result<Config, CliError> {
    let path = app_dir.join("parallax.toml");
    let text = std::fs::read_to_string(&path)
        .map_err(|source| CliError::ConfigMissing { path, source })?;
    Config::parse(&text)
}

/// Whether `args` (after an optional leading `parallax`) ask for the usage text.
fn wants_help(args: &[String]) -> bool {
    let first = match args.first().map(String::as_str) {
        Some("parallax") => args.get(1),
        _ => args.first(),
    };
    first.is_some_and(|arg| HELP.contains(&arg.as_str()))
}

/// The command, its verb, its flags, then the app's own arguments after `--`.
type Parsed<'a> = (&'static Command, Verb, &'a [String], &'a [String]);

/// `[parallax] <verb> [<target>] <flags…> [-- <app args…>]` on host OS `host`; cargo passes the leading `parallax`
/// when run as `cargo parallax`. No target (nothing, or a flag, after the verb): this machine's desktop.
fn parse<'a>(args: &'a [String], host: &str) -> Result<Parsed<'a>, CliError> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    let [verb, rest @ ..] = args else {
        return Err(CliError::Usage("expected a command".into()));
    };
    let verb = *VERBS
        .iter()
        .find(|v| v.name() == verb)
        .ok_or_else(|| CliError::Usage(format!("unknown command {verb:?}")))?;
    let (command, flags) = match rest {
        [name, flags @ ..] if !name.starts_with("--") => (
            COMMANDS
                .iter()
                .find(|c| c.name == name)
                .ok_or_else(|| CliError::Usage(format!("unknown target {name:?}")))?,
            flags,
        ),
        flags => (
            COMMANDS
                .iter()
                .find(|c| matches!(c.kind, Kind::Desktop { host: h } if h == host))
                .ok_or(CliError::NoHostDesktop(host.to_string()))?,
            flags,
        ),
    };
    if let Some(needed) = command.kind.host().filter(|needed| *needed != host) {
        return Err(CliError::WrongHost {
            target: command.name,
            needed,
            host: host.to_string(),
        });
    }
    let (flags, app_args) = match flags.iter().position(|a| a == "--") {
        Some(at) => (&flags[..at], &flags[at + 1..]),
        None => (flags, &flags[flags.len()..]),
    };
    if verb != Verb::Run && !app_args.is_empty() {
        return Err(CliError::Usage(
            "app arguments after `--` go with `run` only".into(),
        ));
    }
    Ok((command, verb, flags, app_args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_table() {
        // (row name, argv after the binary, host OS, expected (verb, target, flags, then `--` and the app's
        // arguments when there are any) or the error variant)
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            &'a str,
            Result<(&'a str, &'a str, &'a [&'a str]), &'a str>,
        );
        let cases: [Case; 27] = [
            (
                "as cargo subcommand",
                &["parallax", "run", "android"],
                "linux",
                Ok(("run", "android", &[])),
            ),
            (
                "as binary",
                &["run", "android"],
                "linux",
                Ok(("run", "android", &[])),
            ),
            (
                "flags go to the handler",
                &["parallax", "build", "android", "--release", "--apk"],
                "windows",
                Ok(("build", "android", &["--release", "--apk"])),
            ),
            (
                "run ios on a Mac",
                &["run", "ios", "--simulator", "iPad Air"],
                "macos",
                Ok(("run", "ios", &["--simulator", "iPad Air"])),
            ),
            (
                "build ios on a Mac",
                &["build", "ios"],
                "macos",
                Ok(("build", "ios", &[])),
            ),
            ("ios off a Mac", &["run", "ios"], "linux", Err("WrongHost")),
            (
                "run web anywhere",
                &["run", "web", "--port", "9000"],
                "windows",
                Ok(("run", "web", &["--port", "9000"])),
            ),
            (
                "build web",
                &["build", "web", "--release"],
                "linux",
                Ok(("build", "web", &["--release"])),
            ),
            (
                "run macos",
                &["parallax", "run", "macos"],
                "macos",
                Ok(("run", "macos", &[])),
            ),
            (
                "build macos --release",
                &["build", "macos", "--release"],
                "macos",
                Ok(("build", "macos", &["--release"])),
            ),
            (
                "macos off a Mac",
                &["build", "macos"],
                "linux",
                Err("WrongHost"),
            ),
            (
                "run linux",
                &["run", "linux"],
                "linux",
                Ok(("run", "linux", &[])),
            ),
            (
                "windows off Windows",
                &["run", "windows"],
                "linux",
                Err("WrongHost"),
            ),
            (
                "no target: host desktop on macOS",
                &["parallax", "run"],
                "macos",
                Ok(("run", "macos", &[])),
            ),
            (
                "no target, flags only: host desktop on Linux",
                &["run", "--release"],
                "linux",
                Ok(("run", "linux", &["--release"])),
            ),
            (
                "no target: host desktop on Windows",
                &["build"],
                "windows",
                Ok(("build", "windows", &[])),
            ),
            (
                "no target on a host with no desktop row",
                &["run"],
                "freebsd",
                Err("NoHostDesktop"),
            ),
            (
                "unknown verb",
                &["install", "android"],
                "linux",
                Err("Usage"),
            ),
            (
                "unknown verb before a host check",
                &["serve", "ios"],
                "linux",
                Err("Usage"),
            ),
            ("unknown target", &["run", "symbian"], "linux", Err("Usage")),
            ("unknown verb alone", &["deploy"], "linux", Err("Usage")),
            ("no command", &["parallax"], "linux", Err("Usage")),
            ("nothing", &[], "linux", Err("Usage")),
            (
                "app arguments after --",
                &["run", "windows", "--release", "--", "--view", "webview2"],
                "windows",
                Ok(("run", "windows", &["--release", "--", "--view", "webview2"])),
            ),
            (
                "app arguments, no target",
                &["run", "--", "--view", "webview2"],
                "linux",
                Ok(("run", "linux", &["--", "--view", "webview2"])),
            ),
            (
                "bare -- is no app argument",
                &["run", "android", "--"],
                "linux",
                Ok(("run", "android", &[])),
            ),
            (
                "app arguments with build",
                &["build", "macos", "--", "x"],
                "macos",
                Err("Usage"),
            ),
        ];
        for (name, args, host, want) in cases {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let got = parse(&args, host)
                .map(|(command, verb, flags, app)| {
                    let app = match app {
                        [] => Vec::new(),
                        app => [&["--".to_string()], app].concat(),
                    };
                    (verb.name(), command.name, [flags, app.as_slice()].concat())
                })
                .map_err(|e| e.variant());
            let want = want
                .map(|(verb, target, flags)| {
                    (verb, target, flags.iter().map(|s| s.to_string()).collect())
                })
                .map_err(String::from);
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn help_table() {
        // (row name, argv after the binary, whether it prints the usage and exits 0)
        let cases: [(&str, &[&str], bool); 6] = [
            ("cargo parallax --help", &["parallax", "--help"], true),
            ("binary -h", &["-h"], true),
            ("help as a command", &["parallax", "help"], true),
            (
                "a command is no help",
                &["parallax", "run", "android"],
                false,
            ),
            (
                "--help after a command goes to the handler",
                &["run", "--help"],
                false,
            ),
            ("nothing", &[], false),
        ];
        for (name, args, want) in cases {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            assert_eq!(wants_help(&args), want, "{name}");
        }
    }

    #[test]
    fn usage_has_every_command() {
        let usage = usage();
        for command in &COMMANDS {
            for verb in VERBS {
                let line = format!(
                    "  cargo parallax {} {} [--release]",
                    verb.name(),
                    command.name
                );
                assert!(usage.contains(&line), "{line:?} in\n{usage}");
            }
        }
        assert_eq!(
            usage.lines().count(),
            COMMANDS.len() * VERBS.len() + USAGE_NOTES.len()
        );
    }
}
