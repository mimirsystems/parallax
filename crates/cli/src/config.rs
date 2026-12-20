//! `parallax.toml`: the app's declarative build description. Reference: docs/cli.md; per-target tables in
//! docs/cli-android-release.md, docs/cli-ios.md, docs/cli-web.md and docs/cli-desktop.md.
//!
//! No ported code: the one value from Flutter it held, FlutterPlugin.kt's `versionCode` fallback, is in version.rs
//! with its header. `[android.release]` and the passwords' env vars are Parallax's own.

use std::path::PathBuf;

use serde::Deserialize;

use crate::android::{ABIS, Abi};
use crate::error::CliError;
use crate::home_screen_widgets::{Control, ControlToml, HomeScreenWidget, HomeScreenWidgetToml};
use crate::macos::{ARCHS, Arch};
use crate::privacy::{self, Privacy};
use crate::version;

/// Lowest `min_sdk` Parallax supports (AGENTS.md, Minimum OS: Android API 28).
const LOWEST_MIN_SDK: u32 = 28;

/// Lowest `ios.min_ios` major version Parallax supports (AGENTS.md, Minimum OS: iOS 17).
const LOWEST_MIN_IOS: u32 = 17;

// The `*_DEFAULTS` tables hold every default that is a value. A key whose default is "none" (app.icon, app.splash,
// app.version, app.assets, android.version_code, ios.team, web.title, web.index, web.assets) has no row: its field
// comment in `Config` and its target's doc say what none means.

/// `[app.icon]` and `[app.splash]` defaults: .NET MAUI's (MauiIcon, MauiSplashScreen; docs/cli-icon-splash.md). To add
/// a key: add it here, to `IconLayersToml` or `SplashToml`, `IconLayers` or `Splash` and docs/cli-icon-splash.md.
const APP_DEFAULTS: AppDefaults = AppDefaults {
    // MAUI's ResizeImageInfo.ForegroundScale.
    icon_foreground_scale: 1.0,
    // MAUI's GenerateSplashStoryboard: `Info.Color ?? SKColors.White`.
    splash_color: "#ffffff",
};

struct AppDefaults {
    icon_foreground_scale: f32,
    splash_color: &'static str,
}

/// `[android]` defaults. To add a key: add it here, to `AndroidToml`, `Android` and docs/cli-android.md.
pub const ANDROID_DEFAULTS: AndroidDefaults = AndroidDefaults {
    min_sdk: 28,
    target_sdk: 36,
    abis: &["arm64-v8a", "x86_64"],
};

pub struct AndroidDefaults {
    min_sdk: u32,
    target_sdk: u32,
    pub abis: &'static [&'static str],
}

/// `[ios]` defaults. To add a key: add it here, to `IosToml`, `Ios` and docs/cli-ios.md.
const IOS_DEFAULTS: IosDefaults = IosDefaults { min_ios: "17.0" };

struct IosDefaults {
    min_ios: &'static str,
}

/// `[web]` defaults. To add a key: add it here, to `WebToml`, `Web` and docs/cli-web.md.
const WEB_DEFAULTS: WebDefaults = WebDefaults {
    // The page behind the canvas until GPUI's first frame, and the manifest's colours.
    background: "#ffffff",
};

struct WebDefaults {
    background: &'static str,
}

/// `[macos]` defaults. To add a key: add it here, to `MacosToml`, `Macos` and docs/cli-desktop.md.
pub const MACOS_DEFAULTS: MacosDefaults = MacosDefaults {
    // AppKit's emulation (tap → click, pan → scroll) unless the app opts into raw touches
    // (docs/desktop-touch-macos-emulation.md).
    touch_native: false,
    archs: &["arm64"],
    // Ad-hoc signature, so the bundle launches without Gatekeeper's "damaged" prompt.
    codesign: true,
    dmg: false,
};

pub struct MacosDefaults {
    touch_native: bool,
    pub archs: &'static [&'static str],
    codesign: bool,
    dmg: bool,
}

/// `[shot]` defaults (`cargo parallax shot|record`). To add a key: add it here, to `ShotToml`, `Shot` and
/// docs/cli-shot.md.
const SHOT_DEFAULTS: ShotDefaults = ShotDefaults {
    // Weston's output, which its kiosk shell fills with the app's window, in logical px, and its scale.
    size: [800, 600],
    scale: 1,
};

struct ShotDefaults {
    size: [u32; 2],
    scale: u32,
}

/// `parallax.toml` as written; `None` means "take the default".
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigToml {
    app: AppToml,
    #[serde(default)]
    android: AndroidToml,
    #[serde(default)]
    ios: IosToml,
    #[serde(default)]
    web: WebToml,
    #[serde(default)]
    macos: MacosToml,
    #[serde(default)]
    windows: WindowsToml,
    #[serde(default)]
    shot: ShotToml,
    /// `[privacy]`: the App Store's privacy manifest (privacy.rs).
    #[serde(default)]
    privacy: toml::Table,
    /// `[[widgets]]`: the app's home-screen widget kinds (home_screen_widgets.rs).
    #[serde(default)]
    widgets: Vec<HomeScreenWidgetToml>,
    /// `[[controls]]`: Control Center buttons and quick-settings tiles (home_screen_widgets.rs).
    #[serde(default)]
    controls: Vec<ControlToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppToml {
    name: String,
    id: String,
    /// `app.icon = "icon.svg"`, or the `[app.icon]` table (`IconLayersToml`). Read as a value and parsed by its
    /// type in `Config::parse`, so a typo in the table names the key (serde's untagged enum says only "did not match
    /// any variant").
    icon: Option<toml::Value>,
    splash: Option<SplashToml>,
    version: Option<String>,
    assets: Option<String>,
    /// `[[app.file_types]]`.
    #[serde(default)]
    file_types: Vec<FileTypeToml>,
}

/// `[[app.file_types]]`: a kind of file the app opens (docs/cli-file-types.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTypeToml {
    name: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    mime_types: Vec<String>,
    #[serde(default)]
    editor: bool,
}

