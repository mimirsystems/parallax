# Android release builds

`cargo parallax build android --release` makes an App Bundle (`.aab`) for Google Play, signed with the app's own
upload key; `--apk` makes a signed universal APK instead. `run android --release` installs and launches that APK.
Debug builds (`run android`, `build android`) stay signed with AGP's debug key and need nothing below. Commands and
flags: [cli-android.md](cli-android.md). Source: [android.rs](../crates/cli/src/android.rs) (`signing`, `passwords`, `package`),
[build.gradle](../crates/cli/templates/android/build.gradle).

## Setup

Make an upload key once (the command from Flutter's deployment guide) and keep it out of version control:

```sh
keytool -genkey -v -keystore upload-keystore.jks -keyalg RSA -keysize 2048 -validity 10000 -alias upload
```

```toml
[app]
version = "1.2.0+7"        # versionName 1.2.0; default: the Cargo package version
[android]
version_code = 7           # versionCode, 1..=2100000000, default 1; raise it for every upload
[android.release]
keystore = "upload-keystore.jks"   # relative to parallax.toml (absolute works too)
key_alias = "upload"
```

## Passwords

Never in `parallax.toml` and never written to a file. Any key in any table whose name holds `password` is the error
`PasswordInConfig`, checked before the file is read further, and the message names the key, never its value; a
syntax error in a file that mentions a password shows only toml's message and the line number, not the line.

| Password | Comes from |
|---|---|
| Keystore | `PARALLAX_KEYSTORE_PASSWORD`; unset and stdin is a terminal: asked, not echoed ([rpassword](https://crates.io/crates/rpassword)) |
| Key | `PARALLAX_KEY_PASSWORD`; unset: the keystore's (keytool's PKCS12 keystores have one password) |

Before the long build, `keytool -list -alias <key_alias> -storepass:env PARALLAX_KEYSTORE_PASSWORD` opens the
keystore, so a wrong password or alias fails in a second. Gradle gets both only in its environment (`System.getenv`
in `signingConfigs.release`) and runs `--no-daemon --no-configuration-cache`, so they leave with the process and no
file or log holds them. Debug builds run Gradle with both variables removed from its environment.

## Errors

Moved to [cli-android-release-errors.md](cli-android-release-errors.md).

## What a release build changes

| | Debug | Release |
|---|---|---|
| Rust | `cargo build` | `cargo build --release` |
| Gradle task → output under the project's `build/outputs/` | `assembleDebug` → `apk/debug/<pkg>-debug.apk` | `bundleRelease` → `bundle/release/<pkg>-release.aab`; `--apk`: `assembleRelease` → `apk/release/<pkg>-release.apk` |
| Signing | AGP's debug key | `[android.release]` |
| R8 | off | `minifyEnabled`, `shrinkResources`, `proguard-android-optimize.txt` (as Flutter's Gradle plugin) |

R8 reads three rules files: AGP's optimize defaults, the generated `proguard-rules.pro` (Flutter's
`flutter_proguard_rules.pro`) and parallax-android's [proguard-rules.pro](../crates/android/proguard-rules.pro), which
keeps all of `io.github.xuckless.parallax`: Rust calls it by name over JNI, which R8 cannot see. `run android
--release` over a debug install (another key) uninstalls the app, data included, and installs again, as `flutter run`.

## Checking a bundle

Google Play signs the APKs it serves. To try a bundle locally, [bundletool](https://github.com/google/bundletool)
makes a universal APK signed with the same key (`file:<(…)` keeps the password out of `ps`):

```sh
java -jar bundletool.jar build-apks --mode=universal --bundle=<pkg>-release.aab --output=app.apks \
  --ks=upload-keystore.jks --ks-key-alias=upload --ks-pass=file:<(printf %s "$PARALLAX_KEYSTORE_PASSWORD")
java -jar bundletool.jar install-apks --apks=app.apks
```

`apksigner verify --print-certs` shows an APK's signer, `keytool -printcert -jarfile` a bundle's. CI's `release-signing`
job does all of this with a throwaway key ([ci.md](ci.md)); hello's release APKs pass [android-smoke.md](android-smoke.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
