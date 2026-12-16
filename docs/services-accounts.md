# Accounts, purchases and the device's locks

The 0.10 crates about who the person is and what they paid for. Each is a plugin on the facade
([plugins.md](plugins.md)); every function answers `Task<Result<_, Error>>` with the crate's own `Error`, and a target
without the thing answers `Error::NotAvailable`. Others: [services-every-app.md](services-every-app.md),
[services-desktop.md](services-desktop.md).

## Web sign-in

[parallax-web-sign-in](../plugins/web-sign-in/): `sign_in(OAuth, window, cx)` opens the provider's page in the OS's own
browser and answers `Tokens`: the authorization code flow with PKCE (S256), `state`, and for `openid` a nonce and the id
token's issuer, audience, expiry and subject checks. `refresh` swaps a refresh token for new tokens. Tokens print hidden.

- iPhone and Mac: `ASWebAuthenticationSession`, ported from expo-web-browser's `WebAuthSession.swift`, caught by the
  app's scheme (`<scheme>:/oauth`).
- Android: a Custom Tab; the app hands the link it was opened by to `finish_with_link` (`on_app_opened`).
- Windows and Linux: the default browser and one request to `http://127.0.0.1:<port>/callback` (RFC 8252), answered
  with a plain page and then closed.
- The OAuth code is Prism's `oauth.rs` ([ledger](../third_party/prism/PORTED.md), [expo](../third_party/expo/PORTED.md)),
  without discovery, registration and revocation. A browser answers `NotAvailable`.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
