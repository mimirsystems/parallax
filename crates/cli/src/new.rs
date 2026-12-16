//! `cargo parallax new <name>`: an app crate from templates/app/ (the five files of docs/new-app.md).
//! `cargo parallax new --plugin <name>`: a plugin crate in `./<name>` from templates/plugin/: a lib on the
//! `parallax` facade only, Java and Swift declared in `[package.metadata.parallax]` (plugin.rs), an example app, a
//! README with the compatibility row, licence files and a CI workflow for its own repository. docs/plugins.md.

use std::path::Path;

use crate::error::CliError;
use crate::template::{render, write};

/// The parallax line new plugins depend on: `parallax = "<line>"` (docs/compatibility.md). cargo-parallax moves in
/// lockstep with the workspace, so its own version names the line.
const LINE: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);

/// Lower-case Java and Swift keywords: the crate name is the plugin's Java package segment (`com.example.<crate>`)
/// and its Swift module name, so a keyword there would not compile. Rust's own are refused by cargo. To cover another
/// language, add its lower-case keywords.
const KEYWORDS: &[&str] = &[
    // Java (JLS §3.9), reserved literals included.
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
    // Swift (The Swift Programming Language, Lexical Structure: keywords used in declarations, statements and
    // expressions).
    "associatedtype",
    "deinit",
    "extension",
    "fileprivate",
    "func",
    "init",
    "inout",
    "internal",
    "let",
    "open",
    "operator",
    "precedencegroup",
    "protocol",
    "rethrows",
    "struct",
    "subscript",
    "typealias",
    "var",
    "defer",
    "fallthrough",
    "guard",
    "in",
    "repeat",
    "where",
    "any",
    "as",
    "await",
    "is",
    "nil",
    "self",
];

/// The Rust toolchain of that line: the workspace's rust-toolchain.toml channel (a test keeps them equal).
const TOOLCHAIN: &str = "1.100.0";

/// Output path (`{{key}}` filled like the text) → template text. To add a file: put it under templates/plugin/ and
/// add a row. Manifests are stored as `Cargo.toml.tmpl`: `cargo package` leaves out any directory holding a
/// `Cargo.toml` (a nested package), and the template must ship inside cargo-parallax.
const FILES: [(&str, &str); 18] = [
    (
        "Cargo.toml",
        include_str!("../templates/plugin/Cargo.toml.tmpl"),
    ),
    ("README.md", include_str!("../templates/plugin/README.md")),
    (
        "LICENSE-MIT",
        include_str!("../templates/plugin/LICENSE-MIT"),
    ),
    // Parallax's own Apache-2.0 text, which cargo-parallax ships.
    ("LICENSE-APACHE", include_str!("../LICENSE")),
    (
        "rust-toolchain.toml",
        include_str!("../templates/plugin/rust-toolchain.toml"),
    ),
    (".gitignore", include_str!("../templates/plugin/gitignore")),
    (
        ".github/workflows/ci.yml",
        include_str!("../templates/plugin/github/workflows/ci.yml"),
    ),
    ("src/lib.rs", include_str!("../templates/plugin/src/lib.rs")),
    (
        "src/android.rs",
        include_str!("../templates/plugin/src/android.rs"),
    ),
    ("src/ios.rs", include_str!("../templates/plugin/src/ios.rs")),
    (
        "android/java/{{java_dir}}/{{class}}.java",
        include_str!("../templates/plugin/android/java/Greeting.java"),
    ),
    (
        "android/application.xml",
        include_str!("../templates/plugin/android/application.xml"),
    ),
    (
        "android/proguard-rules.pro",
        include_str!("../templates/plugin/android/proguard-rules.pro"),
    ),
    (
        "ios/{{class}}.swift",
        include_str!("../templates/plugin/ios/Greeting.swift"),
    ),
    (
        "example/Cargo.toml",
        include_str!("../templates/plugin/example/Cargo.toml.tmpl"),
    ),
    (
        "example/parallax.toml",
        include_str!("../templates/plugin/example/parallax.toml"),
    ),
    (
        "example/src/lib.rs",
        include_str!("../templates/plugin/example/src/lib.rs"),
    ),
    (
        "example/src/main.rs",
        include_str!("../templates/plugin/example/src/main.rs"),
    ),
];

