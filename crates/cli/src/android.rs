//! `cargo parallax run android` / `build android`: NDK build of the app's cdylib, a generated Gradle project, then adb
//! install and launch (`run`) or the APK / App Bundle alone (`build`, release-signed with `--release`). Step by step in
//! docs/cli-android.md and docs/cli-android-release.md. Decisions are pure functions over plain values; `command` and
//! `package` are the thin shell.
//! `build android --native-islands-package` makes an AAR of the app's islands instead (docs/native-islands-android.md),
//! as Flutter's `build aar` does: a Maven repository in a directory, the host app's Gradle takes it from there.
//! Task naming and the install retry are ported from flutter/flutter packages/flutter_tools/lib/src/android/gradle.dart
//! and android_device.dart @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

use std::ffi::OsStr;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo::{App, Profile, capture, spawn_error, step};
use crate::config::Config;
use crate::error::CliError;
use crate::splash::Splash;
use crate::template::{self, render, write, xml_escape};
use crate::{Verb, home_screen_widgets, icon, plugin, version};

/// One Android ABI. `clang_target` is the NDK's clang prefix (it differs from the Rust target only for armv7).
#[derive(Debug, PartialEq)]
pub struct Abi {
    /// Name in `parallax.toml` and in `jniLibs/<name>/`.
    pub name: &'static str,
    pub rust_target: &'static str,
    pub clang_target: &'static str,
}

/// ABI → Rust target → NDK clang. To add an ABI: add a row (and `rustup target add` its Rust target).
pub const ABIS: [Abi; 4] = [
    Abi {
        name: "arm64-v8a",
        rust_target: "aarch64-linux-android",
        clang_target: "aarch64-linux-android",
    },
    Abi {
        name: "armeabi-v7a",
        rust_target: "armv7-linux-androideabi",
        clang_target: "armv7a-linux-androideabi",
    },
    Abi {
        name: "x86",
        rust_target: "i686-linux-android",
        clang_target: "i686-linux-android",
    },
    Abi {
        name: "x86_64",
        rust_target: "x86_64-linux-android",
        clang_target: "x86_64-linux-android",
    },
];

/// The machine running the build, as the NDK and SDK lay out their binaries.
pub struct Host {
    /// `std::env::consts::OS`.
    pub os: &'static str,
    /// Directory under the NDK's `toolchains/llvm/prebuilt/`; the NDK ships x86_64 host binaries only.
    ndk_tag: &'static str,
    /// Suffix of the NDK's per-API clang wrappers (`.cmd` scripts on Windows).
    clang_suffix: &'static str,
    /// Suffix of real executables (`llvm-ar`, `adb`).
    exe_suffix: &'static str,
}

/// Host OS → NDK and SDK binary layout. To add a host: add a row.
pub const HOSTS: [Host; 3] = [
    Host {
        os: "linux",
        ndk_tag: "linux-x86_64",
        clang_suffix: "",
        exe_suffix: "",
    },
    Host {
        os: "macos",
        ndk_tag: "darwin-x86_64",
        clang_suffix: "",
        exe_suffix: "",
    },
    Host {
        os: "windows",
        ndk_tag: "windows-x86_64",
        clang_suffix: ".cmd",
        exe_suffix: ".exe",
    },
];

/// The launcher Activity, shipped as Java by the parallax-android crate.
const ACTIVITY: &str = "io.github.xuckless.parallax.ParallaxActivity";

/// The crate whose Java (declared in its `[package.metadata.parallax.android]`, like any plugin's) holds the Activity
/// and the ported Flutter embedding.
const ANDROID_CRATE: &str = "parallax-android";