/// `[app.icon]`: MAUI's MauiIcon metadata, `file` its `Include`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IconLayersToml {
    file: String,
    foreground: Option<String>,
    foreground_scale: Option<f32>,
    color: Option<String>,
    tint: Option<String>,
}

/// `[app.splash]`: MAUI's MauiSplashScreen metadata, `file` its `Include`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SplashToml {
    file: String,
    color: Option<String>,
    base_size: Option<[u32; 2]>,
    tint: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct AndroidToml {
    min_sdk: Option<u32>,
    target_sdk: Option<u32>,
    abis: Option<Vec<String>>,
    version_code: Option<u32>,
    release: Option<ReleaseToml>,
    firebase: Option<Firebase>,
}

/// `[android.firebase]`: the four ids of `google-services.json`, which `parallax-push-notifications` starts Firebase
/// with. All four, or none.
#[derive(Deserialize, Debug, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Firebase {
    pub project_id: String,
    pub app_id: String,
    pub api_key: String,
    pub sender_id: String,
}

/// `[android.release]`: the upload key. Passwords never go here (docs/cli-android-release.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseToml {
    keystore: Option<String>,
    key_alias: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct IosToml {
    min_ios: Option<String>,
    team: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct WebToml {
    title: Option<String>,
    background: Option<String>,
    index: Option<String>,
    assets: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct MacosToml {
    touch_native: Option<bool>,
    archs: Option<Vec<String>>,
    codesign: Option<bool>,
    signing_identity: Option<String>,
    entitlements: Option<String>,
    notarize: Option<NotarizeToml>,
    dmg: Option<bool>,
}

/// `[windows]`: what the Microsoft Store knows the app by (Partner Center › Product identity); none of it is secret.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct WindowsToml {
    identity_name: Option<String>,
    publisher: Option<String>,
    publisher_display_name: Option<String>,
    store_product_id: Option<String>,
    wns_app_id: Option<String>,
    wns_remote_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ShotToml {
    weston: Option<String>,
    size: Option<[u32; 2]>,
    /// Read as a float so a fraction (1.25) gets [`CliError::ShotScale`], not a type error.
    scale: Option<f64>,
}

/// `[macos] notarize = { keychain_profile = "…" }`: the name of a notarytool keychain profile, never credentials
/// (docs/cli-desktop.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NotarizeToml {
    keychain_profile: Option<String>,
}

/// `parallax.toml` with defaults filled in and every value checked.
#[derive(Debug, PartialEq)]
pub struct Config {
    /// Label shown under the launcher icon.
    pub name: String,
    /// Android application id (also the Gradle namespace) and Apple bundle id.
    pub id: String,
    /// `app.icon`; `None` → each platform's default icon.
    pub icon: Option<Icon>,
    /// `[app.splash]`; `None` → no splash: Android's and iOS's plain launch screens, the web page's background.
    pub splash: Option<Splash>,
    /// `app.version`; `None` → the Cargo package version (`Config::version`).
    pub version: Option<String>,
    /// `app.assets`: a directory, relative to `parallax.toml`, copied as-is into every build (`template::copy_assets`
    /// names where per target); `None` → none.
    pub assets: Option<PathBuf>,
    /// `[[app.file_types]]`: the files the app opens (`file_types.rs`).
    pub file_types: Vec<crate::file_types::FileType>,
    pub android: Android,
    pub ios: Ios,
    pub web: Web,
    pub macos: Macos,
    /// `[windows]`.
    pub windows: Windows,
    /// `[privacy]`: written as `PrivacyInfo.xcprivacy` into the iPhone project and the Mac bundle.
    pub privacy: Privacy,
    pub shot: Shot,
    /// `[[widgets]]`; none → no home-screen widgets.
    pub widgets: Vec<HomeScreenWidget>,
    /// `[[controls]]`; none → no Control Center buttons or quick-settings tiles.
    pub controls: Vec<Control>,
}

/// An sRGB colour, from `#rgb` or `#rrggbb`.
pub type Rgb = [u8; 3];

/// `app.icon`'s two forms. Paths are relative to `parallax.toml`.
#[derive(Debug, PartialEq)]
pub enum Icon {
    /// `app.icon = "icon.svg"`: one SVG, its tile colour the top-left pixel (icon.rs).
    Svg(PathBuf),
    /// `[app.icon]`: MAUI's MauiIcon layers.
    Layers(IconLayers),
}

/// MAUI's MauiIcon after its ResizeImageInfo.Parse: without `ForegroundFile`, `Include` is the foreground.
#[derive(Debug, PartialEq)]
pub struct IconLayers {
    /// `file` when `foreground` is set; drawn to fill the icon over `color`.
    pub background: Option<PathBuf>,
    /// `foreground`, else `file`; drawn to fit the icon, times `foreground_scale`, tinted.
    pub foreground: PathBuf,
    pub foreground_scale: f32,
    /// Fill under everything; `None` → transparent.
    pub color: Option<Rgb>,
    /// Every opaque foreground pixel becomes this colour (Skia's SrcIn); `None` → as drawn.
    pub tint: Option<Rgb>,
}

/// `[app.splash]`: MAUI's MauiSplashScreen. The SVG at `base_size` points, centred on `color`.
#[derive(Debug, PartialEq)]
pub struct Splash {
    pub file: PathBuf,
    pub color: Rgb,
    /// Points (dp, CSS px) the SVG fits in; `None` → the SVG's own size.
    pub base_size: Option<[u32; 2]>,
    pub tint: Option<Rgb>,
}

#[derive(Debug, PartialEq)]
pub struct Android {
    pub min_sdk: u32,
    /// Also the `compileSdk`.
    pub target_sdk: u32,
    pub abis: Vec<&'static Abi>,
    /// `versionCode`; `None` → `app.version`'s build number, else 1 (`version::version_code`).
    pub version_code: Option<u32>,
    /// The key release builds are signed with; `None` until `[android.release]` is set.
    pub release: Option<ReleaseKey>,
    /// `[android.firebase]`, written into the manifest as meta-data for `parallax-push-notifications`.
    pub firebase: Option<Firebase>,
}

#[derive(Debug, PartialEq)]
pub struct ReleaseKey {
    /// Keystore file, relative to `parallax.toml`.
    pub keystore: PathBuf,
    pub key_alias: String,
}

#[derive(Debug, PartialEq)]
pub struct Ios {
    /// `IPHONEOS_DEPLOYMENT_TARGET`, e.g. `17.0`.
    pub min_ios: String,
    /// Apple Developer team id (`DEVELOPMENT_TEAM`). Xcode signs device builds for it with the account signed in to
    /// Xcode; `parallax.toml` holds only the id, never credentials. `None` → simulator runs and unsigned device
    /// builds only.
    pub team: Option<String>,
}

/// `[shot]`: the headless Weston `cargo parallax shot|record` runs the app in (docs/cli-shot.md).
#[derive(Debug, PartialEq)]
pub struct Shot {
    /// A Weston build directory (scripts/build-weston.sh's), relative to `parallax.toml`; `None` → shot and record
    /// ask for one (`--weston <dir>` also gives it).
    pub weston: Option<PathBuf>,
    /// The output in logical px, which the app's window fills.
    pub size: [u32; 2],
    /// The output scale (1, 2, …).
    pub scale: u32,
}

#[derive(Debug, PartialEq)]
pub struct Web {
    /// The page's `<title>` and the web app manifest's name; `web.title`, else `app.name`.
    pub title: String,
    /// `#rgb` or `#rrggbb`.
    pub background: String,
    /// The app's own host page, relative to `parallax.toml`; `None` → cargo-parallax's templates/web/index.html.
    pub index: Option<PathBuf>,
    /// Files copied next to `index.html`, relative to `parallax.toml`; none by default.
    pub assets: Vec<PathBuf>,
}

/// `[windows]`, for the Microsoft Store (publish/microsoft_store.rs, `package windows --format msix`).
#[derive(Debug, Default, PartialEq)]
pub struct Windows {
    /// The MSIX's `Identity Name`; default: the app's id.
    pub identity_name: Option<String>,
    /// The MSIX's `Identity Publisher`, a distinguished name (`CN=…`); the Store's, for a Store package.
    pub publisher: Option<String>,
    /// The publisher's name as the Store shows it; default: the app's name.
    pub publisher_display_name: Option<String>,
    /// The app's Store ID (`9NBLGGH4R315`).
    pub store_product_id: Option<String>,
    /// The Microsoft Entra app registration's application (client) id: the COM class WNS starts the closed app with
    /// (`parallax-push-notifications`). Set with `wns_remote_id`, or neither.
    pub wns_app_id: Option<String>,
    /// The same registration's object id, which the app asks the channel for; written into the package.
    pub wns_remote_id: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Macos {
    /// `NSIsTouchNative` in Info.plist: touches reach GPUI only as `TouchEvent`s, AppKit makes no mouse copies.
    pub touch_native: bool,
    /// One arch is copied into the bundle; several are joined with `lipo` into a universal binary.
    pub archs: Vec<&'static Arch>,
    /// How the finished bundle is signed (macos_sign.rs).
    pub sign: Sign,
    /// `macos.notarize.keychain_profile`: every `build macos` notarizes with this notarytool keychain profile.
    pub notarize: Option<String>,
    /// `build macos` also packs the bundle into `<app.name>.dmg`.
    pub dmg: bool,
}

/// The bundle's signature: one mode, from `macos.codesign` and `macos.signing_identity`.
#[derive(Debug, PartialEq)]
pub enum Sign {
    /// `codesign = false`.
    Unsigned,
    /// The default: `codesign --sign -`, trusted on this Mac only.
    AdHoc,
    /// `signing_identity`: a Developer ID certificate in the developer's own keychain, passed to codesign by name.
    /// Hardened runtime and a secure timestamp; `entitlements` relative to parallax.toml, none by default (GPUI
    /// needs none).
    DeveloperId {
        identity: String,
        entitlements: Option<PathBuf>,
    },
}

/// Names from `parallax.toml` (else `defaults`) looked up in a target's table by `name`; an empty list is `empty`.
fn lookup<T>(
    names: Option<Vec<String>>,
    defaults: &[&str],
    table: &'static [T],
    name: fn(&T) -> &str,
    empty: CliError,
    unknown: fn(String) -> CliError,
) -> Result<Vec<&'static T>, CliError> {
    let names = names.unwrap_or_else(|| defaults.iter().map(|s| s.to_string()).collect());
    if names.is_empty() {
        return Err(empty);
    }
    names
        .into_iter()
        .map(|n| table.iter().find(|row| name(row) == n).ok_or(unknown(n)))
        .collect()
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, CliError> {
        // Passwords first, before toml's own errors, which quote the offending line.
        let table: toml::Table = toml::from_str(text).map_err(|e| syntax_error(text, e))?;
        if let Some(key) = password_key(&table, "") {
            return Err(CliError::PasswordInConfig(key));
        }
        let raw: ConfigToml = toml::from_str(text).map_err(|e| syntax_error(text, e))?;
        if !is_application_id(&raw.app.id) {
            return Err(CliError::BadAppId(raw.app.id));
        }
        let version = raw.app.version;
        if version.as_deref() == Some("") {
            return Err(CliError::EmptyVersion);
        }

        let colour = |key: &'static str, value: String| {
            hex_rgb(&value).ok_or(CliError::BadColour { key, value })
        };
        let icon = match raw.app.icon {
            None => None,
            Some(toml::Value::String(path)) => Some(Icon::Svg(path.into())),
            Some(toml::Value::Table(table)) => {
                let icon: IconLayersToml = table.try_into().map_err(|e: toml::de::Error| {
                    CliError::ConfigSyntax(format!("[app.icon]: {}", e.message()))
                })?;
                let foreground_scale = icon
                    .foreground_scale
                    .unwrap_or(APP_DEFAULTS.icon_foreground_scale);
                if !(foreground_scale.is_finite() && foreground_scale > 0.0) {
                    return Err(CliError::BadForegroundScale(foreground_scale));
                }
                // MAUI's ResizeImageInfo.Parse: an icon without ForegroundFile draws Include as the foreground.
                let (background, foreground) = match icon.foreground {
                    Some(foreground) => (Some(icon.file.into()), foreground.into()),
                    None => (None, icon.file.into()),
                };
                Some(Icon::Layers(IconLayers {
                    background,
                    foreground,
                    foreground_scale,
                    color: icon
                        .color
                        .map(|c| colour("app.icon.color", c))
                        .transpose()?,
                    tint: icon.tint.map(|c| colour("app.icon.tint", c)).transpose()?,
                }))
            }
            Some(other) => {
                return Err(CliError::ConfigSyntax(format!(
                    "app.icon is a {}; give an SVG path (app.icon = \"icon.svg\") or an [app.icon] table",
                    other.type_str()
                )));
            }
        };
        let splash = match raw.app.splash {
            None => None,
            Some(splash) if splash.base_size.is_some_and(|size| size.contains(&0)) => {
                return Err(CliError::BadBaseSize);
            }
            Some(splash) => Some(Splash {
                file: splash.file.into(),
                color: colour(
                    "app.splash.color",
                    splash
                        .color
                        .unwrap_or_else(|| APP_DEFAULTS.splash_color.into()),
                )?,
                base_size: splash.base_size,
                tint: splash
                    .tint
                    .map(|c| colour("app.splash.tint", c))
                    .transpose()?,
            }),
        };

        let min_sdk = raw.android.min_sdk.unwrap_or(ANDROID_DEFAULTS.min_sdk);
        let target_sdk = raw
            .android
            .target_sdk
            .unwrap_or(ANDROID_DEFAULTS.target_sdk);
        if min_sdk < LOWEST_MIN_SDK {
            return Err(CliError::MinSdkTooLow {
                min_sdk,
                lowest: LOWEST_MIN_SDK,
            });
        }
        if target_sdk < min_sdk {
            return Err(CliError::TargetBelowMin {
                min_sdk,
                target_sdk,
            });
        }
        let abis = lookup(
            raw.android.abis,
            ANDROID_DEFAULTS.abis,
            &ABIS,
            |a| a.name,
            CliError::NoAbis,
            CliError::UnknownAbi,
        )?;
        let version_code = raw.android.version_code;
        if let Some(code) = version_code {
            // Checked here too, so a bad value fails before any build.
            version::version_code(Some(code), "")?;
        }
        let release = match raw.android.release {
            None => None,
            Some(release) => Some(ReleaseKey {
                keystore: PathBuf::from(
                    release
                        .keystore
                        .ok_or(CliError::ReleaseKeyIncomplete("keystore"))?,
                ),
                key_alias: release
                    .key_alias
                    .ok_or(CliError::ReleaseKeyIncomplete("key_alias"))?,
            }),
        };

        let min_ios = raw
            .ios
            .min_ios
            .unwrap_or_else(|| IOS_DEFAULTS.min_ios.to_string());
        match ios_major(&min_ios) {
            None => return Err(CliError::BadMinIos(min_ios)),
            Some(major) if major < LOWEST_MIN_IOS => {
                return Err(CliError::MinIosTooLow {
                    min_ios,
                    lowest: LOWEST_MIN_IOS,
                });
            }
            Some(_) => {}
        }
        let team = raw.ios.team;
        if let Some(team) = team.as_ref().filter(|t| !is_team_id(t)) {
            return Err(CliError::BadTeam(team.clone()));
        }

        let background = raw
            .web
            .background
            .unwrap_or_else(|| WEB_DEFAULTS.background.into());
        if hex_rgb(&background).is_none() {
            return Err(CliError::BadColour {
                key: "web.background",
                value: background,
            });
        }
        let web = Web {
            title: raw.web.title.unwrap_or_else(|| raw.app.name.clone()),
            background,
            index: raw.web.index.map(PathBuf::from),
            assets: raw
                .web
                .assets
                .unwrap_or_default()
                .into_iter()
                .map(PathBuf::from)
                .collect(),
        };

        let archs = lookup(
            raw.macos.archs,
            MACOS_DEFAULTS.archs,
            &ARCHS,
            |a| a.name,
            CliError::NoArchs,
            CliError::UnknownArch,
        )?;

        let sign = match (
            raw.macos.codesign.unwrap_or(MACOS_DEFAULTS.codesign),
            raw.macos.signing_identity,
            raw.macos.entitlements,
        ) {
            (false, Some(_), _) => return Err(CliError::SignConflict),
            (_, None, Some(_)) => return Err(CliError::EntitlementsNeedIdentity),
            (true, Some(identity), _) if identity.is_empty() || identity == "-" => {
                return Err(CliError::BadSigningIdentity(identity));
            }
            (true, Some(identity), entitlements) => Sign::DeveloperId {
                identity,
                entitlements: entitlements.map(PathBuf::from),
            },
            (true, None, None) => Sign::AdHoc,
            (false, None, None) => Sign::Unsigned,
        };
        let notarize = match raw.macos.notarize.map(|n| n.keychain_profile) {
            None => None,
            Some(None) => return Err(CliError::NoKeychainProfile),
            Some(Some(profile)) if profile.is_empty() => return Err(CliError::NoKeychainProfile),
            Some(Some(profile)) => Some(profile),
        };
        if notarize.is_some() && !matches!(sign, Sign::DeveloperId { .. }) {
            return Err(CliError::NotarizeNeedsIdentity);
        }

        let shot = Shot {
            weston: raw.shot.weston.map(PathBuf::from),
            size: raw.shot.size.unwrap_or(SHOT_DEFAULTS.size),
            scale: match raw.shot.scale {
                None => SHOT_DEFAULTS.scale,
                // Weston's output scale is an integer (wl_output.scale).
                Some(scale) if scale.fract() != 0.0 && scale.is_finite() && scale > 0.0 => {
                    return Err(CliError::ShotScale(scale));
                }
                Some(scale)
                    if scale.is_finite() && scale >= 1.0 && scale <= f64::from(u32::MAX) =>
                {
                    scale as u32
                }
                Some(_) => return Err(CliError::ShotSize),
            },
        };
        if shot.size.contains(&0) {
            return Err(CliError::ShotSize);
        }

        // The tracking prompt's text is a plugin's or the app's Info.plist key: ios.rs checks it with the plugins.
        let privacy =
            Privacy::load(&privacy::flatten(&raw.privacy), true).map_err(CliError::BadPrivacy)?;
        let widgets = raw
            .widgets
            .into_iter()
            .map(HomeScreenWidgetToml::check)
            .collect::<Result<Vec<_>, _>>()?;
        let controls = raw
            .controls
            .into_iter()
            .map(ControlToml::check)
            .collect::<Result<Vec<_>, _>>()?;
        // Generated files and manifest entries are named by id: a duplicate would
        // overwrite the first's files and emit the entry twice.
        if let Some(widget) = widgets
            .iter()
            .enumerate()
            .find_map(|(i, w)| widgets[..i].iter().any(|o| o.id == w.id).then_some(w))
        {
            return Err(CliError::BadWidget {
                id: widget.id.clone(),
                reason: "id already used by another [[widgets]]".into(),
            });
        }
        if let Some(control) = controls
            .iter()
            .enumerate()
            .find_map(|(i, c)| controls[..i].iter().any(|o| o.id == c.id).then_some(c))
        {
            return Err(CliError::BadControl {
                id: control.id.clone(),
                reason: "id already used by another [[controls]]".into(),
            });
        }
        let file_types = raw
            .app
            .file_types
            .into_iter()
            .map(|t| crate::file_types::FileType::new(t.name, t.extensions, t.mime_types, t.editor))
            .collect::<Result<Vec<_>, _>>()?;
        // Distinct names can slugify to one type id ("My Note" and "My-Note").
        if let Some(kind) = file_types.iter().enumerate().find_map(|(i, t)| {
            file_types[..i]
                .iter()
                .any(|o| o.slug() == t.slug())
                .then_some(t)
        }) {
            return Err(CliError::BadFileType(format!(
                "{:?}: another file type already has this type id",
                kind.name
            )));
        }

        Ok(Config {
            name: raw.app.name,
            id: raw.app.id,
            icon,
            splash,
            version,
            assets: raw.app.assets.map(PathBuf::from),
            file_types,
            android: Android {
                min_sdk,
                target_sdk,
                abis,
                version_code,
                release,
                firebase: raw.android.firebase,
            },
            ios: Ios { min_ios, team },
            web,
            macos: Macos {
                touch_native: raw
                    .macos
                    .touch_native
                    .unwrap_or(MACOS_DEFAULTS.touch_native),
                archs,
                sign,
                notarize,
                dmg: raw.macos.dmg.unwrap_or(MACOS_DEFAULTS.dmg),
            },
            windows: Windows {
                identity_name: raw.windows.identity_name,
                publisher: raw.windows.publisher,
                publisher_display_name: raw.windows.publisher_display_name,
                store_product_id: raw.windows.store_product_id,
                wns_app_id: raw.windows.wns_app_id,
                wns_remote_id: raw.windows.wns_remote_id,
            },
            privacy,
            shot,
            widgets,
            controls,
        })
    }

    /// `app.version`, else `package_version` (the Cargo package's): what every platform's version fields come from
    /// (version.rs).
    pub fn version<'a>(&'a self, package_version: &'a str) -> &'a str {
        self.version.as_deref().unwrap_or(package_version)
    }
}

