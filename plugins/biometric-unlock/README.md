# parallax-biometric-unlock

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Ask the person to prove it is them: face, finger, or the device's code.

```rust
use parallax_biometric_unlock::{authenticate, status};

authenticate("Unlock your notes", true, window, cx).detach_and_log_err(cx);   // Task<Result<(), Error>>
```

This checks the person. It does not hold a secret behind the check: keep secrets with `parallax-app-storage`.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `USE_BIOMETRIC`; iOS: `NSFaceIDUsageDescription` in Info.plist (the reason Face ID shows); macOS and Windows: none |
| Libraries | `LocalAuthentication`; Windows: WinRT `UserConsentVerifier` (the `windows` crate) |
| Native code | Apple: `Biometric.swift`, Android: `Biometric.java` (ported from Prism), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` |
| Not here | Windows without Hello (robius' credential dialog is not ported: `NotSetUp`) |

## Compatibility

| parallax-biometric-unlock | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