enum Content {
    Text(&'static str),
    Binary(&'static [u8]),
}

/// Files of the generated Gradle project, written fresh every run. `{{key}}` in text files is filled from
/// `project_vars`. To add a file: put it under `templates/android/` and add a row.
const PROJECT_FILES: [(&str, Content); 7] = [
    (
        "settings.gradle",
        Content::Text(include_str!("../templates/android/settings.gradle")),
    ),
    (
        "build.gradle",
        Content::Text(include_str!("../templates/android/build.gradle")),
    ),
    (
        "gradle.properties",
        Content::Text(include_str!("../templates/android/gradle.properties")),
    ),
    (
        "proguard-rules.pro",
        Content::Text(include_str!("../templates/android/proguard-rules.pro")),
    ),
    (
        "src/main/AndroidManifest.xml",
        Content::Text(include_str!("../templates/android/AndroidManifest.xml")),
    ),
    (
        "gradle/wrapper/gradle-wrapper.properties",
        Content::Text(include_str!(
            "../templates/android/gradle/wrapper/gradle-wrapper.properties"
        )),
    ),
    // Gradle 9.8.2's wrapper, sha256 3b8a2577…ce68e98 (services.gradle.org/distributions/gradle-9.8.2-wrapper.jar.sha256).
    (
        "gradle/wrapper/gradle-wrapper.jar",
        Content::Binary(include_bytes!(
            "../templates/android/gradle/wrapper/gradle-wrapper.jar"
        )),
    ),
];

/// What a library has instead of the app's own file of that name; the rest of `PROJECT_FILES` is the same.
const LIBRARY_FILES: [(&str, Content); 2] = [
    (
        "build.gradle",
        Content::Text(include_str!("../templates/library/android/build.gradle")),
    ),
    (
        "src/main/AndroidManifest.xml",
        Content::Text(include_str!(
            "../templates/library/android/AndroidManifest.xml"
        )),
    ),
];

/// The facade's composable, relative to the `parallax` crate: a library's only.
const ISLAND_KOTLIN: &str = "android/kotlin";

/// What Compose adds to build.gradle, only when a plugin asks (`android.compose`): `{{key}}` → lines. The compiler
/// plugin's version is that of the Kotlin AGP brings (AGP 9.3.1's pom: kotlin-gradle-plugin 2.2.10); the BOM is the
/// last one that compiles against API 36, the default `target_sdk` (from 2026.08 Compose wants 37). `ui` holds
/// ComposeView; plugins name other Compose libraries without a version (`androidx.compose.material3:material3`).
const COMPOSE: [(&str, &str); 3] = [
    (
        "compose_plugin",
        "    id 'org.jetbrains.kotlin.plugin.compose' version '2.2.10'\n",
    ),
    ("compose_feature", "    buildFeatures.compose = true\n"),
    (
        "compose_dependencies",
        "    implementation platform('androidx.compose:compose-bom:2026.06.01')\n    implementation 'androidx.compose.ui:ui'\n",
    ),
];

/// What Gradle packages the app as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Package {
    /// Installs on a device; `--apk` for release is a signed universal APK.
    Apk,
    /// Android App Bundle, what Google Play takes.
    Aab,
    /// The app's native islands for someone else's app: a Maven repository with an AAR.
    NativeIslands,
}

/// One `run android` / `build android` invocation, from its flags.
#[derive(Debug, PartialEq)]
struct Args {
    profile: Profile,
    package: Package,
    /// `run` only.
    device: Option<String>,
}

/// `run android [--release] [--device <serial>]`, `build android [--release] [--apk|--aab|--native-islands-package]`.
fn parse_args(verb: Verb, flags: &[String]) -> Result<Args, CliError> {
    let mut profile = Profile::Debug;
    let mut package = None;
    let mut device = None;
    let mut rest = flags.iter();
    while let Some(flag) = rest.next() {
        let picked = match (verb, flag.as_str()) {
            (_, "--release") => {
                profile = Profile::Release;
                None
            }
            (Verb::Run, "--device") => {
                let serial = rest
                    .next()
                    .ok_or_else(|| CliError::Usage("--device needs a serial".into()))?;
                device = Some(serial.clone());
                None
            }
            (Verb::Build, "--apk") => Some(Package::Apk),
            (Verb::Build, "--aab") => Some(Package::Aab),
            (Verb::Build, "--native-islands-package") => Some(Package::NativeIslands),
            (_, other) => return Err(CliError::Usage(format!("unknown argument {other:?}"))),
        };
        if let Some(picked) = picked {
            if package.is_some_and(|p| p != picked) {
                return Err(CliError::Usage(
                    "pick one of --apk, --aab and --native-islands-package".into(),
                ));
            }
            package = Some(picked);
        }
    }
    // `run` installs an APK. `build` makes what Google Play takes for a release, an App Bundle, and an APK for debug.
    let package = package.unwrap_or(match (verb, profile) {
        (Verb::Build, Profile::Release) => Package::Aab,
        (Verb::Build, Profile::Debug) | (Verb::Run, _) => Package::Apk,
    });
    Ok(Args {
        profile,
        package,
        device,
    })
}

/// How Gradle signs the package.
enum Signing {
    /// AGP's debug key (`~/.android/debug.keystore`): installs anywhere, never accepted by a store.
    Debug,
    /// The host app signs its own package; a library has no key.
    Host,
    /// The app's own key from `[android.release]`, checked with keytool before the build.
    Release(Passwords),
}

/// Environment variables the passwords come from, and that the signing Gradle run reads them from (build.gradle).
const KEYSTORE_PASSWORD_ENV: &str = "PARALLAX_KEYSTORE_PASSWORD";
const KEY_PASSWORD_ENV: &str = "PARALLAX_KEY_PASSWORD";

/// No `Debug`: never printed, never written to a file; it reaches keytool and Gradle only through their environment.
struct Passwords {
    keystore: String,
    key: String,
}

/// The keystore password from its env var, else from `prompt` (a terminal is attached); the key password from its
/// env var, else the keystore's (keytool's PKCS12 keystores have one password for both).
fn passwords(
    env: impl Fn(&str) -> Option<String>,
    prompt: Option<impl FnOnce() -> std::io::Result<String>>,
) -> Result<Passwords, CliError> {
    let keystore = match (env(KEYSTORE_PASSWORD_ENV), prompt) {
        (Some(password), _) => password,
        (None, Some(prompt)) => prompt().map_err(|source| CliError::Io {
            path: "/dev/tty".into(),
            source,
        })?,
        (None, None) => return Err(CliError::NoPassword),
    };
    if keystore.is_empty() {
        return Err(CliError::EmptyPassword {
            what: "keystore",
            fix: "Set PARALLAX_KEYSTORE_PASSWORD to the keystore's password, or unset it and type it when asked",
        });
    }
    let key = env(KEY_PASSWORD_ENV).unwrap_or_else(|| keystore.clone());
    if key.is_empty() {
        return Err(CliError::EmptyPassword {
            what: "key",
            fix: "Set PARALLAX_KEY_PASSWORD to the key's password, or unset it to use the keystore's",
        });
    }
    Ok(Passwords { keystore, key })
}

/// Builds the error from the keystore path and the key alias.
type KeytoolError = fn(&Path, &str) -> CliError;

/// keytool's failure text → the error shown. To add a case: add a row with a phrase keytool prints for it.
const KEYTOOL_ERRORS: [(&str, KeytoolError); 2] = [
    ("password was incorrect", |keystore, _| {
        CliError::WrongKeystorePassword(keystore.to_path_buf())
    }),
    ("does not exist", |keystore, alias| {
        CliError::AliasNotInKeystore {
            alias: alias.to_string(),
            keystore: keystore.to_path_buf(),
        }
    }),
];

fn keytool_error(output: &str, keystore: &Path, alias: &str) -> CliError {
    KEYTOOL_ERRORS
        .iter()
        .find(|(phrase, _)| output.contains(phrase))
        .map(|(_, error)| error(keystore, alias))
        .unwrap_or_else(|| CliError::KeystoreUnreadable {
            keystore: keystore.to_path_buf(),
            message: output.trim().to_string(),
        })
}

/// Debug: AGP's debug key. Release: the configured key, its passwords asked for and checked (keytool opens the
/// keystore and finds the alias) before the long build, so a typo fails in a second.
fn signing(
    app_dir: &Path,
    config: &Config,
    profile: Profile,
    host: &Host,
) -> Result<Signing, CliError> {
    let key = match profile {
        Profile::Debug => return Ok(Signing::Debug),
        Profile::Release => config
            .android
            .release
            .as_ref()
            .ok_or(CliError::ReleaseNotConfigured)?,
    };
    let keystore = app_dir.join(&key.keystore);
    if !keystore.is_file() {
        return Err(CliError::KeystoreMissing(keystore));
    }
    let prompt = std::io::stdin()
        .is_terminal()
        .then_some(|| rpassword::prompt_password("cargo parallax: keystore password: "));
    let passwords = passwords(|var| std::env::var(var).ok(), prompt)?;
    let mut keytool = Command::new(jdk_tool(host, "keytool"));
    keytool
        .args(["-list", "-keystore"])
        .arg(&keystore)
        .args([
            "-alias",
            &key.key_alias,
            "-storepass:env",
            KEYSTORE_PASSWORD_ENV,
        ])
        .env(KEYSTORE_PASSWORD_ENV, &passwords.keystore);
    let out = keytool
        .output()
        .map_err(|e| spawn_error(&keytool, JAVA_FIX, e))?;
    match out.status.success() {
        true => Ok(Signing::Release(passwords)),
        false => {
            let text = [out.stdout, out.stderr].concat();
            Err(keytool_error(
                &String::from_utf8_lossy(&text),
                &keystore,
                &key.key_alias,
            ))
        }
    }
}

/// What `package` needs to know about the app crate, from `cargo metadata`.
struct AppCrate {
    package: String,
    /// `app.version`, else the package's.
    version: String,
    /// `android.version_code`, else the version's build number (version.rs).
    version_code: u32,
    lib: String,
    /// Every plugin's Android part, parallax-android's Java and keep rules among them (plugin.rs).
    native: plugin::Android,
}

/// The Android tools `doctor`'s rows ask about.
pub enum Tool {
    Sdk,
    Ndk,
    Adb,
    Jdk,
}

/// One of [`Tool`]s found or not, for `doctor`'s rows: what was found, or why not.
pub fn probe(tool: Tool) -> Result<String, String> {
    let sdk = || Sdk::find().map_err(|e| e.to_string());
    match tool {
        Tool::Sdk => sdk().map(|sdk| sdk.dir.display().to_string()),
        Tool::Ndk => sdk().map(|sdk| format!("NDK {}", sdk.ndk_version)),
        Tool::Adb => {
            let sdk = sdk()?;
            let adb = sdk
                .dir
                .join("platform-tools")
                .join(format!("adb{}", sdk.host.exe_suffix));
            match adb.exists() {
                true => Ok(adb.display().to_string()),
                false => Err(format!("none at {}", adb.display())),
            }
        }
        Tool::Jdk => {
            let host = HOSTS
                .iter()
                .find(|h| h.os == std::env::consts::OS)
                .ok_or_else(|| format!("no Android builds on {}", std::env::consts::OS))?;
            let out = Command::new(jdk_tool(host, "java"))
                .arg("-version")
                .output()
                .map_err(|e| format!("java not found ({e})"))?;
            // `openjdk version "17.0.9" …` on stderr; Java 8 reads `1.8.0_…`.
            let text = String::from_utf8_lossy(&out.stderr).into_owned();
            let version = text.split('"').nth(1).unwrap_or_default();
            let major = version
                .split('.')
                .next()
                .and_then(|n| n.parse::<u32>().ok());
            match major {
                Some(major) if major >= 17 => Ok(format!("java {version}")),
                _ => Err(format!("java {version:?}")),
            }
        }
    }
}

/// The Android SDK, NDK and host layout every Android command needs.
struct Sdk {
    host: &'static Host,
    dir: PathBuf,
    ndk: PathBuf,
    ndk_version: String,
    toolchain: PathBuf,
}

impl Sdk {
    fn find() -> Result<Sdk, CliError> {
        let host = HOSTS
            .iter()
            .find(|h| h.os == std::env::consts::OS)
            .ok_or(CliError::UnsupportedHost(std::env::consts::OS))?;
        let dir = PathBuf::from(std::env::var_os("ANDROID_HOME").ok_or(CliError::EnvMissing {
            var: "ANDROID_HOME",
            what: "the Android SDK directory (Android Studio's default is ~/Android/Sdk on Linux, ~/Library/Android/sdk on macOS)",
        })?);
        let dir = existing(
            dir,
            "ANDROID_HOME",
            "Point ANDROID_HOME at the Android SDK directory",
        )?;
        let ndk = find_ndk(&dir)?;
        // AGP wants the NDK's version next to its path, or it warns and skips stripping the .so files.
        let props = ndk.join("source.properties");
        let ndk_version = std::fs::read_to_string(&props)
            .ok()
            .and_then(|text| ndk_revision(&text))
            .ok_or(CliError::PathMissing {
                what: "NDK Pkg.Revision",
                path: props,
                fix: "Reinstall the NDK, or point ANDROID_NDK_HOME at a complete one",
            })?;
        let toolchain = existing(
            ndk.join("toolchains/llvm/prebuilt")
                .join(host.ndk_tag)
                .join("bin"),
            "NDK LLVM toolchain",
            "Reinstall the NDK, or point ANDROID_NDK_HOME at a complete one",
        )?;
        Ok(Sdk {
            host,
            dir,
            ndk,
            ndk_version,
            toolchain,
        })
    }
}

/// `run android` builds, installs and launches; `build android` builds and says where the package is.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<(), CliError> {
    let args = parse_args(verb, flags)?;
    let extras = intent_extras(app)?;
    let sdk = Sdk::find()?;
    // Fail on a missing device before the long build.
    let device = match verb {
        Verb::Build => None,
        Verb::Run => {
            let adb = existing(
                sdk.dir
                    .join("platform-tools")
                    .join(format!("adb{}", sdk.host.exe_suffix)),
                "adb",
                ADB_FIX,
            )?;
            let devices = capture(Command::new(&adb).arg("devices"), "adb devices", ADB_FIX)?;
            let serial = pick_device(
                &online_devices(&String::from_utf8_lossy(&devices)),
                args.device.as_deref(),
            )?;
            Some((adb, serial))
        }
    };
    let apk = package(app_dir, config, &args, &sdk)?;
    let Some((adb, serial)) = device else {
        println!("cargo parallax: built {}", apk.display());
        return Ok(());
    };

