# Code ported from Prism

[0xtlt/prismsdk](https://github.com/0xtlt/prismsdk) is `MIT OR Apache-2.0` (`LICENSE` here is its MIT file, shipped as
`LICENSE-PRISM`). Parallax uses it under MIT. One row per file that ports it, with what it left out (AGENTS.md porting
rules 3, 4, 10). Pinned commit: `d8dad480158b9d1a207f745b6b2db30dd6a69bdf`. Its renderers and UI are not taken.

| Prism path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `crates/prism-core/src/storage.rs` (`FileStorage`) | `d8dad48` | `plugins/app-storage/src/settings_files.rs` | port | the `Storage` trait, `MemoryStorage`, the synced `Cloud` store and its handlers, the `App` methods (`data_dir`, `cloud_storage`), `eprintln!` (errors are returned). Changed: methods return `Result`; the key is percent-encoded the same way |
| `crates/prism-cli/platform/android/java/dev/prism/PrismSecurity.java` (Secrets: `file`, `keystore`, `aesKey`, `set` and `get` of kind 0) | `d8dad48` | `plugins/app-storage/android/java/io/github/xuckless/parallax/appstorage/SecureStore.java` | port | the biometric kind (RSA-wrapped key, `BiometricPrompt`: the biometric crate's), the device owner checks, passkeys and web sign-in, `PrismHost.context`, `PrismDevice.reply`/`fail` (values are returned, errors thrown). The stored bytes keep Prism's kind-0 layout (`[0][iv 12][AES-GCM]`) |
| `crates/prism-http/src/oauth.rs` (`OAuth`, `Tokens`, `Pkce`, `parse_callback`, `parse_token_response`, `check_id_token`, `secure`, the encoders) | `d8dad48` | `plugins/web-sign-in/src/oauth.rs` | port | discovery (RFC 8414 and OIDC), dynamic registration, revocation, the stored registration, the `Request` type and `AsyncApp` helpers (a `ureq` post on a background thread, `src/system.rs`), `Hidden` (a `Secret` type), the tests. Changed: errors are the crate's `Error`; random bytes return a `Result` instead of `expect`; the redirect scheme is `<app scheme>:/oauth`; only the code flow stays; the Google preset takes the app's scheme |
