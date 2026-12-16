//! Plugins' native code (docs/plugins.md): every package the app reaches through normal dependencies, the app
//! itself included, may declare Android, iOS and macOS code in its `[package.metadata.parallax]`; `cargo parallax` reads
//! it from `cargo metadata` and merges it into the generated Gradle and Xcode projects. The pattern is Expo's
//! (expo-module.config.json, found by autolinking in every dependency), Flutter's (pubspec `flutter: plugin:
//! platforms:`) and Tauri's (a mobile plugin's `android/` and `ios/` folders), declared in Cargo's own metadata table
//! instead of a second file; ledger rows in third_party/expo, flutter and tauri PORTED.md. Decisions are pure
//! functions over plain values; `android` reads the fragment files and `link_apple` runs the compilers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::cargo::{MetaPackage, Metadata, capture, step};
use crate::error::CliError;
use crate::template::xml_escape;

const XCODE_FIX: &str = "Install Xcode from the App Store, open it once, then: sudo xcode-select -s /Applications/Xcode.app";

/// The keys that make a `[package.metadata.parallax]` table a plugin's: the name is generic, so a table with none of
/// them belongs to another tool and declares nothing (`inlays` alone declares no native code either, so it is not
/// here). To add a platform: a row, and its field in `Declared`.
const PLATFORMS: [&str; 4] = ["android", "apple", "ios", "macos"];

/// `[package.metadata.parallax]` with a `PLATFORMS` key. Unknown keys are then errors, as in parallax.toml (a
/// misspelt platform beside a real one fails; alone, it reads as another tool's table); paths are relative to the
/// crate's Cargo.toml.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Declared {
    pub android: Option<AndroidDeclared>,
    /// Built for iOS and macOS both.
    pub apple: Option<AppleDeclared>,
    /// Built for iOS only, beside `apple`.
    pub ios: Option<AppleDeclared>,
    /// Built for macOS only, beside `apple`.
    pub macos: Option<AppleDeclared>,
    /// What `cargo parallax inlays` generates (inlays.rs).
    pub inlays: Option<InlaysDeclared>,
}

/// `[package.metadata.parallax.inlays]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InlaysDeclared {
    /// The Kotlin package of the plugin's kinds.
    pub android_package: Option<String>,
}

/// `[package.metadata.parallax.android]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AndroidDeclared {
    /// Java source directory, compiled with the app's.
    pub java: Option<PathBuf>,
    /// Kotlin source directory, compiled with the Java (each sees the other) by AGP's built-in Kotlin.
    kotlin: Option<PathBuf>,
    /// Turns on Jetpack Compose for the whole app (`COMPOSE` in android.rs).
    #[serde(default)]
    compose: bool,
    /// `res/` directory, merged into the app's resources.
    resources: Option<PathBuf>,
    /// `<uses-permission>` names.
    #[serde(default)]
    permissions: Vec<String>,
    /// A file of XML placed inside `<application>`: providers, services, receivers, `<meta-data>`.
    application: Option<PathBuf>,
    /// R8 keep rules for the Java that Rust calls over JNI (release builds shrink everything else away).
    proguard: Option<PathBuf>,
    /// Maven coordinates (`group:artifact:version`) from google() or mavenCentral(), each an `implementation` line.
    /// With `compose`, `group:artifact` takes the Compose BOM's version.
    #[serde(default)]
    dependencies: Vec<String>,
    /// The `AppWidgetProvider` class cargo parallax subclasses once per `[[widgets]]` kind of the app's parallax.toml
    /// (home_screen_widgets.rs).
    app_widget_provider: Option<String>,
    /// The `TileService` class cargo parallax subclasses once per `[[controls]]` of the app's parallax.toml.
    tile_service: Option<String>,
}

/// `[package.metadata.parallax.apple]`, `.ios` and `.macos`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AppleDeclared {
    /// Directory of `.swift`, `.m` and `.mm` files, subdirectories included, compiled and linked into the app's binary.
    sources: Option<PathBuf>,
    /// System frameworks the sources need.
    #[serde(default)]
    frameworks: Vec<String>,
    /// Keys added to the app's Info.plist (usage descriptions, URL schemes).
    #[serde(default)]
    info_plist: BTreeMap<String, PlistValue>,
    /// Info.plist keys the app must set, each a reason text the OS shows when the plugin asks the person
    /// (`NSLocationWhenInUseUsageDescription`). Without one the OS ends the app when it asks; the build fails instead.
    #[serde(default)]
    requires_info_plist: Vec<String>,
    /// iOS entitlements (`aps-environment`, `com.apple.security.application-groups`), merged from every plugin and the
    /// app as `info_plist` is: lists join, other values must agree. cargo parallax signs the app with them.
    #[serde(default)]
    entitlements: BTreeMap<String, PlistValue>,
    /// Cargo feature → Swift condition: with the feature on, the plugin's Swift compiles with `-D <condition>`, so
    /// code behind `#if` (and the frameworks it links) is only in apps that ask for it.
    #[serde(default)]
    swift_conditions: BTreeMap<String, String>,
    /// iPhone extensions (a widget, a notification service), each a second program in the app's bundle built from
    /// Swift in this crate (docs/ios-extensions.md). iOS only.
    #[serde(default)]
    extensions: BTreeMap<String, ExtensionDeclared>,
    /// Extension name → Swift widget expressions added to that extension's `widget_bundle` (another plugin's): a
    /// plugin's widget is in the bundle only in apps that depend on the plugin. iOS only.
    #[serde(default)]
    extension_widgets: BTreeMap<String, Vec<String>>,
    /// The Swift sources declare App Intents (a Live Activity's buttons): their metadata goes into the app's bundle as
    /// `Metadata.appintents`, so iOS can run them with the app closed (`app_intents_metadata`). iOS only.
    #[serde(default)]
    app_intents: bool,
}

/// `[package.metadata.parallax.ios.extensions.<name>]`: one iPhone extension. `<name>` is its target's name and the
/// last part of its bundle id (`<app id>.<name>`).
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExtensionDeclared {
    /// Its row of `ios_extensions::KINDS` (`widget`, `notification-service`, `share`).
    kind: String,
    /// Directories of `.swift` files, subdirectories included, compiled into it (and only it: list a directory in
    /// `sources` too for the app to have the same code).
    sources: Vec<PathBuf>,
    /// Its `NSExtensionAttributes` (a share extension's activation rule).
    #[serde(default)]
    attributes: BTreeMap<String, PlistValue>,
    /// Other keys of its Info.plist.
    #[serde(default)]
    info_plist: BTreeMap<String, PlistValue>,
    /// Its own entitlements (an App Group it shares with the app).
    #[serde(default)]
    entitlements: BTreeMap<String, PlistValue>,
    /// A widget extension's `@main` WidgetBundle, written by cargo parallax (home_screen_widgets.rs).
    widget_bundle: Option<WidgetBundle>,
}

/// `widget_bundle = { widgets = [...], app_widget = "..." }`: the bundle lists `widgets` (Swift expressions), then one
/// generated `Widget` per `[[widgets]]` kind of the app's parallax.toml, whose body is
/// `app_widget(kind:title:description:families:).body`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WidgetBundle {
    #[serde(default)]
    pub widgets: Vec<String>,
    pub app_widget: Option<String>,
    /// The Swift type that is one `ControlWidget`'s body, per `[[controls]]` (`<name>Opening` for one that opens the
    /// app).
    pub app_control: Option<String>,
}

/// One iPhone extension, resolved: what `ios_extensions` writes into the Xcode project.
#[derive(Debug, PartialEq)]
pub struct Extension {
    pub name: String,
    /// The plugin that declared it.
    pub plugin: String,
    pub kind: &'static crate::ios_extensions::Kind,
    /// Its Swift files, sorted.
    pub files: Vec<PathBuf>,
    pub attributes: BTreeMap<String, PlistValue>,
    pub info_plist: BTreeMap<String, PlistValue>,
    pub entitlements: BTreeMap<String, PlistValue>,
    pub widget_bundle: Option<WidgetBundle>,
}

