//! Every way `cargo parallax` fails, each naming what to set or install.

use std::path::PathBuf;

use crate::android::{ABIS, HOSTS};
use crate::macos::ARCHS;

/// How to make an upload key; the command from Flutter's Android deployment guide.
const KEYTOOL_GENKEY: &str = "keytool -genkey -v -keystore upload-keystore.jks -keyalg RSA -keysize 2048 -validity 10000 -alias upload";

#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("usage:\n{usage}\n{0}", usage = crate::usage())]
    Usage(String),
    #[error(
        "cargo parallax builds {target} apps only on {needed} (host is {host}); they are not cross-built"
    )]
    WrongHost {
        target: &'static str,
        needed: &'static str,
        host: String,
    },
    #[error("no desktop target for host OS {0:?}; name a target: cargo parallax run android")]
    NoHostDesktop(String),
    #[error(
        "cannot read {path}: {source}. Run cargo parallax in the app crate's directory, next to parallax.toml"
    )]
    ConfigMissing {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("parallax.toml: {0}")]
    ConfigSyntax(String),
    #[error(
        "parallax.toml: app.id {0:?} is not an Android application id (two or more dot-separated segments, each a letter then letters, digits or _)"
    )]
    BadAppId(String),
    #[error(
        "parallax.toml: android.min_sdk {min_sdk} is below {lowest}, the lowest API Parallax supports"
    )]
    MinSdkTooLow { min_sdk: u32, lowest: u32 },
    #[error("parallax.toml: android.target_sdk {target_sdk} is below android.min_sdk {min_sdk}")]
    TargetBelowMin { min_sdk: u32, target_sdk: u32 },
    #[error("parallax.toml: android.abis is empty; list at least one ABI")]
    NoAbis,
    #[error("parallax.toml: unknown ABI {0:?}; supported: {supported}", supported = ABIS.map(|a| a.name).join(", "))]
    UnknownAbi(String),
    #[error("parallax.toml: app.version is empty; set it, e.g. version = \"1.0.0\"")]
    EmptyVersion,
    #[error(
        "versionCode {version_code} (android.version_code, else app.version's build number after +) is outside 1..={highest}, the range Google Play accepts"
    )]
    VersionCodeOutOfRange { version_code: u64, highest: u32 },
    #[error(
        "parallax.toml: [android.release] has no {0}. It needs both keystore (path relative to parallax.toml) and key_alias"
    )]
    ReleaseKeyIncomplete(&'static str),
    #[error(
        "parallax.toml: {0} looks like a password. Passwords never go in parallax.toml (it is committed); remove the key. Release builds read PARALLAX_KEYSTORE_PASSWORD and PARALLAX_KEY_PASSWORD, or ask in a terminal"
    )]
    PasswordInConfig(String),
    #[error(
        "release builds are signed with the app's own key, and parallax.toml has no [android.release]. Create a key with\n  {genkey}\nthen add\n  [android.release]\n  keystore = \"upload-keystore.jks\"\n  key_alias = \"upload\"\nKeep the keystore out of version control. Debug builds need no key: drop --release", genkey = KEYTOOL_GENKEY
    )]
    ReleaseNotConfigured,
    #[error(
        "keystore {0} not found. android.release.keystore is relative to parallax.toml; to create one:\n  {genkey}", genkey = KEYTOOL_GENKEY
    )]
    KeystoreMissing(PathBuf),
    #[error(
        "no keystore password: set PARALLAX_KEYSTORE_PASSWORD (and PARALLAX_KEY_PASSWORD if the key's password differs), or run in a terminal to be asked"
    )]
    NoPassword,
    #[error("the {what} password is empty. {fix}")]
    EmptyPassword {
        what: &'static str,
        fix: &'static str,
    },
    #[error(
        "keystore {0}: the password is wrong. Check PARALLAX_KEYSTORE_PASSWORD, or unset it to be asked"
    )]
    WrongKeystorePassword(PathBuf),
    #[error(
        "keystore {keystore} has no key {alias:?}. Fix android.release.key_alias; list the aliases with: keytool -list -keystore {keystore}"
    )]
    AliasNotInKeystore { alias: String, keystore: PathBuf },
    #[error("keytool cannot read keystore {keystore}: {message}")]
    KeystoreUnreadable { keystore: PathBuf, message: String },
    /// An `app.icon` or `app.splash` SVG; `key` names which.
    #[error("cannot read {key} {path}: {source}. {key} is relative to parallax.toml")]
    IconRead {
        key: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{key} {path} is not a usable SVG: {reason}")]
    IconInvalid {
        key: &'static str,
        path: PathBuf,
        reason: String,
    },
    #[error(
        "parallax.toml: app.icon.foreground_scale {0} must be a number above 0 (MAUI's ForegroundScale, e.g. 0.65)"
    )]
    BadForegroundScale(f32),
    #[error("parallax.toml: app.splash.base_size needs two sizes above 0, e.g. [128, 128]")]
    BadBaseSize,
    #[error("{var} is not set. Set it to {what}")]
    EnvMissing {
        var: &'static str,
        what: &'static str,
    },
    #[error("{what} not found at {path}. {fix}")]
    PathMissing {
        what: &'static str,
        path: PathBuf,
        fix: &'static str,
    },
    #[error(
        "no NDK under {0}. Install one (sdkmanager \"ndk;27.1.12297006\") or set ANDROID_NDK_HOME"
    )]
    NdkMissing(PathBuf),
    #[error("several NDKs under {dir}: {versions:?}. Set ANDROID_NDK_HOME to the one to use")]
    NdkAmbiguous { dir: PathBuf, versions: Vec<String> },
    #[error("cargo parallax cannot build Android apps on host OS {0:?} (supported: {supported})", supported = HOSTS.map(|h| h.os).join(", "))]
    UnsupportedHost(&'static str),
    #[error("{tool} not found ({source}). {fix}")]
    ToolMissing {
        tool: String,
        fix: &'static str,
        source: std::io::Error,
    },
    #[error("{step} failed ({status}). {hint}")]
    StepFailed {
        step: &'static str,
        status: std::process::ExitStatus,
        hint: String,
    },
    #[error("cargo metadata output did not parse: {0}")]
    Metadata(String),
    #[error(
        "no package with manifest {0} in cargo metadata; run cargo parallax in the app crate's directory"
    )]
    NoAppPackage(PathBuf),
    #[error(
        "package {0} has no cdylib target. Add to its Cargo.toml: [lib] crate-type = [\"cdylib\"]"
    )]
    NotCdylib(String),
    #[error(
        "package {0} does not depend on parallax-android (through the parallax facade), which holds the Activity's Java sources. Add parallax to [dependencies]"
    )]
    NoParallaxAndroid(String),
    #[error(
        "parallax-android {0} declares no Java sources in [package.metadata.parallax.android]; this cargo-parallax needs parallax 0.4 or later (docs/compatibility.md)"
    )]
    AndroidJavaMissing(String),
    #[error(
        "{plugin}: [package.metadata.parallax] does not parse: {reason}. Keys: docs/plugins.md"
    )]
    PluginMetadata { plugin: String, reason: String },
    #[error("{plugin}: [package.metadata.parallax] {key} names {path}, which does not exist")]
    PluginPathMissing {
        plugin: String,
        key: &'static str,
        path: PathBuf,
    },
    #[error(
        "Info.plist or entitlements key {key} is set by both {first} and {second} with different values; one plugin must drop it"
    )]
    PluginPlistConflict {
        key: String,
        first: String,
        second: String,
    },
    #[error(
        "{plugin}: Info.plist key {key} is cargo parallax's own (its Info.plist template sets it); a plugin cannot set it"
    )]
    PluginPlistKeyTaken { plugin: String, key: String },
    #[error(
        "{plugin} needs the Info.plist key {key}, the reason text the OS shows when it asks: set it in the app's [package.metadata.parallax.ios] info_plist"
    )]
    PluginPlistKeyMissing { plugin: String, key: String },
    #[error(
        "{plugin}: iPhone extension kind {kind} is not one cargo parallax knows (docs/ios-extensions.md)"
    )]
    PluginExtensionKind { plugin: String, kind: String },
    #[error(
        "{plugin}: iPhone extension name {name} must be letters, digits and `-` (it ends the extension's bundle id)"
    )]
    PluginExtensionName { plugin: String, name: String },
    #[error("parallax.toml [[widgets]] `{id}`: {reason}")]
    BadWidget { id: String, reason: String },
    #[error(
        "parallax.toml declares [[widgets]] but nothing draws them: add parallax-home-screen-widgets to the app's dependencies"
    )]
    WidgetsWithoutRenderer,
    #[error("{0}")]
    BadPrivacy(String),
    #[error("msix: {0}")]
    Msix(String),
    #[error("publish: {0}")]
    Publish(String),
    #[error("cargo-packager: {0}")]
    Packager(String),
    #[error("parallax.toml [[controls]] `{id}`: {reason}")]
    BadControl { id: String, reason: String },
    #[error(
        "parallax.toml declares [[controls]] but nothing draws them: add parallax-home-screen-widgets to the app's dependencies"
    )]
    ControlsWithoutRenderer,
    #[error("iPhone extension {0} has a widget_bundle with no widget in it")]
    EmptyWidgetBundle(String),
    #[error("iPhone extension {name} is declared by both {first} and {second}; one must rename it")]
    PluginExtensionClash {
        name: String,
        first: String,
        second: String,
    },
    #[error("{plugin} adds widgets to {name}, which no plugin declares with a widget_bundle")]
    PluginExtensionWidgetsUnknown { plugin: String, name: String },
    #[error("[[app.file_types]] {0}")]
    BadFileType(String),
    #[error(transparent)]
    Inlays(#[from] parallax_inlay_code_generator::Error),
    #[error(
        "not what inlays/*.toml generates: {0:?}. Run cargo parallax inlays and commit the result"
    )]
    InlaysStale(Vec<PathBuf>),
    #[error("plugin name {name:?}: {reason}")]
    PluginName { name: String, reason: &'static str },
    #[error("{0} already exists; cargo parallax new writes only into a new directory")]
    DirExists(PathBuf),
    #[error(
        "no Android device online (adb devices). Start an emulator or plug in a device with USB debugging on"
    )]
    NoDevice,
    #[error("several Android devices online: {0:?}. Pick one with --device <serial>")]
    SeveralDevices(Vec<String>),
    #[error("device {serial:?} is not online; online: {online:?}")]
    DeviceNotFound { serial: String, online: Vec<String> },
    #[error(
        "app.name {0:?} cannot name a file (<app.name>.app on macOS, <app.name>.msix on Windows): no leading ., no control characters, no / or : (and on Windows no < > \" \\ | ? *). Rename app.name in parallax.toml"
    )]
    BadBundleName(String),
    #[error("parallax.toml: macos.archs is empty; list at least one arch")]
    NoArchs,
    #[error("parallax.toml: unknown macOS arch {0:?}; supported: {supported}", supported = ARCHS.map(|a| a.name).join(", "))]
    UnknownArch(String),
    #[error(
        "parallax.toml: macos.codesign = false and macos.signing_identity are both set; drop one (codesign = false leaves the bundle unsigned)"
    )]
    SignConflict,
    #[error(
        "parallax.toml: macos.entitlements needs macos.signing_identity (entitlements go with a Developer ID signature)"
    )]
    EntitlementsNeedIdentity,
    #[error(
        "parallax.toml: macos.signing_identity {0:?} is not a certificate name. Set it to the Developer ID certificate's name, e.g. \"Developer ID Application: Your Name (TEAMID)\" (security find-identity -v -p codesigning lists them); leave it out for an ad-hoc signature"
    )]
    BadSigningIdentity(String),
    #[error(
        "notarizing needs a Developer ID signature: set macos.signing_identity = \"Developer ID Application: Your Name (TEAMID)\" in parallax.toml (docs/cli-desktop.md)"
    )]
    NotarizeNeedsIdentity,
    #[error(
        "notarizing needs a notarytool keychain profile name: macos.notarize = {{ keychain_profile = \"<name>\" }} in parallax.toml, or --notarize <name>. Create the profile once on this Mac: xcrun notarytool store-credentials <name>"
    )]
    NoKeychainProfile,
    #[error(
        "Apple rejected {file} (notarization {status}, submission {id}). notarytool's log:\n{log}"
    )]
    NotarizeRejected {
        file: PathBuf,
        status: String,
        id: String,
        log: String,
    },
    #[error(
        "package {0} has no bin target, which iOS and macOS bundle. Add src/main.rs (or a [[bin]]) that calls parallax::run"
    )]
    NoBin(String),
    #[error(
        "package {package} has several bin targets {bins:?} and none named {package}; a bundle holds one"
    )]
    SeveralBins { package: String, bins: Vec<String> },
    #[error(
        "parallax.toml: ios.min_ios {min_ios:?} is below {lowest}, the lowest iOS Parallax supports"
    )]
    MinIosTooLow { min_ios: String, lowest: u32 },
    #[error("parallax.toml: ios.min_ios {0:?} is not an iOS version such as \"17.0\"")]
    BadMinIos(String),
    #[error(
        "parallax.toml: ios.team {0:?} is not an Apple team id (ten upper-case letters and digits, shown under Membership details on developer.apple.com)"
    )]
    BadTeam(String),
    #[error(
        "app.id {0:?} is not an iOS bundle id (letters, digits, - and . only; no _). Pick an id that suits both Android and iOS"
    )]
    BadBundleId(String),
    #[error(
        "package {0} has no native islands to build: --native-islands-package needs a parallax with `native_islands!` in [dependencies] (docs/native-islands.md)"
    )]
    NoIslands(String),
    #[error("cargo parallax has no iOS Rust target for a {0:?} Mac (RUST_TARGETS in ios.rs)")]
    UnsupportedIosHost(&'static str),
    #[error(
        "running on a device needs an Apple team id: add to parallax.toml\n[ios]\nteam = \"<your team id>\"\nXcode signs with the account signed in under Xcode → Settings → Accounts"
    )]
    TeamMissing,
    #[error("no {what}. {fix}; available: {available:?}")]
    NoIosTarget {
        what: &'static str,
        fix: &'static str,
        available: Vec<String>,
    },
    #[error("several {what}s: {names:?}. Pick one with {flag} <name|udid>")]
    SeveralIosTargets {
        what: &'static str,
        flag: &'static str,
        names: Vec<String>,
    },
    #[error("no {what} named or with udid {requested:?}; available: {available:?}")]
    IosTargetNotFound {
        what: &'static str,
        requested: String,
        available: Vec<String>,
    },
    #[error(
        "several {what}s match {requested:?}, one per iOS runtime: {matches:?}. Pick one by its udid"
    )]
    IosTargetAmbiguous {
        what: &'static str,
        requested: String,
        matches: Vec<String>,
    },
    #[error("{tool} output did not parse: {reason}")]
    ToolOutput { tool: &'static str, reason: String },
    #[error("parallax.toml: {key} {value:?} is not a CSS hex colour (#rgb or #rrggbb)")]
    BadColour { key: &'static str, value: String },
    #[error("tools missing (cargo parallax doctor lists them all):\n  {}", .0.join("\n  "))]
    ToolsMissing(Vec<String>),
    #[error("{0} tool(s) need fixing; the table above has the command for each")]
    DoctorFailed(usize),
    #[error(
        "package {0} does not depend on wasm-bindgen. Add to its Cargo.toml: [target.'cfg(target_family = \"wasm\")'.dependencies] wasm-bindgen = \"0.2\", and a #[wasm_bindgen(start)] function"
    )]
    NoWasmBindgen(String),
    #[error(
        "several wasm-bindgen versions in Cargo.lock: {0:?}. Make them one (cargo update -p wasm-bindgen), so one wasm-bindgen-cli fits"
    )]
    SeveralWasmBindgens(Vec<String>),
    #[error("parallax.toml: web.assets entry {0} names no file")]
    AssetName(PathBuf),
    #[error(
        "parallax.toml: web.assets file {0:?} has the name of a file cargo parallax writes (index.html: use web.index)"
    )]
    AssetClash(String),
    #[error("cannot serve on {addr}: {source}. Pick another port with --port <n>")]
    Bind {
        addr: std::net::SocketAddr,
        source: std::io::Error,
    },
    #[error("parallax.toml: shot.size and shot.scale must be above 0")]
    ShotSize,
    #[error(
        "parallax.toml: shot.scale {0} must be a whole number: Weston's output scale is an integer, so a fractional scale such as 1.25 cannot be shot (docs/cli-shot.md)"
    )]
    ShotScale(f64),
    #[error(
        "cargo parallax shot and record run on Linux only so far (host is {0}); docs/cli-shot.md lists the other targets"
    )]
    ShotHost(String),
    #[error(
        "shot and record need a Weston build: run Parallax's scripts/build-weston.sh (it names any missing -dev package, with its Fedora and Debian name), then set [shot] weston in parallax.toml to the directory it prints, or pass --weston <dir>"
    )]
    ShotNoWeston,
    #[error("headless Weston did not start; its log: {0}")]
    ShotNoCompositor(PathBuf),
    #[error("the app exited before it drew a window; its log: {log}")]
    ShotNoWindow { log: PathBuf },
    #[error("weston-screenshooter wrote no PNG into {0}")]
    ShotNoPng(PathBuf),
    #[error("PNG {0}")]
    ShotPng(String),
    #[error("--crop {crop} reaches outside the {width}×{height} px screenshot")]
    ShotCrop {
        crop: String,
        width: u32,
        height: u32,
    },
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

#[cfg(test)]
impl CliError {
    /// The variant's name, so test tables can name the error they expect.
    pub fn variant(&self) -> String {
        format!("{self:?}")
            .chars()
            .take_while(|c| c.is_alphanumeric())
            .collect()
    }
}