    let install = || {
        step(
            Command::new(&adb)
                .args(["-s", &serial, "install", "-r"])
                .arg(&apk),
            "adb install",
            ADB_FIX,
            String::new(),
        )
    };
    // As flutter_tools' AndroidDevice.installApp @ 3.50.1: an install that fails over an installed app (one signed
    // with another key, as after switching between debug and release) uninstalls it and installs again.
    if let Err(error) = install() {
        println!("cargo parallax: Uninstalling old version...");
        let uninstalled = Command::new(&adb)
            .args(["-s", &serial, "uninstall", &config.id])
            .status()
            .is_ok_and(|status| status.success());
        match uninstalled {
            true => install()?,
            false => return Err(error),
        }
    }
    let component = format!("{}/{ACTIVITY}", config.id);
    step(
        Command::new(&adb)
            .args([
                "-s", &serial, "shell", "am", "start", "-W", "-n", &component,
            ])
            .args(&extras),
        "adb shell am start",
        ADB_FIX,
        String::new(),
    )?;
    println!("cargo parallax: launched {component} on {serial}. Logs: adb -s {serial} logcat");
    Ok(())
}

/// Builds the Rust library, writes the Gradle project and runs Gradle; returns the APK, App Bundle or repository.
fn package(app_dir: &Path, config: &Config, args: &Args, sdk: &Sdk) -> Result<PathBuf, CliError> {
    // Asked for and checked before the long build, like the icon below.
    // A library has no key, icon or splash: those are the host app's.
    let (signing, icon, splash) = match args.package {
        Package::Apk | Package::Aab => (
            signing(app_dir, config, args.profile, sdk.host)?,
            config.icon.as_ref(),
            config.splash.as_ref(),
        ),
        Package::NativeIslands => (Signing::Host, None, None),
    };
    // Rendered before the long build so a bad SVG fails fast; written with the other project files.
    let icon_files = match icon {
        Some(icon) => icon::AppIcon::read(app_dir, icon)?.launcher_icon()?,
        None => Vec::new(),
    };
    // Likewise the splash: its theme, drawables and PNGs (the manifest names the theme, project_vars).
    let splash_files = match splash {
        Some(splash) => Splash::read(app_dir, splash)?.android(config.android.target_sdk)?,
        None => Vec::new(),
    };

    let cargo_app = App::find(app_dir)?;
    let mut app = app_crate(config, &cargo_app)?;
    // [[widgets]]: a provider subclass, its XML and its receiver per kind; fails before the long build when nothing
    // draws them.
    let (widget_files, widget_receivers) = home_screen_widgets::android(
        &config.widgets,
        app.native.app_widget_provider.as_deref(),
        &config.id,
    )?;
    app.native.application += &widget_receivers;
    let (control_files, control_services) = home_screen_widgets::android_controls(
        &config.controls,
        app.native.tile_service.as_deref(),
        &config.id,
    )?;
    app.native.application += &control_services;
    let widget_files: Vec<_> = widget_files.into_iter().chain(control_files).collect();
    let (directory, own_files) = match args.package {
        Package::Apk | Package::Aab => ("android", &[][..]),
        Package::NativeIslands => {
            app.native.kotlin.push(cargo_app.facade(ISLAND_KOTLIN)?);
            app.native.compose = true;
            ("android-native-islands", &LIBRARY_FILES[..])
        }
    };

    let abis = &config.android.abis;
    let triples: Vec<&str> = abis.iter().map(|a| a.rust_target).collect();
    let env = ndk_env(&sdk.toolchain, sdk.host, abis, config.android.min_sdk);
    let env: Vec<(&str, &OsStr)> = env
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_os_str()))
        .collect();
    cargo_app.build(&["--lib"], args.profile, &triples, &env, &[])?;

    let project = cargo_app.generated(directory);
    let src = project.join("src");
    template::clear(&src)?;
    if !widget_files.is_empty() {
        app.native
            .java
            .push(project.join(home_screen_widgets::JAVA_DIR));
    }
    let mut vars = project_vars(app_dir, config, &app, &sdk.ndk, &sdk.ndk_version);
    vars.push(("variant", args.profile.row().dir.into()));
    for (path, content) in PROJECT_FILES.iter().chain(own_files) {
        let bytes = match content {
            Content::Text(text) => render(text, &vars).into_bytes(),
            Content::Binary(bytes) => bytes.to_vec(),
        };
        write(&project.join(path), &bytes)?;
    }
    for (path, bytes) in icon_files.iter().chain(&splash_files) {
        write(&project.join(path), bytes)?;
    }
    for (path, text) in &widget_files {
        write(&project.join(path), text.as_bytes())?;
    }
    template::copy_assets(app_dir, config, &src.join("main/assets"))?;
    let so_name = format!("lib{}.so", app.lib);
    for abi in abis {
        let from = cargo_app.artifact(abi.rust_target, args.profile, &so_name);
        let to = src.join("main/jniLibs").join(abi.name).join(&so_name);
        write(&to, &template::read(&from)?)?;
    }
    println!("cargo parallax: Gradle project in {}", project.display());

    let (task, output) = gradle_task(args.profile, args.package, &app.package);
    // The wrapper jar finds gradle-wrapper.properties next to itself; this is what `gradlew` runs.
    let mut gradle = Command::new(jdk_tool(sdk.host, "java"));
    gradle
        .arg("-cp")
        .arg(project.join("gradle/wrapper/gradle-wrapper.jar"))
        .arg("org.gradle.wrapper.GradleWrapperMain")
        .args(["--console=plain", &task])
        .current_dir(&project)
        .env("ANDROID_HOME", &sdk.dir);
    match &signing {
        // A debug build never sees the passwords, even when the user's shell exports them.
        Signing::Debug | Signing::Host => {
            gradle
                .env_remove(KEYSTORE_PASSWORD_ENV)
                .env_remove(KEY_PASSWORD_ENV);
        }
        // A Gradle process of its own that exits with the build, so the passwords never stay in a daemon, and no
        // configuration cache, which would store the signing config's values on disk.
        Signing::Release(passwords) => {
            gradle
                .args(["--no-daemon", "--no-configuration-cache"])
                .env(KEYSTORE_PASSWORD_ENV, &passwords.keystore)
                .env(KEY_PASSWORD_ENV, &passwords.key);
        }
    }
    step(
        &mut gradle,
        "gradle",
        JAVA_FIX,
        format!(
            "See Gradle's output above (a signing failure names the keystore or key); the project is in {}",
            project.display()
        ),
    )?;
    Ok(project.join(output))
}

