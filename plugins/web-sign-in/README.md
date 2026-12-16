# parallax-web-sign-in

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Sign in through the OS's own browser, with OAuth's code exchange and PKCE.

```rust
use parallax_web_sign_in::{OAuth, sign_in};

let google = OAuth::google("1234-abc.apps.googleusercontent.com", "com.example.notes");
sign_in(google, window, cx).detach_and_log_err(cx);   // Task<Result<Tokens, Error>>
// Android: in on_app_opened, `if parallax_web_sign_in::finish_with_link(&link) { return; }`
```

Keep the refresh token with `parallax-app-storage`'s `set_secret`. The id token is checked for issuer, audience, expiry,
subject and nonce, not for its signature: verify it with the provider's keys on a server before trusting it there.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: none (`INTERNET` for the exchange comes with the app); iOS and macOS: none |
| Libraries | `ureq` (rustls) for the exchange, `sha2`, `getrandom`, `serde_json`; Android: `androidx.browser:browser` |
| Redirect | iPhone, Mac, Android: `<scheme>:/oauth`, the app's own link scheme (declare it, and list it at the provider); Windows, Linux: `http://127.0.0.1:<port>/callback` (list `http://127.0.0.1` as the provider allows) |
| Native code | Apple: `WebAuthSession.swift` (ported from expo-web-browser), Android: `SignInBrowser.java`, compiled by `cargo parallax` |
| Browsers | `Error::NotAvailable` |

## Compatibility

| parallax-web-sign-in | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
