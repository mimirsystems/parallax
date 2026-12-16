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

## Device account sign-in

[parallax-device-account-sign-in](../plugins/device-account-sign-in/): `sign_in(Request, window, cx)` answers an
`Account` (provider, id, email, name, `id_token` for the server) and `sign_out` forgets it. Apple's sheet on iPhone and
Mac, ported from expo-apple-authentication (needs the Sign in with Apple entitlement); on Android Credential Manager's
Google ID option, ported from Flutter's google_sign_in (needs the server's web client id). Other targets answer
`NotAvailable`: use web sign-in. Ledgers: [expo](../third_party/expo/PORTED.md), [flutter](../third_party/flutter/PORTED.md).

## In-app purchases

[parallax-in-app-purchases](../plugins/in-app-purchases/): `products`, `purchase` (ends in one of `Purchased`, `Pending`,
`Cancelled`, on every store), `owned`, `restore` and `watch` (called now and on every change: another device, a refund, an
approved Ask to Buy). StoreKit 2 on iPhone and Mac, ported from Prism's `PrismPurchases.swift`; Google Play Billing on
Android, ported from tauri-plugin-iap's `IapPlugin.kt` (one client, purchases acknowledged as they arrive). Subscription
offers, upgrades and consumables are not here yet. Windows is the Microsoft Store's `StoreContext`, ported from
tauri-plugin-iap's `windows.rs` (the app must be packaged for the Store; `account` is ignored; `watch` follows the Store's
licence-change event). Linux and the web answer `NotAvailable`. Ledgers: [prism](../third_party/prism/PORTED.md),
[tauri-plugin-iap](../third_party/tauri-plugin-iap/PORTED.md).

## Store review

[parallax-store-review](../plugins/store-review/): `request_review` shows the store's own rating prompt (StoreKit's on
iPhone and Mac, Google Play's in-app review on Android; the store decides whether it appears) and `is_available` says
whether it can (not on TestFlight, not without Google Play). Ported from expo-store-review
([ledger](../third_party/expo/PORTED.md)). Other targets answer `NotAvailable`.

## Biometric unlock

[parallax-biometric-unlock](../plugins/biometric-unlock/): `status` (the sensor, whether a face or finger is enrolled, whether
the device has a passcode) and `authenticate(reason, allow_passcode)`. LocalAuthentication on iPhone and Mac, Android's
`BiometricPrompt` ported from Prism's `PrismSecurity.java`, Windows Hello ported from robius-authentication
([ledgers](../third_party/robius/PORTED.md), [prism](../third_party/prism/PORTED.md)). It checks the person; it does not
bind a secret to the check. Linux and the web answer `NotAvailable`.

## Screen control

[parallax-screen-control](../plugins/screen-control/): `lock_orientation` (Android), `hide_from_capture` (Android's
`FLAG_SECURE`, Windows' `WDA_EXCLUDEFROMCAPTURE`, the Mac's `sharingType`) and `keep_screen_on` (Android, iPhone); each
answers `NotAvailable` where the OS has no such call (iPhone cannot lock or hide yet: that needs the app's root view
controller). Follows expo-screen-orientation, expo-screen-capture and expo-keep-awake
([ledger](../third_party/expo/PORTED.md)).

## Print

[parallax-print](../plugins/print/): `print_pdf(path, job_name)` shows the OS's print dialog for a PDF file: UIKit's on
iPhone, PDFKit's on the Mac, Android's print service. Ported from expo-print ([ledger](../third_party/expo/PORTED.md)),
without its HTML rendering: render to a PDF first. Linux hands the file to the desktop's print portal through ashpd
([linux.rs](../plugins/print/src/linux.rs): `PreparePrint`, then `Print`; no GTK). Windows shows the common print dialog
(`PrintDlgExW`) and draws each page of the PDF as the bitmap `Windows.Data.Pdf` renders onto the printer
([windows.rs](../plugins/print/src/windows.rs)); it prints the dialog's pages (all, or the page ranges typed, up to 16 of them; there is no selection or current page in a
PDF), once, and the dialog opens on the window's own thread. The path must be one the app may open. The web answers `NotAvailable`.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
