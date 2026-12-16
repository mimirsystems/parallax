# parallax-app-storage

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

What every Parallax app needs and nothing asks the person for: settings, the right folders, and secrets.

```rust
use parallax_app_storage::{Settings, app_folders, set_secret, get_secret};

let settings = Settings::open("com.example.notes")?;        // on the main thread
settings.set("theme", "dark", cx).detach();                 // Task<Result<(), Error>>
let theme = settings.get("theme", cx);                      // Task<Result<Option<String>, Error>>

let folders = app_folders("com.example.notes")?;            // data, config, cache
set_secret("com.example.notes", "token", &token, cx);       // in the keychain, not a file you wrote
```

Settings are one file per key (a `localStorage` item in a browser), written whole or not at all. They are files and not
`UserDefaults`, so Apple's required-reason list for that API stays out of the app. Values are strings: use any format.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | `dirs` on the desktops; `web-sys` in browsers |
| Folders | desktops: the OS's data, config and cache folders under the app id; iOS: `Library/Application Support` and `Caches` in the sandbox; Android: `getFilesDir()` and `getCacheDir()` |
| Secrets | macOS and iOS: the Keychain; Windows: the Credential Manager; Linux: the Secret Service (needs a keyring running); Android: AES-GCM with a key in the Android Keystore, files in `files/secure` (exclude them from backups: the key does not come back); browsers: `Error::NotAvailable` |
| Native code | Android: one Java class, `SecureStore` (ported from Prism), compiled by `cargo parallax` |

## Compatibility

| parallax-app-storage | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