/// toml's error quotes the line it fails on; when the file mentions a password anywhere, only the message and line
/// number are shown, so a password typed into parallax.toml never reaches the terminal or a CI log.
fn syntax_error(text: &str, error: toml::de::Error) -> CliError {
    match text.to_ascii_lowercase().contains("password") {
        false => CliError::ConfigSyntax(error.to_string()),
        true => {
            let before = error
                .span()
                .and_then(|span| text.get(..span.start))
                .unwrap_or("");
            let line = before.matches('\n').count() + 1;
            CliError::ConfigSyntax(format!("line {line}: {}", error.message()))
        }
    }
}

/// The dotted path of the first key, in any table, whose name holds `password` (any case).
fn password_key(table: &toml::Table, at: &str) -> Option<String> {
    table.iter().find_map(|(key, value)| {
        let path = match at {
            "" => key.clone(),
            at => format!("{at}.{key}"),
        };
        if key.to_ascii_lowercase().contains("password") {
            return Some(path);
        }
        match value {
            toml::Value::Table(table) => password_key(table, &path),
            toml::Value::Array(items) => items.iter().find_map(|item| match item {
                toml::Value::Table(table) => password_key(table, &path),
                _ => None,
            }),
            _ => None,
        }
    })
}

/// The major version of `17`, `17.0` or `17.0.1`; `None` if the string is not an iOS version.
fn ios_major(version: &str) -> Option<u32> {
    let parts: Vec<&str> = version.split('.').collect();
    let numeric = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    match parts.len() <= 3 && parts.iter().all(numeric) {
        true => parts[0].parse().ok(),
        false => None,
    }
}

