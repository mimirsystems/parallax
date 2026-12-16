# Start, translate, publish

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** `cargo parallax new` makes an app, `doctor` says what your machine is missing, a Cargo feature per
language ships your translations, `package` makes the installer, and `publish` sends it to the store's test track.

## The story

The first hour of an app is mostly tools: the Rust targets, an Android NDK, Xcode, a wasm-bindgen of the right
version. And the last hour is a store with its own rules. Parallax keeps both in one command, so that a failed build
tells you the one line that fixes it, and a package is checked against the store's rules before it is sent.

## Start

```sh
cargo install cargo-parallax --version "^0.10"
cargo parallax new myapp && cd myapp     # an app: the five files, on the facade only (`new --plugin` is a plugin)
cargo parallax doctor                     # one table of tools: found, wanted, and the command that fixes it
cargo parallax run                        # this desktop; `run android`, `run ios`, `run web` the others
```

`doctor` exits 1 when a tool some target needs is missing, and `run` and `build` check the same rows before their long
build, listing every unmet one with its fix. [The tool table](../docs/cli-doctor.md), [the CLI](../docs/cli.md), [your first app](../docs/new-app.md).

## Translate

The app's language is one global that follows the OS and changes live. English is built in; list the others as
features, each about 10 to 20 kB.

```toml
parallax = { version = "0.10", features = ["language-de", "language-ja"] }   # or "all-languages"
```

```rust
rust_i18n::i18n!("locales");                  // your own text: locales/de.yml, t!("greeting")
parallax::widgets::i18n::Language::choose(cx, Some("de"));   // pin one; None follows the OS again
```

The widgets' own text (a dialog's Dismiss, a calendar's day names) and numbers, dates and units follow the language
([i18n.md](../docs/i18n.md)). A language not listed shows in English.

## Package

```sh
cargo parallax build macos --release --dmg        # the Mac
cargo parallax package windows                    # NSIS; --format wix (MSI) or msix (the Store)
cargo parallax package linux                      # deb, then appimage and pacman with --format
cargo parallax build android --release --aab      # a signed App Bundle
```

The installers come from cargo-packager and go to `target/release/packages`. `[windows]` and `[privacy]` in
`parallax.toml` hold the Store identity and the privacy manifest ([publishing.md](../docs/publishing.md)).

## Publish

```sh
cargo parallax publish play --dry-run                       # checks the .aab and the key, sends nothing
cargo parallax publish play                                 # Play's internal test track
cargo parallax publish app-store --file App.ipa       # TestFlight; --public goes on to App Review
cargo parallax publish microsoft-store --file App.msix --public
cargo parallax publish flathub --url https://example.com/app_1.0_amd64.deb   # writes the manifest only
```

Keys come from the environment (`PARALLAX_PLAY_SERVICE_ACCOUNT`, `PARALLAX_ASC_KEY_ID`, `PARALLAX_MS_TENANT_ID`, and
the others in [publishing.md](../docs/publishing.md)), are read at the moment of use and are never printed. The package
is checked first: Play's target API and 16 KB pages, the App Store's privacy manifest, profile and icon. Anything but a
test track needs `--public`: for the App Store it submits the build for App Review (Apple releases it when it approves),
writing the texts and screenshots of a `store/` folder first ([publishing-listing.md](../docs/publishing-listing.md)). The
Microsoft Store has no test track, so its submission is published once certified. Flathub takes no uploads: `publish
flathub` writes the manifest and the pull request is yours. This is ported from Prism and not tried against a real store yet.

Up: [Install and first app](install.md). Back: [Ready-made parts](ready-made-parts.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
