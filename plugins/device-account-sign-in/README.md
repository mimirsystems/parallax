# parallax-device-account-sign-in

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Sign in with the account the device already has: Apple's sheet on iPhone and Mac, Google's on Android.

```rust
use parallax_device_account_sign_in::{Request, sign_in};

let request = Request { google_server_client_id: Some("1234-web.apps.googleusercontent.com".into()), ..Request::default() };
sign_in(request, window, cx).detach_and_log_err(cx);   // Task<Result<Account, Error>>
```

Send `Account::id_token` to your server and verify it there with the provider's keys. Windows, Linux and browsers answer
`Error::NotAvailable`: use `parallax-web-sign-in`.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | iOS and macOS: the `com.apple.developer.applesignin` entitlement (`Default`) in the app's entitlements; Android: none |
| Libraries | `AuthenticationServices`; Android: `androidx.credentials`, `credentials-play-services-auth`, `googleid` (Google Play services) |
| Setup | Android: a Web OAuth client id in the Google Cloud console, and the app's signing key registered with an Android client |
| Native code | Apple: `AppleSignIn.swift` (ported from expo-apple-authentication); Android: `AccountRequest.kt` (ported from Flutter's google_sign_in), compiled by `cargo parallax` |

## Compatibility

| parallax-device-account-sign-in | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