/// The app's arguments after `--` as `am start` string extras, quoted for the device's shell: `--name value` is extra
/// `name` = `value`, a bare `--name` is `name` = `""`. The app reads them from its Activity's Intent (an Android app
/// has no argv); examples/native-view reads its desktop `--name [value]` options this way.
fn intent_extras(app: &[String]) -> Result<Vec<String>, CliError> {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let mut extras = Vec::new();
    let mut rest = app.iter().peekable();
    while let Some(arg) = rest.next() {
        let name = arg.strip_prefix("--").filter(|n| !n.is_empty()).ok_or_else(|| {
            CliError::Usage(format!(
                "Android app arguments are --name [value] pairs (Intent extras); {arg:?} has no --name"
            ))
        })?;
        let value = rest
            .next_if(|v| !v.starts_with("--"))
            .map_or("", String::as_str);
        extras.extend(["--es".to_string(), quote(name), quote(value)]);
    }
    Ok(extras)
}

/// The Gradle task that makes `package` for `profile`, and its output relative to the Gradle project.
fn gradle_task(profile: Profile, package: Package, project: &str) -> (String, String) {
    // Gradle task prefix, directory under `build/outputs/` and file extension, as gradle.dart names them
    // (flutter_tools `getAssembleTaskFor`, `getBundleTaskFor`, `getBundleDirectory` @ 3.50.1).
    let (task, outputs, extension) = match package {
        Package::Apk => ("assemble", "apk", "apk"),
        Package::Aab => ("bundle", "bundle", "aab"),
        Package::NativeIslands => return ("publish".into(), "repo".into()),
    };
    let row = profile.row();
    let variant = row.dir;
    (
        format!("{task}{}", row.title),
        format!("build/outputs/{outputs}/{variant}/{project}-{variant}.{extension}"),
    )
}