/// The app's files, as [`FILES`] are the plugin's: rust-toolchain.toml and .gitignore are the plugin template's.
const APP_FILES: [(&str, &str); 6] = [
    (
        "Cargo.toml",
        include_str!("../templates/app/Cargo.toml.tmpl"),
    ),
    (
        "parallax.toml",
        include_str!("../templates/app/parallax.toml"),
    ),
    (
        "rust-toolchain.toml",
        include_str!("../templates/plugin/rust-toolchain.toml"),
    ),
    (".gitignore", include_str!("../templates/plugin/gitignore")),
    ("src/lib.rs", include_str!("../templates/app/src/lib.rs")),
    ("src/main.rs", include_str!("../templates/app/src/main.rs")),
];

/// What `new` makes: a row of [`KINDS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    App,
    Plugin,
}

/// Per kind: the flag that picks it, its files, and whether `parallax*` names are refused (they are the project's own
/// crates: a plugin's name is public, an app's is the owner's).
const KINDS: [KindRow; 2] = [
    KindRow {
        kind: Kind::App,
        flag: None,
        files: &APP_FILES,
        refuse_own_prefix: false,
    },
    KindRow {
        kind: Kind::Plugin,
        flag: Some("--plugin"),
        files: &FILES,
        refuse_own_prefix: true,
    },
];

struct KindRow {
    kind: Kind,
    flag: Option<&'static str>,
    files: &'static [(&'static str, &'static str)],
    refuse_own_prefix: bool,
}

/// `new [--plugin] <name>` (cargo passes a leading `parallax`); `None` when the arguments are no `new` command.
pub fn parse(args: &[String]) -> Option<Result<(Kind, &str), CliError>> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    match args {
        [new, rest @ ..] if new == "new" => Some(
            KINDS
                .iter()
                .find_map(|row| match (row.flag, rest) {
                    (Some(flag), [given, name]) if given == flag => Some((row.kind, name.as_str())),
                    (None, [name]) if !name.starts_with('-') => Some((row.kind, name.as_str())),
                    _ => None,
                })
                .ok_or_else(|| CliError::Usage("new takes <name>, or --plugin <name>".into())),
        ),
        _ => None,
    }
}

/// `{{key}}` values from the plugin's name, which must be a crate name that does not take Parallax's own prefix
/// (docs/plugins.md: neutral names).
fn vars(name: &str, refuse_own_prefix: bool) -> Result<Vec<(&'static str, String)>, CliError> {
    let refuse = |reason| {
        Err(CliError::PluginName {
            name: name.to_string(),
            reason,
        })
    };
    let starts_with_letter = name.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    if !starts_with_letter
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return refuse("use lower-case letters, digits, - and _, starting with a letter");
    }
    if refuse_own_prefix && name.starts_with("parallax") {
        return refuse("parallax-* names are the project's own crates; pick a neutral name");
    }
    let crate_name = name.replace('-', "_");
    if KEYWORDS.contains(&crate_name.as_str()) {
        return refuse(
            "a Java or Swift keyword can't name the plugin's Java package or Swift module",
        );
    }
    let class: String = name
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| part[..1].to_ascii_uppercase() + &part[1..])
        .collect();
    let java_package = format!("com.example.{crate_name}");
    Ok(vec![
        ("name", name.to_string()),
        ("crate", crate_name),
        ("class", class),
        ("java_dir", java_package.replace('.', "/")),
        ("java_package", java_package),
        // Apple bundle ids take no `_`.
        ("bundle", name.replace(['-', '_'], "")),
        ("line", LINE.to_string()),
        ("toolchain", TOOLCHAIN.to_string()),
    ])
}

/// The crate's files of `kind`: (path, text).
fn files(kind: Kind, name: &str) -> Result<Vec<(String, String)>, CliError> {
    let row = KINDS
        .iter()
        .find(|row| row.kind == kind)
        .ok_or_else(|| CliError::Usage("no such kind".into()))?;
    let vars = vars(name, row.refuse_own_prefix)?;
    Ok(row
        .files
        .iter()
        .map(|(path, text)| (render(path, &vars), render(text, &vars)))
        .collect())
}