/// An Info.plist value, from its TOML form. Integer before Real, so whole numbers stay integers.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum PlistValue {
    Bool(bool),
    Integer(i64),
    Real(f64),
    String(String),
    Array(Vec<PlistValue>),
    Dict(BTreeMap<String, PlistValue>),
}

/// A package that declares native code.
#[derive(Debug, PartialEq)]
pub struct Plugin {
    pub name: String,
    pub version: String,
    /// Its Cargo.toml's directory, which declared paths are relative to.
    pub dir: PathBuf,
    /// Cargo's package id.
    id: String,
    /// The ids of every package it reaches through normal dependencies, its own included.
    reaches: BTreeSet<String>,
    /// Its cargo features turned on in this build.
    features: BTreeSet<String>,
    pub declared: Declared,
}

/// Every package `app` reaches through normal dependencies (dev and build ones are not linked into it), itself
/// included, that has a `[package.metadata.parallax]`, each after the plugins it depends on. Platform-gated
/// dependencies count on every target: a plugin's native code is declared per platform already.
pub fn plugins(metadata: &Metadata, app: &MetaPackage) -> Result<Vec<Plugin>, CliError> {
    let nodes: BTreeMap<&str, &[crate::cargo::NodeDep]> = metadata
        .resolve
        .iter()
        .flat_map(|r| &r.nodes)
        .map(|n| (n.id.as_str(), n.deps.as_slice()))
        .collect();
    let reach = |root: &str| {
        let mut reached = BTreeSet::from([root.to_string()]);
        let mut todo = vec![root.to_string()];
        while let Some(id) = todo.pop() {
            for dep in nodes.get(id.as_str()).copied().unwrap_or_default() {
                let normal = dep.dep_kinds.iter().any(|k| k.kind.is_none());
                if normal && reached.insert(dep.pkg.clone()) {
                    todo.push(dep.pkg.clone());
                }
            }
        }
        reached
    };
    let reached = reach(&app.id);
    let features: BTreeMap<&str, &[String]> = metadata
        .resolve
        .iter()
        .flat_map(|r| &r.nodes)
        .map(|n| (n.id.as_str(), n.features.as_slice()))
        .collect();
    let mut plugins = metadata
        .packages
        .iter()
        .filter(|p| reached.contains(&p.id))
        .filter_map(|p| plugin(p, &reach, &features).transpose())
        .collect::<Result<Vec<Plugin>, CliError>>()?;
    // A package reaches everything its dependencies reach and itself, so always more than any of them.
    plugins.sort_by_key(|p| p.reaches.len());
    Ok(plugins)
}

fn plugin(
    package: &MetaPackage,
    reach: &dyn Fn(&str) -> BTreeSet<String>,
    features: &BTreeMap<&str, &[String]>,
) -> Result<Option<Plugin>, CliError> {
    let Some(table) = package
        .metadata
        .get("parallax")
        .filter(|table| PLATFORMS.iter().any(|key| table.get(key).is_some()))
    else {
        return Ok(None);
    };
    let declared = Declared::deserialize(table).map_err(|e| CliError::PluginMetadata {
        plugin: package.name.clone(),
        reason: e.to_string(),
    })?;
    Ok(Some(Plugin {
        name: package.name.clone(),
        version: package.version.clone(),
        dir: package
            .manifest_path
            .parent()
            .unwrap_or(Path::new(""))
            .to_path_buf(),
        id: package.id.clone(),
        reaches: reach(&package.id),
        features: features
            .get(package.id.as_str())
            .map(|f| f.iter().cloned().collect())
            .unwrap_or_default(),
        declared,
    }))
}

impl Plugin {
    /// `declared` resolved: its kind's row and its Swift files.
    fn extension(&self, name: &str, declared: &ExtensionDeclared) -> Result<Extension, CliError> {
        let kind = crate::ios_extensions::KINDS
            .iter()
            .find(|kind| kind.name == declared.kind)
            .ok_or_else(|| CliError::PluginExtensionKind {
                plugin: self.name.clone(),
                kind: declared.kind.clone(),
            })?;
        if !crate::ios_extensions::is_target_name(name) {
            return Err(CliError::PluginExtensionName {
                plugin: self.name.clone(),
                name: name.to_string(),
            });
        }
        let mut found = Vec::new();
        for dir in &declared.sources {
            source_files(&self.path("ios.extensions.sources", dir)?, &mut found)?;
        }
        let mut files: Vec<PathBuf> = found
            .into_iter()
            .filter(|(language, _)| *language == Language::Swift)
            .map(|(_, file)| file)
            .collect();
        files.sort();
        Ok(Extension {
            name: name.to_string(),
            plugin: self.name.clone(),
            kind,
            files,
            attributes: declared.attributes.clone(),
            info_plist: declared.info_plist.clone(),
            entitlements: declared.entitlements.clone(),
            widget_bundle: declared.widget_bundle.clone(),
        })
    }

    /// `relative` under the plugin's directory, which must exist: a typo fails here, not deep in Gradle or Xcode.
    fn path(&self, key: &'static str, relative: &Path) -> Result<PathBuf, CliError> {
        let path = self.dir.join(relative);
        match path.exists() {
            true => Ok(path),
            false => Err(CliError::PluginPathMissing {
                plugin: self.name.clone(),
                key,
                path,
            }),
        }
    }
}

/// Every plugin's Android part, merged for the Gradle project.
#[derive(Debug, Default, PartialEq)]
pub struct Android {
    pub java: Vec<PathBuf>,
    pub kotlin: Vec<PathBuf>,
    pub resources: Vec<PathBuf>,
    /// Whether some plugin asks for Compose.
    pub compose: bool,
    /// Sorted, each once.
    pub permissions: BTreeSet<String>,
    /// The `<application>` fragments, each after a comment naming its plugin.
    pub application: String,
    pub proguard: Vec<PathBuf>,
    /// Maven coordinates, sorted, each once.
    pub dependencies: BTreeSet<String>,
    /// The first plugin's `app_widget_provider`.
    pub app_widget_provider: Option<String>,
    /// The first plugin's `tile_service`.
    pub tile_service: Option<String>,
}

pub fn android(plugins: &[Plugin]) -> Result<Android, CliError> {
    let mut merged = Android::default();
    for plugin in plugins {
        let Some(part) = &plugin.declared.android else {
            continue;
        };
        if let Some(java) = &part.java {
            merged.java.push(plugin.path("android.java", java)?);
        }
        if let Some(kotlin) = &part.kotlin {
            merged.kotlin.push(plugin.path("android.kotlin", kotlin)?);
        }
        if let Some(res) = &part.resources {
            merged
                .resources
                .push(plugin.path("android.resources", res)?);
        }
        merged.compose |= part.compose;
        for permission in &part.permissions {
            // Android grants a name it doesn't know to nobody, and says nothing.
            if !permission.contains('.') {
                return Err(CliError::PluginMetadata {
                    plugin: plugin.name.clone(),
                    reason: format!(
                        "android.permissions: `{permission}` is not a full name (`android.permission.{permission}`)"
                    ),
                });
            }
            merged.permissions.insert(permission.clone());
        }
        for coordinate in &part.dependencies {
            // group:artifact:version[:classifier][@type], nothing that could break out of the Groovy string. Only the
            // Compose BOM supplies a missing version.
            let least = if part.compose { 2 } else { 3 };
            let parts = coordinate.split(':').count();
            let safe = coordinate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-:@+".contains(c));
            if !(least..=4).contains(&parts) || !safe {
                return Err(CliError::PluginMetadata {
                    plugin: plugin.name.clone(),
                    reason: format!(
                        "android.dependencies: `{coordinate}` is not group:artifact:version"
                    ),
                });
            }
            merged.dependencies.insert(coordinate.clone());
        }
        if let Some(file) = &part.application {
            let path = plugin.path("android.application", file)?;
            let text = String::from_utf8_lossy(&crate::template::read(&path)?).into_owned();
            merged.application += &format!(
                "        <!-- {} -->\n{}\n",
                xml_comment(&format!("{}: {}", plugin.name, file.to_string_lossy())),
                text.trim_end()
            );
        }
        if merged.app_widget_provider.is_none() {
            merged.app_widget_provider = part.app_widget_provider.clone();
        }
        if merged.tile_service.is_none() {
            merged.tile_service = part.tile_service.clone();
        }
        if let Some(rules) = &part.proguard {
            merged
                .proguard
                .push(plugin.path("android.proguard", rules)?);
        }
    }
    Ok(merged)
}

