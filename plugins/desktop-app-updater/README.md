# parallax-desktop-app-updater

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A desktop Parallax app that updates itself: check a release manifest, download, verify the signature, install. Built on
[cargo-packager-updater](https://github.com/crabnebula-dev/cargo-packager) (a dependency; Apache-2.0 OR MIT, no Tauri
runtime). Phones and the web answer `Error::NotAvailable`: they update through their stores.

```rust
use parallax_desktop_app_updater::{UpdaterConfig, check_for_update, download_update, install_update};

let config = UpdaterConfig::new(
    vec!["https://example.com/notes/{{target}}-{{arch}}/{{current_version}}".into()],
    PUBLIC_KEY,            // the minisign key that signed the releases
    env!("CARGO_PKG_VERSION"),
);
cx.spawn(async move |cx| {
    if let Some(update) = cx.update(|cx| check_for_update(config, cx))?.await? {
        // Ask the person, then:
        let downloaded = cx.update(|cx| download_update(&update, |p, _| show(p), cx))?.await?;
        cx.update(|cx| install_update(downloaded, cx))?.await?;
    }
    Ok::<_, Error>(())
}).detach();
```

The download's signature is checked before `install_update` can run; a bad one is `Error::SignatureRefused`. Release
files, their signatures and the manifest come from `cargo packager` (`cargo packager signer generate`); the
`cargo parallax` installer commands will wrap it.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none; the app talks to your update server |
| Libraries | cargo-packager-updater, so reqwest with rustls (ring) for https |
| https | plain `http` endpoints are refused in release builds |
| Windows | installing hands over to the installer and this process exits: save work first |
| Mac, Linux | installing replaces the app in place (an AppImage or the `.app`); the new version runs at the next start |

## Compatibility

| parallax-desktop-app-updater | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
