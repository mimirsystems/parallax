# Android release build errors

What `cargo parallax` says when an [Android release build](cli-android-release.md) cannot sign or build, and the fix each error names.

| Error | Fix it says |
|---|---|
| `ReleaseNotConfigured` | The `keytool -genkey` command and the `[android.release]` table to add; or drop `--release` |
| `KeystoreMissing` | The path is relative to `parallax.toml`; how to create one |
| `ReleaseKeyIncomplete` | `[android.release]` needs both `keystore` and `key_alias` |
| `PasswordInConfig` | Remove the key; the passwords come from the two env vars or the prompt |
| `NoPassword` | Set `PARALLAX_KEYSTORE_PASSWORD`, or run in a terminal |
| `EmptyPassword` | Which password is empty (keystore or key) and which env var to set or unset |
| `WrongKeystorePassword` | Check `PARALLAX_KEYSTORE_PASSWORD`, or unset it to be asked |
| `AliasNotInKeystore` | Fix `key_alias`; `keytool -list -keystore <path>` lists the aliases |
| Wrong key password | Gradle's own message (`Failed to read key <alias> from store …`), above `gradle failed` |

keytool's messages → errors is the `KEYTOOL_ERRORS` table; add a row for a new phrase.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