/// `text` made safe inside an XML comment, which may not hold `--`: a space goes between two hyphens.
fn xml_comment(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '-' && safe.ends_with('-') {
            safe.push(' ');
        }
        safe.push(c);
    }
    safe
}

/// A source language of Apple plugin code: what compiles it into one object file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Language {
    /// All of a plugin's Swift files are one module, one object (`-wmo`).
    Swift,
    /// A clang language: one object per file.
    Clang(&'static ClangLanguage),
}

/// How clang compiles one C-family language, and what the app's link then needs.
#[derive(Debug, PartialEq)]
struct ClangLanguage {
    /// `clang` or `clang++`.
    driver: &'static str,
    /// Flags after the shared ones (`-c -fobjc-arc -fmodules -O2`).
    flags: &'static [&'static str],
    /// Libraries the app's link needs once a file of this language is in it.
    libraries: &'static [&'static str],
}

const OBJC: ClangLanguage = ClangLanguage {
    driver: "clang",
    flags: &[],
    libraries: &[],
};

/// Objective-C++ (React Native's `.mm` modules): C++ modules on, C++20 as React Native builds, libc++ linked.
const OBJCXX: ClangLanguage = ClangLanguage {
    driver: "clang++",
    flags: &["-fcxx-modules", "-std=c++20"],
    libraries: &["-lc++"],
};

/// How swiftc compiles a plugin's module into one object and the `.swiftmodule` plugins that depend on it import.
/// SwiftUI, its macros and `@objc` need nothing more. To add a flag: a row.
const SWIFT_FLAGS: [&str; 5] = [
    "-parse-as-library",
    "-wmo",
    "-O",
    "-emit-object",
    "-emit-module",
];

/// File extension → language. To add a language: a row (a clang one is a `ClangLanguage` const; another compiler
/// needs a `Language` variant and its arm in `compile_steps`, whose `match` has no wildcard).
const LANGUAGES: [(&str, Language); 3] = [
    ("swift", Language::Swift),
    ("m", Language::Clang(&OBJC)),
    ("mm", Language::Clang(&OBJCXX)),
];

/// An Apple OS, as plugins' native code sees it.
pub struct AppleOs {
    /// The tables it builds, each with the key errors name its `sources` by.
    tables: &'static [(&'static str, DeclaredTable)],
    /// Where the bundle's embedded dylibs are, for the binary's rpath.
    frameworks: &'static str,
}

type DeclaredTable = fn(&Declared) -> Option<&AppleDeclared>;

pub const IOS: AppleOs = AppleOs {
    tables: &[
        ("apple.sources", |d| d.apple.as_ref()),
        ("ios.sources", |d| d.ios.as_ref()),
    ],
    frameworks: "@executable_path/Frameworks",
};

pub const MACOS: AppleOs = AppleOs {
    tables: &[
        ("apple.sources", |d| d.apple.as_ref()),
        ("macos.sources", |d| d.macos.as_ref()),
    ],
    frameworks: "@executable_path/../Frameworks",
};

/// One plugin's sources for an Apple OS.
#[derive(Debug, PartialEq)]
pub struct Sources {
    /// Swift module name: the package name, `-` as `_`.
    module: String,
    /// The modules its Swift may import: those of the plugins it depends on.
    imports: Vec<String>,
    /// Sorted by path.
    files: Vec<(Language, PathBuf)>,
    /// Swift `-D` conditions of its turned-on features (`swift_conditions`).
    conditions: Vec<String>,
    /// Its Swift declares App Intents (`AppleDeclared::app_intents`).
    app_intents: bool,
}

impl Sources {
    fn has_swift(&self) -> bool {
        self.files.iter().any(|(l, _)| *l == Language::Swift)
    }
}

/// Every plugin's part for one Apple OS, merged.
#[derive(Debug, Default, PartialEq)]
pub struct Apple {
    /// Each after the ones it imports.
    sources: Vec<Sources>,
    frameworks: BTreeSet<String>,
    /// Key → (plugin that set it, value).
    info_plist: BTreeMap<String, (String, PlistValue)>,
    /// iOS entitlements, the same way.
    entitlements: BTreeMap<String, (String, PlistValue)>,
    /// iPhone extensions, in plugin order.
    pub extensions: Vec<Extension>,
}

impl Apple {
    /// Whether some plugin sets Info.plist `key`.
    pub fn has_plist_key(&self, key: &str) -> bool {
        self.info_plist.contains_key(key)
    }

    /// Sets an Info.plist key for the app itself (`parallax.toml`'s file types), after the plugins'.
    pub fn set_info_plist(&mut self, key: &str, value: PlistValue) {
        self.info_plist
            .insert(key.to_string(), ("parallax.toml".into(), value));
    }

    /// Whether the app needs the Swift runtime.
    pub fn has_swift(&self) -> bool {
        self.sources.iter().any(Sources::has_swift)
    }
}

/// Merges every plugin's part for `os`. `taken`: keys cargo parallax's own Info.plist sets, which no plugin may set.
/// A key set twice must have one value, except lists (`UIBackgroundModes`), which join: the first's items, then each
/// new one. A key a plugin requires must be set by some plugin or the app.
pub fn apple(
    plugins: &[Plugin],
    os: &AppleOs,
    taken: &BTreeSet<String>,
) -> Result<Apple, CliError> {
    let mut merged = Apple::default();
    // Package id and module of the plugins with Swift so far; `plugins` is in dependency order.
    let mut modules: Vec<(&str, String)> = Vec::new();
    // (plugin, key) for every key a plugin requires, checked once all are merged.
    let mut required: Vec<(&str, &str)> = Vec::new();
    // (plugin, extension, widgets) of every `extension_widgets` row, added once all extensions are known.
    let mut extra_widgets: Vec<(&str, &str, &[String])> = Vec::new();
    for plugin in plugins {
        let mut files = Vec::new();
        let mut conditions = Vec::new();
        let mut app_intents = false;
        for (sources_key, table) in os.tables {
            let Some(part) = table(&plugin.declared) else {
                continue;
            };
            if let Some(dir) = &part.sources {
                source_files(&plugin.path(sources_key, dir)?, &mut files)?;
            }
            merged.frameworks.extend(part.frameworks.iter().cloned());
            app_intents |= part.app_intents;
            required.extend(
                part.requires_info_plist
                    .iter()
                    .map(|key| (plugin.name.as_str(), key.as_str())),
            );
            for (key, value) in &part.info_plist {
                if taken.contains(key) {
                    return Err(CliError::PluginPlistKeyTaken {
                        plugin: plugin.name.clone(),
                        key: key.clone(),
                    });
                }
                merge_plist(&mut merged.info_plist, &plugin.name, key, value)?;
            }
            for (key, value) in &part.entitlements {
                merge_plist(&mut merged.entitlements, &plugin.name, key, value)?;
            }
            for (name, declared) in &part.extensions {
                let extension = plugin.extension(name, declared)?;
                if let Some(first) = merged.extensions.iter().find(|e| e.name == *name) {
                    return Err(CliError::PluginExtensionClash {
                        name: name.clone(),
                        first: first.plugin.clone(),
                        second: plugin.name.clone(),
                    });
                }
                merged.extensions.push(extension);
            }
            extra_widgets.extend(
                part.extension_widgets.iter().map(|(name, widgets)| {
                    (plugin.name.as_str(), name.as_str(), widgets.as_slice())
                }),
            );
            conditions.extend(
                part.swift_conditions
                    .iter()
                    .filter(|(feature, _)| plugin.features.contains(*feature))
                    .map(|(_, condition)| condition.clone()),
            );
        }
        if files.is_empty() {
            continue;
        }
        files.sort_by(|a, b| a.1.cmp(&b.1));
        let sources = Sources {
            module: plugin.name.replace('-', "_"),
            imports: modules
                .iter()
                .filter(|(id, _)| plugin.reaches.contains(*id))
                .map(|(_, module)| module.clone())
                .collect(),
            files,
            conditions,
            app_intents,
        };
        if sources.has_swift() {
            modules.push((&plugin.id, sources.module.clone()));
        }
        merged.sources.push(sources);
    }
    for (plugin, name, widgets) in extra_widgets {
        let bundle = merged
            .extensions
            .iter_mut()
            .find(|extension| extension.name == name)
            .and_then(|extension| extension.widget_bundle.as_mut())
            .ok_or_else(|| CliError::PluginExtensionWidgetsUnknown {
                plugin: plugin.to_string(),
                name: name.to_string(),
            })?;
        bundle.widgets.extend(widgets.iter().cloned());
    }
    if let Some((plugin, key)) = required
        .into_iter()
        .find(|(_, key)| !merged.info_plist.contains_key(*key))
    {
        return Err(CliError::PluginPlistKeyMissing {
            plugin: plugin.to_string(),
            key: key.to_string(),
        });
    }
    Ok(merged)
}

