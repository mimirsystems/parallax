# Passkeys

How an app makes and uses passkeys with [parallax-passkeys](../plugins/passkeys/) and what its domain must serve.

```rust
create_passkey(options_json, window, cx)        // Task<Result<String, Error>>
sign_in_with_passkey(options_json, window, cx)  // Task<Result<String, Error>>
passkeys_are_supported(cx)                      // bool
```

The options come from the server and the answer goes back to it, both as WebAuthn's JSON
(`PublicKeyCredentialCreationOptionsJSON` → `RegistrationResponseJSON`, `PublicKeyCredentialRequestOptionsJSON` →
`AuthenticationResponseJSON`). The crate makes no challenge and checks no answer: a server library does (webauthn-rs,
SimpleWebAuthn, …). Put `rp.id` and `rpId` in the options; only a page may leave them out.

A request is one future, the open sheet, racing its window's end ([lib.rs](../plugins/passkeys/src/lib.rs)): it answers
once, and dropping the task or closing the window closes the sheet. Errors are one enum
([error.rs](../plugins/passkeys/src/error.rs)).

## The domain

Passkeys belong to a domain (`rp.id`, say `example.com`), and an app may use them only when the domain names the app.
Without the link the answer is `AppNotLinkedToDomain`. Serve both over https, with no redirect, as `application/json`.

**iOS and macOS**: `https://example.com/.well-known/apple-app-site-association`, with the Apple team id and the app id:

```json
{ "webcredentials": { "apps": ["ABCDE12345.com.example.app"] } }
```

and the app signed with this entitlement:

```xml
<key>com.apple.developer.associated-domains</key>
<array><string>webcredentials:example.com</string></array>
```

Apple fetches the file through its CDN, which can lag by a day; `webcredentials:example.com?mode=developer` skips it on a
development build (with Associated Domains Development on in the device's developer settings).

**Android**: `https://example.com/.well-known/assetlinks.json`, with the SHA-256 of the key the app is signed with (Play's
own when Play signs it; the debug key's is another entry):

```json
[{ "relation": ["delegate_permission/common.handle_all_urls", "delegate_permission/common.get_login_creds"],
   "target": { "namespace": "android_app", "package_name": "com.example.app",
               "sha256_cert_fingerprints": ["AB:CD:…"] } }]
```

The server must also accept the app's origin: `android:apk-key-hash:<that SHA-256 as base64url>`, where Apple and Windows
answer `https://example.com`.

**The web**: nothing to serve; the page must be on the domain or below it. **Windows**: nothing is checked.

## parallax.toml

`cargo parallax` can't sign an app with the entitlement yet: `[ios]` has no entitlements key, and
`[macos] entitlements` ([cli-macos-signing.md](cli-macos-signing.md)) signs the bundle without the provisioning profile
macOS wants for this one. Until it can, sign again by hand: `codesign --force --entitlements app.entitlements --sign
<identity> <app>`, with a profile that has Associated Domains copied in (`embedded.mobileprovision` on iOS,
`Contents/embedded.provisionprofile` on macOS). Android needs nothing: `app.id` is the package name.

## Targets

| Target | Through | Limits |
|---|---|---|
| iOS 17, macOS 12 | `ASAuthorizationController`, over GPUI's window ([apple.rs](../plugins/passkeys/src/apple.rs)) | Platform passkeys only: no security keys, no extensions. `excludeCredentials` from iOS 17.4 and macOS 14.4. No passkey here: the sheet offers another device, so `NoPasskeyForThisSite` never comes |
| Android, API 28 | androidx.credentials' `CredentialManager` ([Passkeys.kt](../plugins/passkeys/android/kotlin/io/github/xuckless/parallax/passkeys/Passkeys.kt)) | The JSON passes as it is. Needs a provider: below Android 14 that is Google Play services |
| Web | `navigator.credentials` ([web.rs](../plugins/passkeys/src/web.rs)) | https or localhost; call it from a click or key handler. Having no passkey looks like a cancel. No extensions before Chrome 129, Firefox 119, Safari 18.4 |
| Windows 10 1903 | `webauthn.dll` ([windows.rs](../plugins/passkeys/src/windows.rs)) | No extensions. Windows Hello's older RSA passkeys come without `publicKey` in the response; it is in `attestationObject` |
| Linux | none | `NotSupportedOnThisTarget`: there is no settled system API (the credentials portal is a draft). Offer another way to sign in when `passkeys_are_supported` is `false` |

The options' `timeout` is a hint: only the browser and Android's provider see it. The JSON and the error names have tests that run on every host.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
