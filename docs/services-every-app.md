# Services every app has

The 0.10 crates every app can add on every target: app storage and device and network info. Each is a
plugin on the facade ([plugins.md](plugins.md)); every function answers `Task<Result<_, Error>>` with the crate's own
`Error`, and a target without the thing answers `Error::NotAvailable`. Desktop-only crates: [services-desktop.md](services-desktop.md).

## App storage

[parallax-app-storage](../plugins/app-storage/): `Settings` (a string under a key, one file each, atomic writes; ported
from Prism's `FileStorage`), `app_folders` (data, config, cache, per target) and `set_secret`, `get_secret`,
`remove_secret`: GPUI's keychain on the desktops and iPhone, a Java class on Android (AES-GCM, key in the Keystore, ported
from Prism's `PrismSecurity.java`; [ledger](../third_party/prism/PORTED.md)), nothing in a browser. Files, not
`UserDefaults`, so Apple's reason list for it stays out.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