/// Sets `key` to `plugin`'s `value` in `merged`: lists join (the first's items, then each new one), other values must
/// agree.
fn merge_plist(
    merged: &mut BTreeMap<String, (String, PlistValue)>,
    plugin: &str,
    key: &str,
    value: &PlistValue,
) -> Result<(), CliError> {
    let (first, existing) = merged
        .entry(key.to_string())
        .or_insert_with(|| (plugin.to_string(), value.clone()));
    match (existing, value) {
        (PlistValue::Array(items), PlistValue::Array(more)) => {
            for item in more {
                if !items.contains(item) {
                    items.push(item.clone());
                }
            }
            Ok(())
        }
        (existing, value) if existing == value => Ok(()),
        _ => Err(CliError::PluginPlistConflict {
            key: key.to_string(),
            first: first.clone(),
            second: plugin.to_string(),
        }),
    }
}

/// Every file under `dir`, subdirectories included, in one of `LANGUAGES`.
fn source_files(dir: &Path, files: &mut Vec<(Language, PathBuf)>) -> Result<(), CliError> {
    let io = |source| CliError::Io {
        path: dir.to_path_buf(),
        source,
    };
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.is_dir() {
            source_files(&path, files)?;
            continue;
        }
        let extension = path.extension().and_then(|e| e.to_str());
        if let Some((_, language)) = LANGUAGES.iter().find(|(e, _)| Some(*e) == extension) {
            files.push((*language, path));
        }
    }
    Ok(())
}

/// Every `<key>` in an Info.plist's text, nested ones included (a plugin naming one of those is refused too, which
/// is harmless).
pub fn plist_keys(plist: &str) -> BTreeSet<String> {
    plist
        .split("<key>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</key>").map(|(key, _)| key.to_string()))
        .collect()
}

/// The plugins' Info.plist entries, as lines of the top-level `<dict>`.
pub fn plist_entries(apple: &Apple) -> String {
    dict_entries(&apple.info_plist)
}

/// The app's iOS entitlements file, merged from the plugins and the app (`entitlements`); `None` without any, so the
/// app is signed as before.
pub fn entitlements_plist(apple: &Apple) -> Option<String> {
    (!apple.entitlements.is_empty()).then(|| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<!-- Generated by cargo-parallax from the plugins' and the app's entitlements. Rewritten every run. -->\n<plist version=\"1.0\">\n<dict>\n{}</dict>\n</plist>\n",
            dict_entries(&apple.entitlements)
        )
    })
}

/// A merged table's entries, as lines of a `<dict>`.
fn dict_entries(entries: &BTreeMap<String, (String, PlistValue)>) -> String {
    entries
        .iter()
        .map(|(key, (_, value))| {
            format!(
                "\t<key>{}</key>\n\t{}\n",
                xml_escape(key),
                plist_value(value)
            )
        })
        .collect()
}

pub fn plist_value(value: &PlistValue) -> String {
    match value {
        PlistValue::Bool(true) => "<true/>".into(),
        PlistValue::Bool(false) => "<false/>".into(),
        PlistValue::Integer(n) => format!("<integer>{n}</integer>"),
        PlistValue::Real(x) => format!("<real>{x}</real>"),
        PlistValue::String(s) => format!("<string>{}</string>", xml_escape(s)),
        PlistValue::Array(items) => format!(
            "<array>{}</array>",
            items.iter().map(plist_value).collect::<String>()
        ),
        PlistValue::Dict(entries) => format!(
            "<dict>{}</dict>",
            entries
                .iter()
                .map(|(k, v)| format!("<key>{}</key>{}", xml_escape(k), plist_value(v)))
                .collect::<String>()
        ),
    }
}

/// `xcrun` arguments compiling one plugin's sources into objects under `out/<module>/`, and each object. `stamp` (a
/// hash of the sources' contents, `link_apple`) is in every object's name: cargo relinks the app only when its link
/// arguments change, so new sources must mean new names. A clang object's name has its file's number too, as two
/// directories may hold files of one name.
fn compile_steps(
    sources: &Sources,
    sdk: &str,
    target: &str,
    out: &Path,
    stamp: u64,
) -> Vec<(Vec<String>, PathBuf)> {
    let xcrun = |tool: &str| -> Vec<String> { vec!["--sdk".into(), sdk.into(), tool.into()] };
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let module = &sources.module;
    let dir = out.join(module);
    let mut steps = Vec::new();
    for (_, language) in LANGUAGES {
        let files: Vec<&PathBuf> = sources
            .files
            .iter()
            .filter(|(l, _)| *l == language)
            .map(|(_, file)| file)
            .collect();
        if files.is_empty() {
            continue;
        }
        match language {
            Language::Swift => {
                let object = dir.join(format!("{stamp:016x}.swift.o"));
                let mut args = xcrun("swiftc");
                args.extend(SWIFT_FLAGS.map(String::from));
                args.extend(["-module-name", module, "-target", target].map(String::from));
                args.extend([
                    "-emit-module-path".into(),
                    path(&dir.join(format!("{module}.swiftmodule"))),
                ]);
                for import in &sources.imports {
                    args.extend(["-I".into(), path(&out.join(import))]);
                }
                for condition in &sources.conditions {
                    args.extend(["-D".into(), condition.clone()]);
                }
                if sources.app_intents {
                    // The intents' constant values, which `app_intents_metadata` reads (rules_apple's flags).
                    args.extend([
                        "-emit-const-values-path".into(),
                        path(&dir.join(format!("{module}.swiftconstvalues"))),
                        "-Xfrontend".into(),
                        "-const-gather-protocols-file".into(),
                        "-Xfrontend".into(),
                        path(&out.join(INTENTS_PROTOCOLS_FILE)),
                    ]);
                }
                args.extend(["-o".into(), path(&object)]);
                args.extend(files.iter().map(|f| path(f)));
                steps.push((args, object));
            }
            Language::Clang(clang) => {
                for (number, file) in files.iter().enumerate() {
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    let object = dir.join(format!("{stamp:016x}.{number}.{name}.o"));
                    let mut args = xcrun(clang.driver);
                    args.extend(["-c", "-fobjc-arc", "-fmodules", "-O2"].map(String::from));
                    args.extend(clang.flags.iter().map(|flag| flag.to_string()));
                    args.extend(["-target", target, "-o"].map(String::from));
                    args.extend([path(&object), path(file)]);
                    steps.push((args, object));
                }
            }
        }
    }
    steps
}