/// Apple team ids are ten upper-case letters and digits (developer.apple.com → Account → Membership details).
fn is_team_id(team: &str) -> bool {
    team.len() == 10
        && team
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// CSS hex colour: `#` then 3 or 6 hex digits (it lands in CSS and the manifest unescaped); `#abc` is `#aabbcc`.
fn hex_rgb(colour: &str) -> Option<Rgb> {
    let hex = colour.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok();
    let mut rgb = [0; 3];
    for (channel, value) in rgb.iter_mut().enumerate() {
        *value = match hex.len() {
            3 => digit(channel)? * 17,
            6 => digit(channel * 2)? * 16 + digit(channel * 2 + 1)?,
            _ => return None,
        };
    }
    Some(rgb)
}

/// Characters a macOS file name refuses: `/`, and `:` (Finder's `/`).
pub const MACOS_FILE_NAME_REFUSED: &[char] = &['/', ':'];
/// Characters a Windows file name refuses.
pub const WINDOWS_FILE_NAME_REFUSED: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// `app.name` as a file name (the macOS `.app`, the `.msix`): empty, a leading `.` (hidden, and
/// `..` climbs out of the build directory), a `refused` character or a control character is an error.
pub fn app_name_as_file_name<'a>(name: &'a str, refused: &[char]) -> Result<&'a str, CliError> {
    match name.is_empty()
        || name.starts_with('.')
        || name.contains(refused)
        || name.chars().any(char::is_control)
    {
        true => Err(CliError::BadBundleName(name.to_string())),
        false => Ok(name),
    }
}

