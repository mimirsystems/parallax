# Code ported from robius

[project-robius/robius-authentication](https://github.com/project-robius/robius-authentication) is `MIT` (its Cargo.toml; the
repository carries no licence file, so `LICENSE` here is the MIT text with its authors, shipped as `LICENSE-ROBIUS`). One row
per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit: `17c6a25`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `src/sys/windows/mod.rs` | `17c6a25` | `plugins/biometric-unlock/src/windows.rs` | port | the credential-dialog fallback (`fallback.rs`), the `uwp` feature, Bitwarden's focus tricks (the owner window is the app's own), the policy builder, `Context`. Changed: runs on its own thread with the app's window handle; answers as the crate's `Error` |
| `src/sys/apple.rs` | `17c6a25` | `plugins/biometric-unlock/apple/Biometric.swift` | oracle (Rust over objc2 to Swift) | the policy builder, companion and wrist policies. The policy choice (biometrics only, or with the passcode) is this crate's `allow_passcode` |
| `src/sys/windows.rs` (robius-location) | `1974355` | `plugins/location/src/windows.rs` | port | the `Handler` trait, `Manager`, tokio, `StatusChanged` (the position event is `PositionChanged`), `time` (never made). Changed: calls run on a thread of their own and answer JSON; `PositionChanged` streams fixes; the windows crate is 0.62 |
| `src/sys/apple/mod.rs`, `delegate.rs` (robius-location) | `1974355` | `plugins/location/apple/Location.swift` | oracle (Rust over objc2 to Swift) | the `Handler` trait, the objc2 delegate class, `Access`. Added: the permission as a word (`limited` for reduced accuracy) |
| `src/sys/android/mod.rs`, `LocationCallback.java` (robius-location) | `1974355` | `plugins/location/android/java/io/github/xuckless/parallax/location/Location.java` | oracle (Rust over JNI to Java) | the `Handler` trait, the pointer-pair callbacks, `Access`. Changed: `requestSingleUpdate` before API 30; the permission through `Permissions.java` |
