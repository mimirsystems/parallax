# Installers and stores

`cargo parallax package` wraps the release build in what people install; `cargo parallax publish` sends it to a store.
Both are for the OS they run on and read `parallax.toml` and the Cargo package: the name, id, version, description and
icon.

## Package

`cargo parallax package <target> [--format <name>]…`

| Target | Formats (first is the default) | Made by |
|---|---|---|
| `windows` | `nsis` (an `.exe` installer), `wix` (MSI) | [cargo-packager](https://github.com/crabnebula-dev/cargo-packager) 0.11 |
| `linux` | `deb`, `appimage`, `pacman` | cargo-packager |
| `macos` | `dmg` | `build macos --release --dmg` ([cli-macos-signing.md](cli-macos-signing.md)) |

- The packages go to `target/release/packages`. The app's `assets` ride along.
- The Mac is its own row because cargo-packager would make a second `.app` and drop the plugins' Info.plist and the
  signature `build macos` already writes.
- Windows signing, the Microsoft Store's MSIX and Linux's other formats are not here yet: see [Publish](#publish).
- The updater ([services-desktop.md](services-desktop.md)) reads the release files and signatures cargo-packager writes.

## Publish

Written in the commits that follow; this page grows with them.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