/// A hash of every plugin source's path and contents and of the clang target: what the objects are built from.
/// std's SipHash with its fixed keys, so the same inputs give the same stamp on every run of one cargo-parallax.
fn stamp(apple: &Apple, target: &str) -> Result<u64, CliError> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    target.hash(&mut hasher);
    for sources in &apple.sources {
        sources.conditions.hash(&mut hasher);
    }
    for (_, file) in apple.sources.iter().flat_map(|s| &s.files) {
        file.hash(&mut hasher);
        crate::template::read(file)?.hash(&mut hasher);
    }
    Ok(hasher.finish())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetInfo {
    paths: TargetPaths,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetPaths {
    runtime_library_paths: Vec<String>,
}

/// The linker arguments of the Swift runtime: where its libraries are for a target, from `swiftc -print-target-info`
/// (swift-rs's build script reads the same key), so Swift objects' autolinked `-lswiftCore` and friends resolve, and
/// Xcode's two rpaths, for the back-deployed ones (`libswiftCompatibilitySpan`): the OS's own copy first, else the
/// one embedded in the bundle's `frameworks`.
fn swift_runtime_args(target_info: &[u8], frameworks: &str) -> Result<Vec<String>, CliError> {
    let info: TargetInfo =
        serde_json::from_slice(target_info).map_err(|e| CliError::ToolOutput {
            tool: "swiftc -print-target-info",
            reason: e.to_string(),
        })?;
    let search = info.paths.runtime_library_paths;
    Ok(search
        .iter()
        .map(|p| format!("-L{p}"))
        .chain(["/usr/lib/swift", frameworks].map(|p| format!("-Wl,-rpath,{p}")))
        .collect())
}

/// The linker arguments that put the objects, the Swift runtime (`swift`), the clang languages' libraries (each once)
/// and the frameworks into the app. Objects are linked whole and their Objective-C class lists are never dead-stripped,
/// so a class only looked up by name at run time stays.
fn link_args(apple: &Apple, objects: &[PathBuf], swift: &[String]) -> Vec<String> {
    let objects = objects.iter().map(|o| o.to_string_lossy().into_owned());
    let libraries: BTreeSet<String> = apple
        .sources
        .iter()
        .flat_map(|s| &s.files)
        .flat_map(|(language, _)| match language {
            Language::Swift => &[][..],
            Language::Clang(clang) => clang.libraries,
        })
        .map(|library| library.to_string())
        .collect();
    let frameworks = apple
        .frameworks
        .iter()
        .flat_map(|f| ["-framework".to_string(), f.clone()]);
    objects
        .chain(swift.iter().cloned())
        .chain(libraries)
        .chain(frameworks)
        .collect()
}

/// Compiles every plugin's sources for `os` and the clang `target` (`arm64-apple-ios17.0-simulator`, ios.rs) into
/// `out`, emptied first, and returns the linker arguments for the app's binary (none without plugin code, so the
/// build stays a plain `cargo build`).
pub fn link_apple(
    apple: &Apple,
    os: &AppleOs,
    sdk: &str,
    target: &str,
    out: &Path,
) -> Result<Vec<String>, CliError> {
    if apple.sources.is_empty() && apple.frameworks.is_empty() {
        return Ok(Vec::new());
    }
    let stamp = stamp(apple, target)?;
    crate::template::clear(out)?;
    if apple.sources.iter().any(|s| s.app_intents) {
        std::fs::create_dir_all(out).map_err(|source| CliError::Io {
            path: out.to_path_buf(),
            source,
        })?;
        let protocols = out.join(INTENTS_PROTOCOLS_FILE);
        std::fs::write(&protocols, INTENTS_PROTOCOLS).map_err(|source| CliError::Io {
            path: protocols,
            source,
        })?;
    }
    let mut objects = Vec::new();
    for sources in &apple.sources {
        let dir = out.join(&sources.module);
        std::fs::create_dir_all(&dir).map_err(|source| CliError::Io { path: dir, source })?;
        for (args, object) in compile_steps(sources, sdk, target, out, stamp) {
            step(
                Command::new("xcrun").args(&args),
                "plugin compile",
                XCODE_FIX,
                format!(
                    "A plugin's Apple source failed to compile: {}",
                    sources.module
                ),
            )?;
            objects.push(object);
        }
    }
    let swift = match apple.has_swift() {
        true => swift_runtime_args(
            &capture(
                Command::new("xcrun").args([
                    "--sdk",
                    sdk,
                    "swiftc",
                    "-target",
                    target,
                    "-print-target-info",
                ]),
                "swiftc -print-target-info",
                XCODE_FIX,
            )?,
            os.frameworks,
        )?,
        false => Vec::new(),
    };
    Ok(link_args(apple, &objects, &swift))
}

/// The protocols whose conformances swiftc records constant values of, for the App Intents metadata processor: the
/// list Xcode passes (copied from Prism's prism-apple-build, MIT OR Apache-2.0, third_party/prism/PORTED.md).
const INTENTS_PROTOCOLS: &str = r#"["AppIntent","EntityQuery","AppEntity","TransientEntity","AppEnum","AppShortcutProviding","AppShortcutsProvider","AnyResolverProviding","AppIntentsPackage","DynamicOptionsProvider","_IntentValueRepresentable","_AssistantIntentsProvider","_GenerativeFunctionExtractable","IntentValueQuery","Resolver"]"#;
const INTENTS_PROTOCOLS_FILE: &str = "app-intents-protocols.json";

/// Writes `Metadata.appintents` into `into` (removing an earlier one first) from the plugins' App Intents
/// (`app_intents`), compiled by `link_apple` into `out` for the clang `target`, so iOS finds a button's intent in the
/// app with the app closed. The first such plugin is the bundle's module; any others are extracted on their own and
/// listed as static modules, as rules_apple does for static Swift libraries (`resource_actions/app_intents.bzl`, Apache-2.0).
/// Nothing without one.
pub fn app_intents_metadata(
    apple: &Apple,
    sdk: &str,
    target: &str,
    min_os: &str,
    bundle_id: &str,
    out: &Path,
    into: &Path,
) -> Result<(), CliError> {
    crate::template::clear(&into.join("Metadata.appintents"))?;
    let modules: Vec<&Sources> = apple
        .sources
        .iter()
        .filter(|s| s.app_intents && s.has_swift())
        .collect();
    let Some((main, statics)) = modules.split_first() else {
        return Ok(());
    };
    let text = |cmd: &mut Command, what: &'static str| -> Result<String, CliError> {
        Ok(String::from_utf8_lossy(&capture(cmd, what, XCODE_FIX)?)
            .trim()
            .to_string())
    };
    let sdk_root = text(
        Command::new("xcrun").args(["--sdk", sdk, "--show-sdk-path"]),
        "xcrun --show-sdk-path",
    )?;
    let swiftc = PathBuf::from(text(
        Command::new("xcrun").args(["--find", "swiftc"]),
        "xcrun --find swiftc",
    )?);
    // …/XcodeDefault.xctoolchain/usr/bin/swiftc → the toolchain.
    let toolchain = swiftc
        .ancestors()
        .nth(3)
        .unwrap_or(Path::new("/"))
        .to_path_buf();
    let version = text(
        Command::new("xcrun").args(["xcodebuild", "-version"]),
        "xcodebuild -version",
    )?;
    let build = version
        .lines()
        .find_map(|line| line.strip_prefix("Build version "))
        .unwrap_or_default()
        .to_string();
    let write = |path: PathBuf, lines: Vec<PathBuf>| -> Result<PathBuf, CliError> {
        let text: String = lines.iter().map(|l| format!("{}\n", l.display())).collect();
        std::fs::write(&path, text).map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    };
    // One processor run: `sources`' module into `output`, with `extra` arguments.
    let process = |sources: &Sources, output: &Path, extra: &[String]| -> Result<(), CliError> {
        let dir = out.join(&sources.module);
        let swift = sources
            .files
            .iter()
            .filter(|(l, _)| *l == Language::Swift)
            .map(|(_, f)| f.clone())
            .collect();
        let source_list = write(dir.join("app-intents-sources.txt"), swift)?;
        let values = dir.join(format!("{}.swiftconstvalues", sources.module));
        let values_list = write(dir.join("app-intents-constvalues.txt"), vec![values])?;
        std::fs::create_dir_all(output).map_err(|source| CliError::Io {
            path: output.to_path_buf(),
            source,
        })?;
        step(
            Command::new("xcrun")
                .arg("appintentsmetadataprocessor")
                .args(["--output".as_ref(), output.as_os_str()])
                .args(["--toolchain-dir".as_ref(), toolchain.as_os_str()])
                .args([
                    "--module-name",
                    &sources.module,
                    "--sdk-root",
                    &sdk_root,
                    "--xcode-version",
                    &build,
                ])
                .args([
                    "--platform-family",
                    "iOS",
                    "--deployment-target",
                    min_os,
                    "--target-triple",
                    target,
                ])
                // Not read with --compile-time-extraction, but required (rules_apple's FB347041279).
                .args([
                    "--binary-file",
                    "/parallax/fakepath",
                    "--bundle-identifier",
                    bundle_id,
                ])
                .args(["--source-file-list".as_ref(), source_list.as_os_str()])
                .args(["--swift-const-vals-list".as_ref(), values_list.as_os_str()])
                .args([
                    "--compile-time-extraction",
                    "--deployment-aware-processing",
                    "--no-app-shortcuts-localization",
                ])
                .args(extra),
            "appintentsmetadataprocessor",
            XCODE_FIX,
            format!(
                "A plugin's App Intents could not be read: {}",
                sources.module
            ),
        )
    };
    let mut extracted = Vec::new();
    for sources in statics {
        let output = out.join(&sources.module).join("app-intents");
        process(sources, &output, &[])?;
        extracted.push(
            output
                .join("Metadata.appintents")
                .join("extract.actionsdata"),
        );
    }
    let extra = match extracted.is_empty() {
        true => Vec::new(),
        false => {
            let list = write(out.join("app-intents-static.txt"), extracted)?;
            vec![
                "--static-metadata-file-list".into(),
                list.to_string_lossy().into_owned(),
            ]
        }
    };
    process(main, into, &extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cargo::{DepKind, NodeDep, Resolve, ResolveNode};

    fn package(name: &str, metadata: serde_json::Value) -> MetaPackage {
        MetaPackage {
            name: name.into(),
            version: "0.1.0".into(),
            description: None,
            id: format!("{name}-id"),
            manifest_path: format!("/{name}/Cargo.toml").into(),
            targets: Vec::new(),
            metadata,
        }
    }

    fn dep(to: &str, kinds: &[Option<&str>]) -> NodeDep {
        NodeDep {
            pkg: format!("{to}-id"),
            dep_kinds: kinds
                .iter()
                .map(|k| DepKind {
                    kind: k.map(String::from),
                })
                .collect(),
        }
    }

    #[test]
    fn plugins_reached_table() {
        let native = serde_json::json!({ "parallax": { "android": { "permissions": ["P"] } } });
        let packages = ["app", "lib", "deep", "dev", "build", "other", "plain"]
            .map(|n| match n {
                "plain" => package(n, serde_json::json!({ "docs.rs": {} })),
                _ => package(n, native.clone()),
            })
            .into();
        let nodes = vec![
            ResolveNode {
                id: "app-id".into(),
                deps: vec![
                    dep("lib", &[None]),
                    dep("dev", &[Some("dev")]),
                    dep("build", &[Some("build")]),
                    dep("plain", &[None]),
                ],
                features: Vec::new(),
            },
            ResolveNode {
                id: "lib-id".into(),
                deps: vec![dep("deep", &[Some("dev"), None])],
                features: Vec::new(),
            },
            ResolveNode {
                id: "other-id".into(),
                deps: vec![dep("lib", &[None])],
                features: Vec::new(),
            },
        ];
        let metadata = Metadata {
            packages,
            target_directory: "/t".into(),
            resolve: Some(Resolve { nodes }),
        };
        // (row name, app, expected plugins)
        let cases: [(&str, &str, &[&str]); 3] = [
            (
                "normal deps, transitively and the app itself, dependencies first; no dev, build or undeclared",
                "app",
                &["deep", "lib", "app"],
            ),
            (
                "another workspace member's deps are not the app's",
                "lib",
                &["deep", "lib"],
            ),
            ("a package nothing reaches from", "deep", &["deep"]),
        ];
        for (name, app, want) in cases {
            let app = package(app, serde_json::Value::Null);
            let got: Vec<String> = plugins(&metadata, &app)
                .expect("declared metadata parses")
                .into_iter()
                .map(|p| p.name)
                .collect();
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn declared_table() {
        // (row name, [package.metadata] as JSON, expected: Ok(declares android, declares ios) or the error variant)
        type Case<'a> = (
            &'a str,
            serde_json::Value,
            Result<Option<(bool, bool)>, &'a str>,
        );
        let cases: [Case; 9] = [
            ("no metadata", serde_json::Value::Null, Ok(None)),
            (
                "other tools only",
                serde_json::json!({ "docs.rs": { "all-features": true } }),
                Ok(None),
            ),
            (
                "both platforms",
                serde_json::json!({ "parallax": {
                    "android": { "java": "android/java", "permissions": ["android.permission.VIBRATE"] },
                    "ios": { "sources": "ios", "frameworks": ["UIKit"], "info_plist": { "A": "b", "N": 1, "L": [true] } }
                } }),
                Ok(Some((true, true))),
            ),
            (
                "one platform, empty",
                serde_json::json!({ "parallax": { "ios": {} } }),
                Ok(Some((false, true))),
            ),
            (
                "empty table is no plugin",
                serde_json::json!({ "parallax": {} }),
                Ok(None),
            ),
            (
                "another tool's parallax table is no plugin",
                serde_json::json!({ "parallax": { "speed": 0.5, "layers": ["sky"] } }),
                Ok(None),
            ),
            (
                "generated inlays alone are no native code",
                serde_json::json!({ "parallax": { "inlays": { "android_package": "a.b" } } }),
                Ok(None),
            ),
            (
                "unknown key",
                serde_json::json!({ "parallax": { "android": { "jav": "x" } } }),
                Err("PluginMetadata"),
            ),
            (
                "unknown platform beside ours",
                serde_json::json!({ "parallax": { "android": {}, "symbian": {} } }),
                Err("PluginMetadata"),
            ),
        ];
        for (name, metadata, want) in cases {
            let got = plugin(
                &package("p", metadata),
                &|_| BTreeSet::new(),
                &BTreeMap::new(),
            )
            .map(|p| p.map(|p| (p.declared.android.is_some(), p.declared.ios.is_some())))
            .map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    /// A plugin rooted at this crate's directory, so declared paths name real files.
    fn here(name: &str, declared: serde_json::Value) -> Plugin {
        Plugin {
            name: name.into(),
            version: "0.1.0".into(),
            dir: env!("CARGO_MANIFEST_DIR").into(),
            id: name.into(),
            reaches: BTreeSet::new(),
            features: BTreeSet::new(),
            declared: Declared::deserialize(&declared).expect("test metadata parses"),
        }
    }

    #[test]
    fn android_merge_table() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let a = here(
            "a",
            serde_json::json!({ "android": {
                "java": "src", "kotlin": "templates", "permissions": ["org.example.Z", "android.permission.A"], "proguard": "templates/android/proguard-rules.pro",
                "dependencies": ["org.example:z:1.0", "org.example:a:2.0"]
            } }),
        );
        let b = here(
            "b",
            serde_json::json!({ "android": {
                "permissions": ["android.permission.A"], "application": "templates/android/settings.gradle",
                "resources": "templates/library", "compose": true,
                "dependencies": ["org.example:a:2.0", "org.example:versioned-by-the-bom"]
            } }),
        );
        let ios_only = here("c", serde_json::json!({ "ios": {} }));
        let merged = android(&[a, b, ios_only]).expect("paths exist");
        assert_eq!(merged.java, [dir.join("src")]);
        assert_eq!(merged.kotlin, [dir.join("templates")]);
        assert_eq!(merged.resources, [dir.join("templates/library")]);
        assert!(merged.compose, "one plugin's is the app's");
        assert_eq!(
            merged.permissions,
            BTreeSet::from(["android.permission.A".into(), "org.example.Z".into()]),
            "sorted, each once"
        );
        assert_eq!(
            merged.dependencies,
            BTreeSet::from([
                "org.example:a:2.0".into(),
                "org.example:versioned-by-the-bom".into(),
                "org.example:z:1.0".into()
            ]),
            "sorted, each once"
        );
        // (row name, key, its one value): each refused
        let bad = [
            ("a permission without its package", "permissions", "VIBRATE"),
            ("two parts", "dependencies", "org.example:a"),
            (
                "quote breaks the Groovy string",
                "dependencies",
                "org.example:a:1.0'",
            ),
            ("space", "dependencies", "org.example:a: 1.0"),
            ("five parts", "dependencies", "a:b:c:d:e"),
        ];
        for (name, key, value) in bad {
            let got = android(&[here(
                "p",
                serde_json::json!({ "android": { key: [value] } }),
            )])
            .map_err(|e| e.variant());
            assert_eq!(got, Err("PluginMetadata".to_string()), "{name}");
        }
        assert_eq!(
            merged.proguard,
            [dir.join("templates/android/proguard-rules.pro")]
        );
        assert!(
            merged
                .application
                .starts_with("        <!-- b: templates/android/settings.gradle -->\n"),
            "fragment after its plugin's comment: {}",
            merged.application
        );
        // (row name, text, the comment's safe form: no `--`)
        let comments = [
            ("plain", "p: android/a.xml", "p: android/a.xml"),
            ("double hyphen", "p--x: a--b.xml", "p- -x: a- -b.xml"),
            ("triple hyphen", "a---b", "a- - -b"),
            ("markup stays (a comment holds it)", "<&>", "<&>"),
        ];
        for (name, text, want) in comments {
            assert_eq!(xml_comment(text), want, "{name}");
        }
        // (row name, declared android table, expected error variant)
        let errors = [
            ("missing java dir", serde_json::json!({ "java": "nope" })),
            (
                "missing fragment",
                serde_json::json!({ "application": "nope.xml" }),
            ),
            (
                "missing rules",
                serde_json::json!({ "proguard": "nope.pro" }),
            ),
        ];
        for (name, table) in errors {
            let got = android(&[here("p", serde_json::json!({ "android": table }))])
                .map_err(|e| e.variant());
            assert_eq!(got, Err("PluginPathMissing".to_string()), "{name}");
        }
    }

    /// `apple` is built for both OSes, `ios` and `macos` each for one; Swift may import the modules of the plugins it
    /// reaches, whose own come first.
    #[test]
    fn apple_tables_per_os() {
        let part = |framework: &str| serde_json::json!({ "frameworks": [framework] });
        let each = here(
            "each",
            serde_json::json!({ "apple": part("SwiftUI"), "ios": part("UIKit"), "macos": part("AppKit") }),
        );
        for (os, name, want) in [
            (&IOS, "iOS", ["SwiftUI", "UIKit"]),
            (&MACOS, "macOS", ["AppKit", "SwiftUI"]),
        ] {
            let merged = apple(std::slice::from_ref(&each), os, &BTreeSet::new());
            let frameworks = merged.expect("no paths to miss").frameworks;
            assert_eq!(frameworks, want.map(String::from).into(), "{name}");
        }

        // The facade's own Swift stands in for each plugin's.
        let swift = serde_json::json!({ "apple": { "sources": "../parallax/apple" } });
        let mut engine = here("parallax-inlay", swift.clone());
        let mut kinds = here("inlay-kinds", swift.clone());
        let mut other = here("other", swift);
        for (plugin, reaches) in [
            (&mut engine, &["parallax-inlay"][..]),
            (&mut other, &["other"]),
            (&mut kinds, &["inlay-kinds", "parallax-inlay"]),
        ] {
            plugin.reaches = reaches.iter().map(|id| id.to_string()).collect();
        }
        let merged = apple(&[engine, other, kinds], &IOS, &BTreeSet::new()).expect("paths exist");
        let imports: Vec<(&str, &[String])> = merged
            .sources
            .iter()
            .map(|sources| (sources.module.as_str(), &sources.imports[..]))
            .collect();
        assert_eq!(
            imports,
            [
                ("parallax_inlay", &[][..]),
                ("other", &[]),
                ("inlay_kinds", &["parallax_inlay".to_string()]),
            ]
        );
    }

    #[test]
    fn ios_merge_table() {
        let taken = plist_keys(include_str!("../templates/ios/Runner/Info.plist"));
        assert!(taken.contains("CFBundleIdentifier") && taken.contains("UISceneDelegateClassName"));
        let plist =
            |entries: serde_json::Value| serde_json::json!({ "ios": { "info_plist": entries } });
        // (row name, plugins' declared tables, expected Info.plist lines or the error variant)
        let cases: [(&str, Vec<serde_json::Value>, Result<&str, &str>); 6] = [
            ("none", vec![], Ok("")),
            (
                "string escaped, sorted by key",
                vec![plist(serde_json::json!({ "NSB": "x & y", "NSA": true }))],
                Ok("\t<key>NSA</key>\n\t<true/>\n\t<key>NSB</key>\n\t<string>x &amp; y</string>\n"),
            ),
            (
                "nested values",
                vec![plist(serde_json::json!({ "K": [1, 2.5, { "d": false }] }))],
                Ok(
                    "\t<key>K</key>\n\t<array><integer>1</integer><real>2.5</real><dict><key>d</key><false/></dict></array>\n",
                ),
            ),
            (
                "two plugins, same value",
                vec![
                    plist(serde_json::json!({ "K": "v" })),
                    plist(serde_json::json!({ "K": "v" })),
                ],
                Ok("\t<key>K</key>\n\t<string>v</string>\n"),
            ),
            (
                "two plugins, different values",
                vec![
                    plist(serde_json::json!({ "K": "v" })),
                    plist(serde_json::json!({ "K": "w" })),
                ],
                Err("PluginPlistConflict"),
            ),
            (
                "cargo parallax's own key",
                vec![plist(serde_json::json!({ "CFBundleIdentifier": "x" }))],
                Err("PluginPlistKeyTaken"),
            ),
        ];
        for (name, tables, want) in cases {
            let plugins: Vec<Plugin> = tables.into_iter().map(|t| here("p", t)).collect();
            let got = apple(&plugins, &IOS, &taken)
                .map(|i| plist_entries(&i))
                .map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
        let missing = here("p", serde_json::json!({ "ios": { "sources": "nope" } }));
        assert_eq!(
            apple(&[missing], &IOS, &taken).map_err(|e| e.variant()),
            Err("PluginPathMissing".to_string()),
            "missing sources dir"
        );
    }

    #[test]
    fn compile_and_link_table() {
        let sources = Sources {
            module: "hello_plugin".into(),
            imports: vec!["parallax_inlay".into()],
            files: vec![
                (Language::Clang(&OBJC), "/p/ios/A.m".into()),
                (Language::Clang(&OBJCXX), "/p/ios/A.mm".into()),
                (Language::Swift, "/p/ios/B.swift".into()),
                (Language::Swift, "/p/ios/C.swift".into()),
            ],
            conditions: Vec::new(),
            app_intents: false,
        };
        let target = "arm64-apple-ios17.0-simulator";
        // Objects are joined onto the output directory, so the expected ones are too (`\` on Windows).
        let out = Path::new("/o");
        let swift = out.join("hello_plugin").join("00000000000000ab.swift.o");
        let objc = out.join("hello_plugin").join("00000000000000ab.0.A.m.o");
        let objcxx = out.join("hello_plugin").join("00000000000000ab.0.A.mm.o");
        let steps = compile_steps(&sources, "iphonesimulator", target, out, 0xab);
        let lines: Vec<(String, PathBuf)> =
            steps.into_iter().map(|(a, o)| (a.join(" "), o)).collect();
        assert_eq!(
            lines,
            [
                (
                    format!(
                        "--sdk iphonesimulator swiftc -parse-as-library -wmo -O -emit-object -emit-module -module-name hello_plugin -target arm64-apple-ios17.0-simulator -emit-module-path {} -I {} -o {} /p/ios/B.swift /p/ios/C.swift",
                        out.join("hello_plugin")
                            .join("hello_plugin.swiftmodule")
                            .display(),
                        out.join("parallax_inlay").display(),
                        swift.display()
                    ),
                    swift,
                ),
                (
                    format!(
                        "--sdk iphonesimulator clang -c -fobjc-arc -fmodules -O2 -target arm64-apple-ios17.0-simulator -o {} /p/ios/A.m",
                        objc.display()
                    ),
                    objc,
                ),
                (
                    format!(
                        "--sdk iphonesimulator clang++ -c -fobjc-arc -fmodules -O2 -fcxx-modules -std=c++20 -target arm64-apple-ios17.0-simulator -o {} /p/ios/A.mm",
                        objcxx.display()
                    ),
                    objcxx,
                ),
            ],
            "one Swift object per plugin, one object per ObjC and ObjC++ file (A.m and A.mm apart), the stamp in each name"
        );
        // An Objective-C file named swift.m gets its own object beside the Swift one.
        let clash = Sources {
            module: "m".into(),
            imports: Vec::new(),
            files: vec![
                (Language::Clang(&OBJC), "/p/swift.m".into()),
                (Language::Swift, "/p/S.swift".into()),
            ],
            conditions: Vec::new(),
            app_intents: false,
        };
        let objects: Vec<PathBuf> = compile_steps(&clash, "iphoneos", target, out, 1)
            .into_iter()
            .map(|(_, o)| o)
            .collect();
        assert_eq!(
            objects,
            [
                out.join("m").join("0000000000000001.swift.o"),
                out.join("m").join("0000000000000001.0.swift.m.o")
            ]
        );
        let info = br#"{"target":{"triple":"arm64-apple-ios17.0-simulator"},"paths":{"runtimeLibraryPaths":["/sdk/usr/lib/swift","/xc/usr/lib/swift/iphonesimulator"],"runtimeResourcePath":"/xc/usr/lib/swift"}}"#;
        let paths = swift_runtime_args(info, IOS.frameworks).expect("swiftc's JSON");
        let linked = |files: Vec<(Language, PathBuf)>| Apple {
            sources: vec![Sources {
                module: "m".into(),
                imports: Vec::new(),
                files,
                conditions: Vec::new(),
                app_intents: false,
            }],
            frameworks: BTreeSet::from(["UIKit".to_string(), "Foundation".to_string()]),
            info_plist: BTreeMap::new(),
            entitlements: BTreeMap::new(),
            extensions: Vec::new(),
        };
        // (name, sources' languages, link arguments after the object and the Swift paths)
        let objcxx_file = |name: &str| (Language::Clang(&OBJCXX), PathBuf::from(name));
        type Files = Vec<(Language, PathBuf)>;
        let rows: [(&str, Files, &[&str]); 3] = [
            (
                "no C++: no libc++",
                vec![(Language::Clang(&OBJC), "/p/a.m".into())],
                &[],
            ),
            (
                "an .mm file links libc++",
                vec![objcxx_file("/p/a.mm")],
                &["-lc++"],
            ),
            (
                "two .mm files link it once",
                vec![objcxx_file("/p/a.mm"), objcxx_file("/p/b.mm")],
                &["-lc++"],
            ),
        ];
        for (name, files, libraries) in rows {
            let mut want = vec![
                "/o/a.o",
                "-L/sdk/usr/lib/swift",
                "-L/xc/usr/lib/swift/iphonesimulator",
                "-Wl,-rpath,/usr/lib/swift",
                "-Wl,-rpath,@executable_path/Frameworks",
            ];
            want.extend_from_slice(libraries);
            want.extend(["-framework", "Foundation", "-framework", "UIKit"]);
            assert_eq!(
                link_args(&linked(files), &["/o/a.o".into()], &paths),
                want,
                "{name}"
            );
        }
        assert_eq!(
            swift_runtime_args(b"{}", IOS.frameworks).map_err(|e| e.variant()),
            Err("ToolOutput".to_string())
        );
    }

    /// The stamp in the objects' names follows the sources' contents, so an edited Swift or Objective-C file changes
    /// the link arguments and cargo relinks the app; nothing changed, the same names, so cargo keeps it fresh.
    #[test]
    fn stamp_follows_the_sources() {
        let dir = std::env::temp_dir().join(format!("parallax-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("Greeting.swift");
        let ios_of = |file: &Path| Apple {
            sources: vec![Sources {
                module: "p".into(),
                imports: Vec::new(),
                files: vec![(Language::Swift, file.to_path_buf())],
                conditions: Vec::new(),
                app_intents: false,
            }],
            ..Apple::default()
        };
        let ios = ios_of(&file);
        let target = "arm64-apple-ios17.0-simulator";
        std::fs::write(&file, "let a = 1").expect("write");
        let first = stamp(&ios, target).expect("reads");
        // (row name, change before stamping, stamp changes)
        let rows: [(&str, &dyn Fn() -> Apple, &str, bool); 4] = [
            ("nothing changed", &|| ios_of(&file), target, false),
            (
                "another target",
                &|| ios_of(&file),
                "arm64-apple-ios17.0",
                true,
            ),
            (
                "a source edited",
                &|| {
                    std::fs::write(&file, "let a = 2").expect("write");
                    ios_of(&file)
                },
                target,
                true,
            ),
            (
                "edited back",
                &|| {
                    std::fs::write(&file, "let a = 1").expect("write");
                    ios_of(&file)
                },
                target,
                false,
            ),
        ];
        for (name, change, target, changes) in rows {
            let ios = change();
            assert_eq!(
                stamp(&ios, target).expect("reads") != first,
                changes,
                "{name}"
            );
        }
        std::fs::remove_dir_all(&dir).expect("cleanup");
        let no_code = Apple::default();
        assert_eq!(
            link_apple(
                &no_code,
                &IOS,
                "iphonesimulator",
                target,
                Path::new("/nonexistent/out")
            )
            .map_err(|e| e.variant()),
            Ok(Vec::new()),
            "no plugin iOS code: no compiler, no directory, a plain cargo build"
        );
    }
}