const ADB_FIX: &str = "Install the SDK platform-tools: sdkmanager \"platform-tools\"";
const JAVA_FIX: &str = "Install a JDK or JRE 17 or newer and put java on PATH, or set JAVA_HOME";

/// `java` or `keytool`: from `$JAVA_HOME/bin`, else from `PATH`.
fn jdk_tool(host: &Host, name: &str) -> PathBuf {
    match std::env::var_os("JAVA_HOME") {
        Some(home) => PathBuf::from(home)
            .join("bin")
            .join(format!("{name}{}", host.exe_suffix)),
        None => PathBuf::from(name),
    }
}

/// `$ANDROID_NDK_HOME`, else the only NDK under `$ANDROID_HOME/ndk/`. Several there is an error, not a guess.
fn find_ndk(sdk: &Path) -> Result<PathBuf, CliError> {
    if let Some(ndk) = std::env::var_os("ANDROID_NDK_HOME") {
        return existing(
            PathBuf::from(ndk),
            "ANDROID_NDK_HOME",
            "Point ANDROID_NDK_HOME at an installed NDK",
        );
    }
    let dir = sdk.join("ndk");
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|_| CliError::NdkMissing(dir.clone()))?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect();
    match versions.len() {
        0 => Err(CliError::NdkMissing(dir)),
        1 => Ok(dir.join(versions.remove(0))),
        _ => Err(CliError::NdkAmbiguous { dir, versions }),
    }
}

fn existing(path: PathBuf, what: &'static str, fix: &'static str) -> Result<PathBuf, CliError> {
    match path.exists() {
        true => Ok(path),
        false => Err(CliError::PathMissing { what, path, fix }),
    }
}

/// `Pkg.Revision` from the NDK's `source.properties`.
fn ndk_revision(source_properties: &str) -> Option<String> {
    source_properties.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "Pkg.Revision").then(|| value.trim().to_string())
    })
}

/// Linker and C toolchain env for every ABI, so `cargo build` and `cc`-based build scripts use the NDK's clang
/// for API `min_sdk`.
fn ndk_env(toolchain: &Path, host: &Host, abis: &[&Abi], min_sdk: u32) -> Vec<(String, PathBuf)> {
    let ar = toolchain.join(format!("llvm-ar{}", host.exe_suffix));
    abis.iter()
        .flat_map(|abi| {
            let clang = format!("{}{min_sdk}-clang", abi.clang_target);
            let cc = toolchain.join(format!("{clang}{}", host.clang_suffix));
            let cxx = toolchain.join(format!("{clang}++{}", host.clang_suffix));
            let env_target = abi.rust_target.replace('-', "_");
            [
                (
                    format!("CARGO_TARGET_{}_LINKER", env_target.to_uppercase()),
                    cc.clone(),
                ),
                (format!("CC_{env_target}"), cc),
                (format!("CXX_{env_target}"), cxx),
                (format!("AR_{env_target}"), ar.clone()),
            ]
        })
        .collect()
}

/// Serials in state `device` from `adb devices` output (skips `offline`, `unauthorized`).
fn online_devices(adb_devices: &str) -> Vec<String> {
    adb_devices
        .lines()
        .skip(1)
        .filter_map(
            |line| match line.split_whitespace().collect::<Vec<_>>()[..] {
                [serial, "device"] => Some(serial.to_string()),
                _ => None,
            },
        )
        .collect()
}

/// `--device` must be online; without it, exactly one device must be.
fn pick_device(online: &[String], requested: Option<&str>) -> Result<String, CliError> {
    match (requested, online) {
        (Some(serial), _) if online.iter().any(|s| s == serial) => Ok(serial.to_string()),
        (Some(serial), _) => Err(CliError::DeviceNotFound {
            serial: serial.to_string(),
            online: online.to_vec(),
        }),
        (None, []) => Err(CliError::NoDevice),
        (None, [one]) => Ok(one.clone()),
        (None, _) => Err(CliError::SeveralDevices(online.to_vec())),
    }
}

fn app_crate(config: &Config, cargo_app: &App) -> Result<AppCrate, CliError> {
    let package = &cargo_app.package;
    let plugins = plugin::plugins(&cargo_app.metadata, package)?;
    // parallax-android declares its Java as a plugin; one that does not (before 0.4) is named by its version.
    match plugins.iter().find(|p| p.name == ANDROID_CRATE) {
        Some(android)
            if android
                .declared
                .android
                .as_ref()
                .is_some_and(|a| a.java.is_some()) => {}
        Some(android) => return Err(CliError::AndroidJavaMissing(android.version.clone())),
        None => {
            return Err(
                match cargo_app
                    .metadata
                    .packages
                    .iter()
                    .find(|p| p.name == ANDROID_CRATE)
                {
                    Some(android) => CliError::AndroidJavaMissing(android.version.clone()),
                    None => CliError::NoParallaxAndroid(package.name.clone()),
                },
            );
        }
    }
    let version = config.version(&package.version).to_string();
    Ok(AppCrate {
        package: package.name.clone(),
        version_code: version::version_code(config.android.version_code, &version)?,
        version,
        lib: package.cdylib()?,
        native: plugin::android(&plugins)?,
    })
}

