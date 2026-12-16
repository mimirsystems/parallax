# cargo-parallax: signing and notarizing the macOS app

`cargo parallax build macos` signs the bundle it makes ([cli-desktop.md](cli-desktop.md#macos-a-real-app)); with a
Developer ID it can also notarize it, so the app opens on any Mac without a Gatekeeper prompt. Code:
[macos_sign.rs](../crates/cli/src/macos_sign.rs), ported from Tauri's bundler ([PORTED.md](../third_party/tauri/PORTED.md)).
One-time setup and the owner's walkthrough: [getting-started-macos.md](getting-started-macos.md#ship-it-developer-id-and-notarization).

**Credentials never pass through cargo-parallax.** `parallax.toml` and the flags hold two names only: the signing
certificate's (codesign finds it in your keychain) and a notarytool keychain profile's (`xcrun notarytool
store-credentials` saved the Apple account in your keychain). Never put an Apple ID, password or key in
`parallax.toml`; an unknown key there is an error.

## Keys and flags

| `[macos]` key / flag | Default | Meaning |
|---|---|---|
| `codesign` | `true` | `false`: no signature at all (conflicts with `signing_identity`) |
| `signing_identity` | none: ad-hoc (`codesign --sign -`) | The Developer ID certificate's name, e.g. `"Developer ID Application: Jane Doe (ABCDE12345)"` |
| `entitlements` | none | An entitlements plist, relative to `parallax.toml`; needs `signing_identity`. GPUI needs none: hello runs under the hardened runtime with no entitlements (Metal shaders are compiled at build time; no JIT). Add one only for what the app itself uses (camera, microphone, JIT) |
| `notarize = { keychain_profile = "<name>" }` | off | Every `build macos` notarizes with that profile; needs `signing_identity` |
| `dmg` | `false` | `build macos` also writes `<app.name>.dmg` next to the `.app` |
| `build macos --notarize <name>` | | Notarize this build with profile `<name>` (over `macos.notarize`) |
| `build macos --dry-run` | | Build the bundle, then print the signing steps instead of running them (no keychain, no Apple account) |

`run macos` only signs: it is for this Mac, so it never notarizes or packs a dmg (`--notarize` and `--dry-run` there
are usage errors).

## The steps (`plan`)

`resolve` checks the config and flags before the build (`NotarizeNeedsIdentity`, `NoKeychainProfile`); `plan` turns
them into the commands below, `run` executes or prints them. Every row of `plan_table` in macos_sign.rs is one case.

| Sign mode | Steps |
|---|---|
| unsigned | none |
| ad-hoc | `codesign --force --sign - <app>`, then `codesign --verify --deep --strict --verbose=2 <app>` |
| Developer ID | `xattr -crs <app>` (stray attributes break codesign, Apple QA1940); each nested code item inside out (`nested_code`: `Contents/{MacOS,Frameworks,Plugins,Helpers,XPCServices,Libraries}`, a framework's current version or a nested app's `Contents` first) with `codesign --force --timestamp [--options runtime] --sign <identity>`; the app with `--options runtime [--entitlements <file>]`; then the verify |
| + notarize | `ditto -c -k --keepParent --sequesterRsrc <app> <name>.zip`; `xcrun notarytool submit <zip> --keychain-profile <name> --wait --output-format json`; anything but `Accepted` fetches `xcrun notarytool log <id>` and fails with it (`NotarizeRejected`); `xcrun stapler staple -v <app>`; `xcrun stapler validate <app>`; `spctl --assess --type execute -vv <app>` |
| + dmg | `hdiutil create -volname <name> -srcfolder <app> -ov -format UDZO <name>.dmg`; with a Developer ID also `codesign --force --timestamp --sign <identity> <dmg>`, and when notarizing the dmg is submitted, stapled, validated and assessed (`spctl --assess --type open --context context:primary-signature`) |

## Troubleshooting

| Symptom | Fix |
|---|---|
| `codesign failed`, "no identity found" | `security find-identity -v -p codesigning` lists your certificates; copy the name into `signing_identity` exactly |
| `notarytool submit failed`, "No Keychain password item found for profile" | create it: `xcrun notarytool store-credentials <name>` |
| `Apple rejected …` with the log | the log's `issues` name each file: usually nested code cargo-parallax did not find (code outside the `nested_code` folders) or a non-Developer ID certificate (an "Apple Development" one cannot notarize) |
| `spctl … rejected` after a staple | `spctl` must say `source=Notarized Developer ID`; re-run `build macos --release --notarize <name>` |
| `stapler staple` fails right after acceptance | Apple's ticket can lag a minute: `xcrun stapler staple <app>` again |

## Checks

`cargo test -p cargo-parallax`: `macos_sign::plan_table`, `nested_code_table`, `submission_table`,
`macos::parse_flags_table`, `config::parse_table`'s `[macos]` signing rows. CI's gate5-macos job builds hello ad-hoc
and runs a Developer ID `--notarize --dry-run` with a placeholder identity. Real notarization is an owner check.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