/// Android's rule: two or more dot-separated segments, each a letter followed by letters, digits or `_`.
fn is_application_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|s| {
            s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARM64: &Abi = &ABIS[0];
    const ARMV7: &Abi = &ABIS[1];
    const X86: &Abi = &ABIS[2];
    const X86_64: &Abi = &ABIS[3];
    const ARM64_MAC: &Arch = &ARCHS[0];
    const X86_64_MAC: &Arch = &ARCHS[1];

    fn config(min_sdk: u32, target_sdk: u32, abis: &[&'static Abi]) -> Config {
        Config {
            name: "Hello".into(),
            id: "io.github.xuckless.parallax.hello".into(),
            icon: None,
            splash: None,
            version: None,
            assets: None,
            file_types: Vec::new(),
            android: Android {
                min_sdk,
                target_sdk,
                abis: abis.to_vec(),
                version_code: None,
                release: None,
                firebase: None,
            },
            ios: Ios {
                min_ios: "17.0".into(),
                team: None,
            },
            web: web("Hello", "#ffffff"),
            macos: macos(false, &[ARM64_MAC], true),
            windows: Windows::default(),
            privacy: Privacy::default(),
            shot: Shot {
                weston: None,
                size: SHOT_DEFAULTS.size,
                scale: SHOT_DEFAULTS.scale,
            },
            widgets: Vec::new(),
            controls: Vec::new(),
        }
    }

    fn ios(min_ios: &str, team: Option<&str>) -> Config {
        Config {
            ios: Ios {
                min_ios: min_ios.into(),
                team: team.map(String::from),
            },
            ..config(28, 36, &[ARM64, X86_64])
        }
    }

    fn web(title: &str, background: &str) -> Web {
        Web {
            title: title.into(),
            background: background.into(),
            index: None,
            assets: Vec::new(),
        }
    }

    fn macos(touch_native: bool, archs: &[&'static Arch], codesign: bool) -> Macos {
        Macos {
            touch_native,
            archs: archs.to_vec(),
            sign: if codesign {
                Sign::AdHoc
            } else {
                Sign::Unsigned
            },
            notarize: None,
            dmg: false,
        }
    }

    const DEV_ID: &str = "Developer ID Application: Jane Doe (ABCDE12345)";

    /// `[macos]` signed with `DEV_ID`, the rest default.
    fn developer_id(entitlements: Option<&str>, notarize: Option<&str>, dmg: bool) -> Config {
        Config {
            macos: Macos {
                sign: Sign::DeveloperId {
                    identity: DEV_ID.into(),
                    entitlements: entitlements.map(PathBuf::from),
                },
                notarize: notarize.map(String::from),
                dmg,
                ..macos(false, &[ARM64_MAC], true)
            },
            ..config(28, 36, &[ARM64, X86_64])
        }
    }

    const APP: &str = "[app]\nname = \"Hello\"\nid = \"io.github.xuckless.parallax.hello\"\n";

    #[test]
    fn parse_table() {
        let cases: Vec<(&str, String, Result<Config, &str>)> = vec![
            (
                "defaults when [android] is absent",
                APP.into(),
                Ok(config(28, 36, &[ARM64, X86_64])),
            ),
            (
                "every key set",
                format!(
                    "{APP}[android]\nmin_sdk = 30\ntarget_sdk = 37\nabis = [\"x86_64\", \"armeabi-v7a\", \"x86\"]\n"
                ),
                Ok(config(30, 37, &[X86_64, ARMV7, X86])),
            ),
            (
                "one key set, rest default",
                format!("{APP}[android]\ntarget_sdk = 37\n"),
                Ok(config(28, 37, &[ARM64, X86_64])),
            ),
            (
                "icon set",
                format!("{APP}icon = \"../../assets/icon.svg\"\n"),
                Ok(Config {
                    icon: Some(Icon::Svg("../../assets/icon.svg".into())),
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "icon not a string",
                format!("{APP}icon = 1\n"),
                Err("ConfigSyntax"),
            ),
            (
                "missing [app]",
                "[android]\nmin_sdk = 28\n".into(),
                Err("ConfigSyntax"),
            ),
            (
                "missing app.id",
                "[app]\nname = \"Hello\"\n".into(),
                Err("ConfigSyntax"),
            ),
            (
                "unknown key in [app]",
                format!("{APP}lib = \"hello\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "unknown key in [android]",
                format!("{APP}[android]\nmin_api = 28\n"),
                Err("ConfigSyntax"),
            ),
            (
                "unknown table",
                format!("{APP}[tvos]\n"),
                Err("ConfigSyntax"),
            ),
            (
                "empty [ios] takes the defaults",
                format!("{APP}[ios]\n"),
                Ok(ios("17.0", None)),
            ),
            (
                "ios team and min_ios set",
                format!("{APP}[ios]\nteam = \"ABCDE12345\"\nmin_ios = \"18.2\"\n"),
                Ok(ios("18.2", Some("ABCDE12345"))),
            ),
            (
                "min_ios major only",
                format!("{APP}[ios]\nmin_ios = \"26\"\n"),
                Ok(ios("26", None)),
            ),
            (
                "min_ios below 17",
                format!("{APP}[ios]\nmin_ios = \"16.4\"\n"),
                Err("MinIosTooLow"),
            ),
            (
                "min_ios not a version",
                format!("{APP}[ios]\nmin_ios = \"17.x\"\n"),
                Err("BadMinIos"),
            ),
            (
                "min_ios empty part",
                format!("{APP}[ios]\nmin_ios = \"17.\"\n"),
                Err("BadMinIos"),
            ),
            (
                "team lower case",
                format!("{APP}[ios]\nteam = \"abcde12345\"\n"),
                Err("BadTeam"),
            ),
            (
                "team too short",
                format!("{APP}[ios]\nteam = \"ABCDE1234\"\n"),
                Err("BadTeam"),
            ),
            (
                "unknown key in [ios]",
                format!("{APP}[ios]\nprofile = \"dev\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "every [web] key set",
                format!(
                    "{APP}[web]\ntitle = \"Hi\"\nbackground = \"#102030\"\nindex = \"web/index.html\"\nassets = [\"frame.html\"]\n"
                ),
                Ok(Config {
                    web: Web {
                        index: Some("web/index.html".into()),
                        assets: vec!["frame.html".into()],
                        ..web("Hi", "#102030")
                    },
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "short web.background",
                format!("{APP}[web]\nbackground = \"#fff\"\n"),
                Ok(Config {
                    web: web("Hello", "#fff"),
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "web.background without #",
                format!("{APP}[web]\nbackground = \"ffffff\"\n"),
                Err("BadColour"),
            ),
            (
                "web.background a CSS name",
                format!("{APP}[web]\nbackground = \"red\"\n"),
                Err("BadColour"),
            ),
            (
                "web.background four digits",
                format!("{APP}[web]\nbackground = \"#ffff\"\n"),
                Err("BadColour"),
            ),
            (
                "unknown key in [web]",
                format!("{APP}[web]\nport = 8080\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] every key set",
                format!(
                    "{APP}[macos]\ntouch_native = true\narchs = [\"arm64\", \"x86_64\"]\ncodesign = false\n"
                ),
                Ok(Config {
                    macos: macos(true, &[ARM64_MAC, X86_64_MAC], false),
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] touch_native only, rest default",
                format!("{APP}[macos]\ntouch_native = true\n"),
                Ok(Config {
                    macos: macos(true, &[ARM64_MAC], true),
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] unknown key",
                format!("{APP}[macos]\nsign = true\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] touch_native not a bool",
                format!("{APP}[macos]\ntouch_native = \"yes\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "[macos] empty archs",
                format!("{APP}[macos]\narchs = []\n"),
                Err("NoArchs"),
            ),
            (
                "[macos] unknown arch",
                format!("{APP}[macos]\narchs = [\"aarch64\"]\n"),
                Err("UnknownArch"),
            ),
            (
                "[macos] Developer ID",
                format!("{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\n"),
                Ok(developer_id(None, None, false)),
            ),
            (
                "[macos] Developer ID, entitlements, notarize, dmg",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nentitlements = \"macos/app.entitlements\"\nnotarize = {{ keychain_profile = \"notary\" }}\ndmg = true\n"
                ),
                Ok(developer_id(
                    Some("macos/app.entitlements"),
                    Some("notary"),
                    true,
                )),
            ),
            (
                "[macos] dmg, ad-hoc",
                format!("{APP}[macos]\ndmg = true\n"),
                Ok(Config {
                    macos: Macos {
                        dmg: true,
                        ..macos(false, &[ARM64_MAC], true)
                    },
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "[macos] codesign = false with an identity",
                format!("{APP}[macos]\ncodesign = false\nsigning_identity = \"{DEV_ID}\"\n"),
                Err("SignConflict"),
            ),
            (
                "[macos] entitlements without an identity",
                format!("{APP}[macos]\nentitlements = \"app.entitlements\"\n"),
                Err("EntitlementsNeedIdentity"),
            ),
            (
                "[macos] identity \"-\" (ad-hoc is the default)",
                format!("{APP}[macos]\nsigning_identity = \"-\"\n"),
                Err("BadSigningIdentity"),
            ),
            (
                "[macos] empty identity",
                format!("{APP}[macos]\nsigning_identity = \"\"\n"),
                Err("BadSigningIdentity"),
            ),
            (
                "[macos] notarize without an identity",
                format!("{APP}[macos]\nnotarize = {{ keychain_profile = \"notary\" }}\n"),
                Err("NotarizeNeedsIdentity"),
            ),
            (
                "[macos] notarize without a profile",
                format!("{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{}}\n"),
                Err("NoKeychainProfile"),
            ),
            (
                "[macos] notarize with an empty profile",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{ keychain_profile = \"\" }}\n"
                ),
                Err("NoKeychainProfile"),
            ),
            (
                "[macos] notarize with credentials",
                format!(
                    "{APP}[macos]\nsigning_identity = \"{DEV_ID}\"\nnotarize = {{ keychain_profile = \"n\", apple_id = \"x\" }}\n"
                ),
                Err("ConfigSyntax"),
            ),
            (
                "wrong type",
                format!("{APP}[android]\nmin_sdk = \"28\"\n"),
                Err("ConfigSyntax"),
            ),
            (
                "one-segment id",
                "[app]\nname = \"Hello\"\nid = \"hello\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "id segment starts with digit",
                "[app]\nname = \"H\"\nid = \"io.1hello\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "id with dash",
                "[app]\nname = \"H\"\nid = \"io.hello-world\"\n".into(),
                Err("BadAppId"),
            ),
            (
                "min_sdk below 28",
                format!("{APP}[android]\nmin_sdk = 27\n"),
                Err("MinSdkTooLow"),
            ),
            (
                "target below min",
                format!("{APP}[android]\nmin_sdk = 30\ntarget_sdk = 29\n"),
                Err("TargetBelowMin"),
            ),
            (
                "empty abis",
                format!("{APP}[android]\nabis = []\n"),
                Err("NoAbis"),
            ),
            (
                "version and version_code",
                format!("{APP}version = \"2.3.1\"\n[android]\nversion_code = 42\n"),
                Ok(Config {
                    version: Some("2.3.1".into()),
                    android: Android {
                        version_code: Some(42),
                        ..config(28, 36, &[ARM64, X86_64]).android
                    },
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "empty version",
                format!("{APP}version = \"\"\n"),
                Err("EmptyVersion"),
            ),
            (
                "version_code 0",
                format!("{APP}[android]\nversion_code = 0\n"),
                Err("VersionCodeOutOfRange"),
            ),
            (
                "version_code above Play's limit",
                format!("{APP}[android]\nversion_code = 2100000001\n"),
                Err("VersionCodeOutOfRange"),
            ),
            (
                "release key",
                format!(
                    "{APP}[android.release]\nkeystore = \"keys/upload.jks\"\nkey_alias = \"upload\"\n"
                ),
                Ok(Config {
                    android: Android {
                        release: Some(ReleaseKey {
                            keystore: "keys/upload.jks".into(),
                            key_alias: "upload".into(),
                        }),
                        ..config(28, 36, &[ARM64, X86_64]).android
                    },
                    ..config(28, 36, &[ARM64, X86_64])
                }),
            ),
            (
                "release key without alias",
                format!("{APP}[android.release]\nkeystore = \"upload.jks\"\n"),
                Err("ReleaseKeyIncomplete"),
            ),
            (
                "release key without keystore",
                format!("{APP}[android.release]\nkey_alias = \"upload\"\n"),
                Err("ReleaseKeyIncomplete"),
            ),
            (
                "password in parallax.toml is rejected",
                format!(
                    "{APP}[android.release]\nkeystore = \"k.jks\"\nkey_alias = \"u\"\npassword = \"x\"\n"
                ),
                Err("PasswordInConfig"),
            ),
            (
                "unknown abi",
                format!("{APP}[android]\nabis = [\"mips\"]\n"),
                Err("UnknownAbi"),
            ),
        ];
        for (name, text, want) in cases {
            let got = Config::parse(&text).map_err(|e| e.variant());
            assert_eq!(got, want.map_err(String::from), "{name}");
        }
    }

    #[test]
    fn password_never_echoed_table() {
        // (row name, parallax.toml, expected error variant, text the message must hold). The password is `hunter2`;
        // no message may show it.
        let cases = [
            (
                "store_password in [android.release]",
                format!(
                    "{APP}[android.release]\nkeystore = \"k.jks\"\nkey_alias = \"u\"\nstore_password = \"hunter2\"\n"
                ),
                "PasswordInConfig",
                "android.release.store_password",
            ),
            (
                "key_password in [android]",
                format!("{APP}[android]\nKey_Password = \"hunter2\"\n"),
                "PasswordInConfig",
                "android.Key_Password",
            ),
            (
                "password in [app]",
                "[app]\nname = \"H\"\nid = \"a.b\"\npassword = \"hunter2\"\n".to_string(),
                "PasswordInConfig",
                "app.password",
            ),
            (
                "password in an unknown table",
                format!("{APP}[signing]\npassword = \"hunter2\"\n"),
                "PasswordInConfig",
                "signing.password",
            ),
            (
                "password in an array of tables",
                format!("{APP}[[keys]]\npassword = \"hunter2\"\n"),
                "PasswordInConfig",
                "keys.password",
            ),
            (
                "syntax error on a password line",
                format!("{APP}[android.release]\npassword = \"hunter2\n"),
                "ConfigSyntax",
                "line 5",
            ),
            (
                "syntax error after a password line",
                format!("{APP}[android.release]\nkeystore_password = \"hunter2\"\nkey_alias = \n"),
                "ConfigSyntax",
                "line 6",
            ),
        ];
        for (name, text, variant, holds) in cases {
            let (got, message) = match Config::parse(&text) {
                Ok(_) => ("parsed".to_string(), String::new()),
                Err(e) => (e.variant(), e.to_string()),
            };
            assert_eq!(got, variant, "{name}: {message}");
            assert!(message.contains(holds), "{name}: {message}");
            assert!(!message.contains("hunter2"), "{name}: {message}");
        }
    }
}