/// `{{key}}` values for the templates, escaped for the one file each lands in.
fn project_vars(
    app_dir: &Path,
    config: &Config,
    app: &AppCrate,
    ndk: &Path,
    ndk_version: &str,
) -> Vec<(&'static str, String)> {
    // Groovy single-quoted strings: forward slashes keep Windows paths free of escapes.
    let groovy_path = |p: &Path| groovy_escape(&p.to_string_lossy().replace('\\', "/"));
    let groovy_list = |paths: &[PathBuf]| {
        paths
            .iter()
            .map(|p| format!("'{}'", groovy_path(p)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    // Directories beside the source set's own; no line without any.
    let source_dirs = |kind: &str, paths: &[PathBuf]| match paths {
        [] => String::new(),
        _ => format!("            {kind}.srcDirs += [{}]\n", groovy_list(paths)),
    };
    let release = config.android.release.as_ref();
    let mut vars = vec![
        ("name", xml_escape(&config.name)),
        (
            "icon",
            match config.icon {
                Some(_) => r#" android:icon="@mipmap/ic_launcher""#.into(),
                None => String::new(),
            },
        ),
        (
            "theme",
            match config.splash {
                Some(_) => r#" android:theme="@style/Parallax.SplashTheme""#.into(),
                None => String::new(),
            },
        ),
        ("id", config.id.clone()),
        (
            "firebase",
            config.android.firebase.as_ref().map_or(String::new(), |f| {
                [
                    ("project_id", &f.project_id),
                    ("app_id", &f.app_id),
                    ("api_key", &f.api_key),
                    ("sender_id", &f.sender_id),
                ]
                .map(|(key, value)| {
                    format!(
                        "        <meta-data android:name=\"parallax.firebase.{key}\" android:value=\"{}\" />\n",
                        xml_escape(value)
                    )
                })
                .concat()
            }),
        ),
        ("file_filters", crate::file_types::android_filters(&config.file_types)),
        ("lib", app.lib.clone()),
        ("project", app.package.clone()),
        ("min_sdk", config.android.min_sdk.to_string()),
        ("target_sdk", config.android.target_sdk.to_string()),
        ("version", groovy_escape(version::build_name(&app.version))),
        ("version_code", app.version_code.to_string()),
        // Groovy expressions: `null` leaves the release signing config empty until [android.release] is set.
        (
            "key_alias",
            release.map_or("null".into(), |r| {
                format!("'{}'", groovy_escape(&r.key_alias))
            }),
        ),
        (
            "store_file",
            release.map_or("null".into(), |r| {
                format!("file('{}')", groovy_path(&app_dir.join(&r.keystore)))
            }),
        ),
        ("java_dirs", groovy_list(&app.native.java)),
        (
            "kotlin_and_resources",
            source_dirs("kotlin", &app.native.kotlin) + &source_dirs("res", &app.native.resources),
        ),
        (
            "plugin_rules",
            app.native
                .proguard
                .iter()
                .map(|p| format!(", '{}'", groovy_path(p)))
                .collect(),
        ),
        (
            "permissions",
            app.native
                .permissions
                .iter()
                .map(|name| {
                    format!(
                        "    <uses-permission android:name=\"{}\" />\n",
                        xml_escape(name)
                    )
                })
                .collect(),
        ),
        (
            "dependencies",
            app.native
                .dependencies
                .iter()
                .map(|c| format!("    implementation '{c}'\n"))
                .collect(),
        ),
        // Plugins' own XML, as written: they may declare anything an <application> holds.
        ("application", app.native.application.clone()),
        ("ndk_dir", groovy_path(ndk)),
        ("ndk_version", groovy_escape(ndk_version)),
    ];
    vars.extend(COMPOSE.map(|(key, lines)| {
        let lines = if app.native.compose { lines } else { "" };
        (key, lines.to_string())
    }));
    vars
}

/// Text for inside a Groovy single-quoted string (cannot span raw lines).
fn groovy_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_table() {
        // (name, rust target, clang target): the NDK names armv7's clang `armv7a-…`, Rust names it `armv7-…`.
        let cases = [
            (
                "arm64-v8a",
                "aarch64-linux-android",
                "aarch64-linux-android",
            ),
            (
                "armeabi-v7a",
                "armv7-linux-androideabi",
                "armv7a-linux-androideabi",
            ),
            ("x86", "i686-linux-android", "i686-linux-android"),
            ("x86_64", "x86_64-linux-android", "x86_64-linux-android"),
        ];
        assert_eq!(ABIS.len(), cases.len(), "every ABI row has a case");
        for (abi, case) in ABIS.iter().zip(cases) {
            assert_eq!((abi.name, abi.rust_target, abi.clang_target), case);
        }
    }

    #[test]
    fn ndk_env_table() {
        let bin = Path::new("/ndk/bin");
        let x86_64 = &ABIS[3];
        let armv7 = &ABIS[1];
        // (row name, host, ABI, expected env)
        type Case<'a> = (&'a str, &'a Host, &'a Abi, [(&'a str, &'a str); 4]);
        let cases: [Case; 2] = [
            (
                "linux x86_64",
                &HOSTS[0],
                x86_64,
                [
                    (
                        "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER",
                        "/ndk/bin/x86_64-linux-android28-clang",
                    ),
                    (
                        "CC_x86_64_linux_android",
                        "/ndk/bin/x86_64-linux-android28-clang",
                    ),
                    (
                        "CXX_x86_64_linux_android",
                        "/ndk/bin/x86_64-linux-android28-clang++",
                    ),
                    ("AR_x86_64_linux_android", "/ndk/bin/llvm-ar"),
                ],
            ),
            (
                "windows armv7",
                &HOSTS[2],
                armv7,
                [
                    (
                        "CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER",
                        "/ndk/bin/armv7a-linux-androideabi28-clang.cmd",
                    ),
                    (
                        "CC_armv7_linux_androideabi",
                        "/ndk/bin/armv7a-linux-androideabi28-clang.cmd",
                    ),
                    (
                        "CXX_armv7_linux_androideabi",
                        "/ndk/bin/armv7a-linux-androideabi28-clang++.cmd",
                    ),
                    ("AR_armv7_linux_androideabi", "/ndk/bin/llvm-ar.exe"),
                ],
            ),
        ];
        for (name, host, abi, want) in cases {
            let got = ndk_env(bin, host, &[abi], 28);
            let want: Vec<(String, PathBuf)> = want
                .iter()
                .map(|(k, v)| (k.to_string(), PathBuf::from(v)))
                .collect();
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn device_table() {
        let adb = "List of devices attached\nemulator-5554\tdevice\nemulator-5556\tdevice\nR5CT\tunauthorized\nX\toffline\n\n";
        assert_eq!(
            online_devices(adb),
            ["emulator-5554", "emulator-5556"],
            "online_devices skips non-device states"
        );
        let one = vec!["emulator-5556".to_string()];
        let two = online_devices(adb);
        // (row name, online serials, --device, expected serial or error variant)
        type Case<'a> = (
            &'a str,
            &'a [String],
            Option<&'a str>,
            Result<&'a str, &'a str>,
        );
        let cases: [Case; 6] = [
            ("none online", &[], None, Err("NoDevice")),
            ("one online", &one, None, Ok("emulator-5556")),
            ("two online, none picked", &two, None, Err("SeveralDevices")),
            (
                "two online, one picked",
                &two,
                Some("emulator-5556"),
                Ok("emulator-5556"),
            ),
            ("picked one offline", &two, Some("X"), Err("DeviceNotFound")),
            (
                "picked with none online",
                &[],
                Some("emulator-5556"),
                Err("DeviceNotFound"),
            ),
        ];
        for (name, online, requested, want) in cases {
            let got = pick_device(online, requested).map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
    }

    #[test]
    fn ndk_revision_table() {
        let cases = [
            (
                "NDK 27 file",
                "Pkg.Desc = Android NDK\nPkg.Revision = 27.1.12297006\nPkg.BaseRevision = 27.1.12297006\n",
                Some("27.1.12297006"),
            ),
            ("no revision", "Pkg.Desc = Android NDK\n", None),
            ("empty", "", None),
        ];
        for (name, text, want) in cases {
            assert_eq!(ndk_revision(text).as_deref(), want, "{name}");
        }
    }

    fn config(release: Option<crate::config::ReleaseKey>) -> Config {
        let mut config = Config::parse(
            "[app]\nname = \"Tom & Jerry\"\nid = \"a.b\"\n[android]\nabis = [\"x86_64\"]\n",
        )
        .expect("test parallax.toml");
        config.android.release = release;
        config
    }

    fn app() -> AppCrate {
        AppCrate {
            package: "hello".into(),
            version: "1.2.3+4".into(),
            version_code: 4,
            lib: "hello".into(),
            native: plugin::Android {
                java: vec!["/android/java".into(), "/it's/java".into()],
                permissions: ["android.permission.VIBRATE".to_string()].into(),
                application: "        <provider />\n".into(),
                proguard: vec!["/android/proguard-rules.pro".into()],
                dependencies: ["org.maplibre.gl:android-sdk:11.8.0".to_string()].into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn templates_have_no_unfilled_placeholders() {
        let release = crate::config::ReleaseKey {
            keystore: "keys/upload.jks".into(),
            key_alias: "upload".into(),
        };
        for (row, config) in [
            ("no release key", config(None)),
            ("release key", config(Some(release))),
        ] {
            let mut vars = project_vars(
                Path::new("/app"),
                &config,
                &app(),
                Path::new("/ndk"),
                "27.1.12297006",
            );
            vars.push(("variant", "release".into()));
            let texts = PROJECT_FILES
                .iter()
                .chain(&LIBRARY_FILES)
                .filter_map(|(path, content)| match content {
                    Content::Text(text) => Some((*path, render(text, &vars))),
                    Content::Binary(_) => None,
                });
            template::assert_filled(row, texts, "Tom & Jerry");
        }
    }

    #[test]
    fn signing_vars_table() {
        // (row name, [android.release], expected key_alias and store_file Groovy expressions)
        type Case<'a> = (&'a str, Option<(&'a str, &'a str)>, (&'a str, &'a str));
        let cases: [Case; 3] = [
            ("not configured", None, ("null", "null")),
            (
                "relative to parallax.toml",
                Some(("keys/upload.jks", "upload")),
                ("'upload'", "file('/app/keys/upload.jks')"),
            ),
            (
                "quote in alias",
                Some(("/abs/k.jks", "it's")),
                ("'it\\'s'", "file('/abs/k.jks')"),
            ),
        ];
        for (name, release, want) in cases {
            let release = release.map(|(keystore, alias)| crate::config::ReleaseKey {
                keystore: keystore.into(),
                key_alias: alias.into(),
            });
            let vars = project_vars(
                Path::new("/app"),
                &config(release),
                &app(),
                Path::new("/ndk"),
                "27",
            );
            let var = |key| {
                vars.iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.as_str())
            };
            assert_eq!(
                (var("key_alias"), var("store_file")),
                (Some(want.0), Some(want.1)),
                "{name}"
            );
        }
    }

    #[test]
    fn build_gradle_reads_the_password_env_vars() {
        let gradle = include_str!("../templates/android/build.gradle");
        for var in [KEYSTORE_PASSWORD_ENV, KEY_PASSWORD_ENV] {
            assert!(gradle.contains(&format!("System.getenv('{var}')")), "{var}");
        }
    }

    #[test]
    fn parse_args_table() {
        use Package::{Aab, Apk, NativeIslands};
        use Profile::{Debug, Release};
        // (row name, verb, flags after the target, expected (profile, package, --device) or a usage error)
        type Case<'a> = (
            &'a str,
            Verb,
            &'a [&'a str],
            Result<(Profile, Package, Option<&'a str>), ()>,
        );
        let cases: [Case; 18] = [
            ("run", Verb::Run, &[], Ok((Debug, Apk, None))),
            (
                "run release",
                Verb::Run,
                &["--release"],
                Ok((Release, Apk, None)),
            ),
            (
                "run on a device",
                Verb::Run,
                &["--device", "emulator-5556"],
                Ok((Debug, Apk, Some("emulator-5556"))),
            ),
            (
                "run device without serial",
                Verb::Run,
                &["--device"],
                Err(()),
            ),
            ("run --aab", Verb::Run, &["--aab"], Err(())),
            ("run unknown flag", Verb::Run, &["--fast"], Err(())),
            ("build: debug APK", Verb::Build, &[], Ok((Debug, Apk, None))),
            (
                "build release: App Bundle",
                Verb::Build,
                &["--release"],
                Ok((Release, Aab, None)),
            ),
            (
                "build release --apk",
                Verb::Build,
                &["--release", "--apk"],
                Ok((Release, Apk, None)),
            ),
            (
                "build --aab --release, either order",
                Verb::Build,
                &["--aab", "--release"],
                Ok((Release, Aab, None)),
            ),
            (
                "build debug --aab",
                Verb::Build,
                &["--aab"],
                Ok((Debug, Aab, None)),
            ),
            (
                "build --apk twice",
                Verb::Build,
                &["--apk", "--apk"],
                Ok((Debug, Apk, None)),
            ),
            (
                "build --apk and --aab",
                Verb::Build,
                &["--apk", "--aab"],
                Err(()),
            ),
            (
                "build release: the islands for a host app",
                Verb::Build,
                &["--release", "--native-islands-package"],
                Ok((Release, NativeIslands, None)),
            ),
            (
                "build --native-islands-package and --apk",
                Verb::Build,
                &["--native-islands-package", "--apk"],
                Err(()),
            ),
            (
                "run --native-islands-package: nothing to run",
                Verb::Run,
                &["--native-islands-package"],
                Err(()),
            ),
            ("build --device", Verb::Build, &["--device", "x"], Err(())),
            ("build unknown flag", Verb::Build, &["--split"], Err(())),
        ];
        for (name, verb, flags, want) in cases {
            let flags: Vec<String> = flags.iter().map(|s| s.to_string()).collect();
            let got = parse_args(verb, &flags)
                .map(|a| (a.profile, a.package, a.device))
                .map_err(|e| e.variant());
            let want = want
                .map(|(profile, package, device)| (profile, package, device.map(String::from)))
                .map_err(|()| "Usage".to_string());
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn intent_extras_table() {
        // (row name, app arguments after `--`, expected `am start` arguments or a usage error)
        type Case<'a> = (&'a str, &'a [&'a str], Option<&'a [&'a str]>);
        let cases: [Case; 6] = [
            ("none", &[], Some(&[])),
            (
                "name and value",
                &["--view", "webview"],
                Some(&["--es", "'view'", "'webview'"]),
            ),
            (
                "bare flag",
                &["--animate"],
                Some(&["--es", "'animate'", "''"]),
            ),
            (
                "flag then pair",
                &["--animate", "--seconds", "5"],
                Some(&["--es", "'animate'", "''", "--es", "'seconds'", "'5'"]),
            ),
            (
                "value quoted for the device shell",
                &["--title", "it's a b"],
                Some(&["--es", "'title'", r"'it'\''s a b'"]),
            ),
            ("value without a name", &["webview"], None),
        ];
        for (name, app, want) in cases {
            let app: Vec<String> = app.iter().map(|s| s.to_string()).collect();
            let got = intent_extras(&app).map_err(|e| e.variant());
            let want = want
                .map(|w| w.iter().map(|s| s.to_string()).collect())
                .ok_or_else(|| "Usage".to_string());
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn gradle_task_table() {
        // (profile, package, expected task, expected output): flutter_tools' names for `flutter build apk/appbundle`.
        let cases = [
            (
                Profile::Debug,
                Package::Apk,
                "assembleDebug",
                "build/outputs/apk/debug/hello-debug.apk",
            ),
            (
                Profile::Release,
                Package::Apk,
                "assembleRelease",
                "build/outputs/apk/release/hello-release.apk",
            ),
            (
                Profile::Debug,
                Package::Aab,
                "bundleDebug",
                "build/outputs/bundle/debug/hello-debug.aab",
            ),
            (
                Profile::Release,
                Package::Aab,
                "bundleRelease",
                "build/outputs/bundle/release/hello-release.aab",
            ),
            (Profile::Release, Package::NativeIslands, "publish", "repo"),
        ];
        for (profile, package, task, output) in cases {
            assert_eq!(
                gradle_task(profile, package, "hello"),
                (task.to_string(), output.to_string()),
                "{profile:?} {package:?}"
            );
        }
    }

    #[test]
    fn passwords_table() {
        // (row name, PARALLAX_KEYSTORE_PASSWORD, PARALLAX_KEY_PASSWORD, what the prompt returns (None: no terminal),
        // expected (keystore password, key password) or error variant)
        type Case<'a> = (
            &'a str,
            Option<&'a str>,
            Option<&'a str>,
            Option<&'a str>,
            Result<(&'a str, &'a str), &'a str>,
        );
        let cases: [Case; 9] = [
            (
                "both from env",
                Some("store"),
                Some("key"),
                None,
                Ok(("store", "key")),
            ),
            (
                "key password defaults to the keystore's",
                Some("store"),
                None,
                None,
                Ok(("store", "store")),
            ),
            (
                "env wins over the prompt",
                Some("store"),
                None,
                Some("typed"),
                Ok(("store", "store")),
            ),
            (
                "prompted on a terminal",
                None,
                None,
                Some("typed"),
                Ok(("typed", "typed")),
            ),
            (
                "prompted, key password from env",
                None,
                Some("key"),
                Some("typed"),
                Ok(("typed", "key")),
            ),
            (
                "no env, no terminal",
                None,
                Some("key"),
                None,
                Err("NoPassword"),
            ),
            ("empty", Some(""), None, None, Err("EmptyPassword")),
            ("empty typed", None, None, Some(""), Err("EmptyPassword")),
            (
                "empty key password",
                Some("store"),
                Some(""),
                None,
                Err("EmptyPassword"),
            ),
        ];
        for (name, store, key, typed, want) in cases {
            let env = |var: &str| match var {
                KEYSTORE_PASSWORD_ENV => store.map(String::from),
                KEY_PASSWORD_ENV => key.map(String::from),
                _ => None,
            };
            let prompt = typed.map(|t| move || Ok(t.to_string()));
            let got = passwords(env, prompt)
                .map(|p| (p.keystore, p.key))
                .map_err(|e| e.variant());
            let want = want
                .map(|(s, k)| (s.to_string(), k.to_string()))
                .map_err(String::from);
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn keytool_error_table() {
        // (row name, keytool's output, expected error variant): messages as keytool (OpenJDK 17–25) prints them.
        let cases = [
            (
                "wrong password",
                "keytool error: java.io.IOException: keystore password was incorrect\n",
                "WrongKeystorePassword",
            ),
            (
                "unknown alias",
                "keytool error: java.lang.Exception: Alias <uplaod> does not exist\n",
                "AliasNotInKeystore",
            ),
            (
                "not a keystore",
                "keytool error: java.io.IOException: Invalid keystore format\n",
                "KeystoreUnreadable",
            ),
        ];
        for (name, output, want) in cases {
            let got = keytool_error(output, Path::new("/k.jks"), "uplaod").variant();
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn groovy_escape_table() {
        let cases = [
            ("plain", "upload", "upload"),
            ("single quote", "a'b", r"a\'b"),
            ("backslash", r"a\b", r"a\\b"),
            ("newline", "a\nb", r"a\nb"),
            ("carriage return", "a\r\nb", r"a\r\nb"),
        ];
        for (name, input, want) in cases {
            assert_eq!(groovy_escape(input), want, "{name}");
        }
    }
}