/// Writes the app or plugin into `dir/<name>`, which must not exist yet.
pub fn create(dir: &Path, kind: Kind, name: &str) -> Result<(), CliError> {
    let files = files(kind, name)?;
    let root = dir.join(name);
    if root.exists() {
        return Err(CliError::DirExists(root));
    }
    for (path, text) in &files {
        write(&root.join(path), text.as_bytes())?;
    }
    let next = match kind {
        Kind::App => format!("cd {name} && cargo parallax run"),
        Kind::Plugin => format!("cd {name}/example && cargo parallax run"),
    };
    println!(
        "cargo parallax: {kind:?} {name} in {}. Next: {next}",
        root.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn parse_table() {
        // (row name, argv after the binary, expected: None (not `new`), Ok(name) or the error variant)
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            Option<Result<(Kind, &'a str), &'a str>>,
        );
        let cases: [Case; 7] = [
            (
                "as cargo subcommand",
                &["parallax", "new", "--plugin", "maps"],
                Some(Ok((Kind::Plugin, "maps"))),
            ),
            (
                "as binary",
                &["new", "--plugin", "maps"],
                Some(Ok((Kind::Plugin, "maps"))),
            ),
            ("no name", &["new", "--plugin"], Some(Err("Usage"))),
            ("an app", &["new", "hello"], Some(Ok((Kind::App, "hello")))),
            ("a stray flag", &["new", "--x"], Some(Err("Usage"))),
            ("another command", &["run", "android"], None),
            ("nothing", &[], None),
        ];
        for (name, args, want) in cases {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let got = parse(&args).map(|r| r.map_err(|e| e.variant()));
            assert_eq!(got, want.map(|r| r.map_err(String::from)), "{name}");
        }
    }

    #[test]
    fn vars_table() {
        // (row name, plugin name, expected (crate, class, java_dir, bundle) or the error variant)
        type Case<'a> = (&'a str, &'a str, Result<[&'a str; 4], &'a str>);
        let cases: [Case; 9] = [
            (
                "one word",
                "maps",
                Ok(["maps", "Maps", "com/example/maps", "maps"]),
            ),
            (
                "dashes and underscores",
                "native-ui_kit",
                Ok([
                    "native_ui_kit",
                    "NativeUiKit",
                    "com/example/native_ui_kit",
                    "nativeuikit",
                ]),
            ),
            ("Parallax's prefix", "parallax-maps", Err("PluginName")),
            ("upper case", "Maps", Err("PluginName")),
            ("leading digit", "2d", Err("PluginName")),
            ("empty", "", Err("PluginName")),
            ("a Java keyword", "new", Err("PluginName")),
            ("a Swift keyword", "func", Err("PluginName")),
            (
                "a keyword inside a name is fine",
                "new-maps",
                Ok(["new_maps", "NewMaps", "com/example/new_maps", "newmaps"]),
            ),
        ];
        for (row, name, want) in cases {
            let got = vars(name, true)
                .map(|vars| {
                    ["crate", "class", "java_dir", "bundle"].map(|key| {
                        vars.iter()
                            .find(|(k, _)| *k == key)
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default()
                    })
                })
                .map_err(|e| e.variant());
            let want = want.map(|w| w.map(String::from)).map_err(String::from);
            assert_eq!(got, want, "{row}");
        }
    }

    /// Every file is filled, the manifest's native code parses as plugin metadata, and the toolchain is the workspace's.
    #[test]
    fn plugin_files_are_filled() {
        let files = files(Kind::Plugin, "native-ui").expect("a good name");
        for (path, text) in &files {
            assert!(!path.contains("{{"), "{path}");
            // GitHub's `${{ … }}` expressions are the workflow's own.
            let ours = text.replace("${{", "");
            assert!(!ours.contains("{{"), "{path} keeps a placeholder");
        }
        let text = |path: &str| {
            files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.as_str())
                .unwrap_or_default()
        };
        assert!(
            text("android/java/com/example/native_ui/NativeUi.java")
                .contains("public final class NativeUi")
        );
        assert!(text("ios/NativeUi.swift").contains("@_cdecl(\"native_ui_greeting\")"));
        let manifest: toml::Table = toml::from_str(text("Cargo.toml")).expect("Cargo.toml is TOML");
        let metadata = serde_json::to_value(&manifest["package"]["metadata"]).expect("JSON");
        let declared =
            crate::plugin::Declared::deserialize(&metadata["parallax"]).expect("plugin metadata");
        assert!(declared.android.is_some() && declared.ios.is_some());
        assert_eq!(
            manifest["dependencies"].as_table().map(|t| t.len()),
            Some(1),
            "parallax only"
        );
        let toolchain = include_str!("../../../rust-toolchain.toml");
        assert!(
            toolchain.contains(&format!("channel = \"{TOOLCHAIN}\"")),
            "TOOLCHAIN is the workspace's"
        );
        assert!(
            text("Cargo.toml").contains(&format!("parallax = \"{LINE}\"")) && !LINE.contains('{'),
            "the line is cargo-parallax's own major.minor: {LINE}"
        );
        let _: toml::Table =
            toml::from_str(text("example/Cargo.toml")).expect("example Cargo.toml is TOML");
    }

    /// examples/plugin-hello is this template rendered as `plugin-hello`, then moved into the workspace: every file
    /// the two share is the same, so a template fix that misses the pilot fails here. Rows: the files meant to
    /// differ, with why.
    #[test]
    fn plugin_hello_is_the_template() {
        const DIFFERENT: [(&str, &str); 8] = [
            (
                "Cargo.toml",
                "path dependency, the workspace's package fields and lints, no [workspace]",
            ),
            (
                "example/Cargo.toml",
                "path dependency, the workspace's package fields and lints",
            ),
            ("README.md", "the pilot's own: what it proves"),
            ("LICENSE-MIT", "the workspace's licences cover it"),
            ("LICENSE-APACHE", "the workspace's licences cover it"),
            ("rust-toolchain.toml", "the workspace's"),
            (".gitignore", "the workspace's"),
            (".github/workflows/ci.yml", "the workspace's CI builds it"),
        ];
        let pilot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin-hello");
        for (path, text) in files(Kind::Plugin, "plugin-hello").expect("a good name") {
            if DIFFERENT.iter().any(|(p, _)| *p == path) {
                continue;
            }
            // A missing file reads as empty, so it fails below with its path.
            let copy = std::fs::read_to_string(pilot.join(&path)).unwrap_or_default();
            assert_eq!(
                copy, text,
                "examples/plugin-hello/{path} differs from the template (or is missing)"
            );
        }
    }

    /// The app's files are filled, and its manifest is TOML on the facade alone.
    #[test]
    fn app_files_are_filled() {
        let files = files(Kind::App, "my-app").expect("a good name");
        for (path, text) in &files {
            assert!(!path.contains("{{") && !text.contains("{{"), "{path}");
        }
        let text = |path: &str| {
            files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.as_str())
                .unwrap_or_default()
        };
        let manifest: toml::Table = toml::from_str(text("Cargo.toml")).expect("Cargo.toml is TOML");
        assert!(
            manifest["dependencies"]
                .as_table()
                .is_some_and(|t| t.contains_key("parallax"))
        );
        assert!(text("src/main.rs").contains("my_app::launch"));
        assert!(text("parallax.toml").contains("id = \"com.example.myapp\""));
    }

    /// `cargo package` drops every directory under templates/ that holds a `Cargo.toml` (a nested package), so the
    /// published crate would not build: manifests there are `Cargo.toml.tmpl`.
    #[test]
    fn templates_hold_no_cargo_toml() {
        let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("templates")];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("templates/ is readable") {
                let path = entry.expect("a directory entry").path();
                assert_ne!(
                    path.file_name(),
                    Some("Cargo.toml".as_ref()),
                    "{}",
                    path.display()
                );
                if path.is_dir() {
                    dirs.push(path);
                }
            }
        }
    }
}
