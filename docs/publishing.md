# Installers and stores

`cargo parallax package` wraps the release build in what people install; `cargo parallax publish` sends it to a store.
Both are for the OS they run on and read `parallax.toml` and the Cargo package: the name, id, version, description and
icon.

## Package

`cargo parallax package <target> [--format <name>]…`

| Target | Formats (first is the default) | Made by |
|---|---|---|
| `windows` | `nsis` (an `.exe` installer), `wix` (MSI), `msix` (for the Microsoft Store) | [cargo-packager](https://github.com/crabnebula-dev/cargo-packager) 0.11 |
| `linux` | `deb`, `appimage`, `pacman` | cargo-packager |
| `macos` | `dmg` | `build macos --release --dmg` ([cli-macos-signing.md](cli-macos-signing.md)) |

- The packages go to `target/release/packages`. The app's `assets` ride along.
- The Mac is its own row because cargo-packager would make a second `.app` and drop the plugins' Info.plist and the
  signature `build macos` already writes.
- `[windows]` in parallax.toml: `identity_name` (default: the app id), `publisher`, `publisher_display_name` (default: the
  app name) `store_product_id`, and for WNS push `wns_app_id` and `wns_remote_id` (both or neither: the Entra app registration's application id, the COM class that starts a closed app, and its object id, which goes into the package as `parallax-wns-remote-id.txt`; the manifest then also depends on the Windows App Runtime). None is secret.
- `msix` needs `[windows] publisher` (and `store_product_id` to publish) from Partner Center › Product identity, and
  `app.icon` for the logos. It is unsigned, as the Store signs what it publishes; signing Windows packages from any OS
  (Prism's `winsign.rs`, 1,000 lines and a PowerShell script) is not ported: use `signtool` or `osslsigncode`.
- The updater ([services-desktop.md](services-desktop.md)) reads the release files and signatures cargo-packager writes.

## Privacy manifest

`[privacy]` in parallax.toml becomes `PrivacyInfo.xcprivacy` (ITMS-91053), written into the iPhone project and the Mac
bundle on every build; without it the manifest says "no tracking". Ported from Prism's `privacy.rs`.

```toml
[privacy]
tracking = false                          # true needs tracking_domains and NSUserTrackingUsageDescription
[privacy.apis]                            # required-reason APIs the app's own code uses
user_defaults = ["CA92.1"]
[privacy.collected]                       # data the app or its server collects: purposes, then linked / tracking
email_address = ["app_functionality", "linked"]
```

The binary is not scanned: list every required-reason API under `[privacy.apis]`, or App Store Connect refuses the
upload. Wrong reasons and unknown data types stop the build with Apple's list.

## Publish

`cargo parallax publish <store> [--file <package>] [--track <name>] [--public] [--dry-run]`

| Store | Sends | Goes to | Keys (environment, or a file it names) |
|---|---|---|---|
| `play` | the `.aab` of `build android --release --aab` | the `internal` test track | `PARALLAX_PLAY_SERVICE_ACCOUNT`: the service account's JSON (a path), or `--service-account <file>` |
| `app-store` | an `.ipa` (`--file`) | TestFlight; with `--public`, App Review | `PARALLAX_ASC_KEY_ID`, `PARALLAX_ASC_ISSUER_ID`, `PARALLAX_ASC_KEY` (the `.p8` path) |
| `flathub` | the manifest for the `.deb` of `package linux` (`--url` where it will be downloaded) | a file to commit to `flathub/<id>` | none: nothing is sent |
| `microsoft-store` | an `.msix` (`--file`) | a submission, certified then published | `PARALLAX_MS_TENANT_ID`, `PARALLAX_MS_CLIENT_ID`, `PARALLAX_MS_CLIENT_SECRET` (an Azure AD app of Partner Center) |

- Keys are read at the moment of use and never printed or written anywhere; `--service-account` takes a path, because a
  command line is visible to other users. `--dry-run` checks the package and the keys and prints what it would send.
- Before sending, the package is checked against the store's rules (Play: package id, target API 36, 16 KB pages,
  not debuggable, upload-key signature; App Store: Info.plist, privacy manifest, profile, icon, signature).
- The Microsoft Store has no test track: its submission is published when certified, so it needs `--public` (`--wait`
  follows certification; `--notes <text>` sets every listing's release notes; `--dry-run` checks the credentials and
  the app).
- Tracks other than the test ones need `--public` (`--track production`; `--rollout 0.1` staged, `--draft`). For the
  App Store, `--public` waits for Apple to process the build, puts it on the app's App Store version (made, or the
  editable one reused), writes the [listing](publishing-listing.md) and submits it for App Review; Apple releases it
  when it approves. The app must exist in App Store Connect already (found by its bundle id).
- `publish flathub --url <https address of the .deb>` writes `<id>.yml` (the GNOME runtime, one module that unpacks the
  `.deb` and installs it under the app id) to `target/release/flathub/<id>/`, or points an existing one at the new
  release (its `# parallax: release package` source). Flathub takes no uploads: committing it to `flathub/<id>` and the
  pull request are yours. `app.id` must be a Flathub id (three or more parts). The module's paths follow
  cargo-packager's `.deb` and are not tried against flatpak-builder yet.
- Play needs `bundletool` and `jarsigner` (`PARALLAX_BUNDLETOOL` names a `bundletool` program or `.jar`); the App
  Store needs Xcode's `xcrun altool`, so on a Mac.
- Ported from [Prism](../third_party/prism/PORTED.md) and [nsh](../third_party/nsh/PORTED.md), not tried against a real
  store yet.


---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
