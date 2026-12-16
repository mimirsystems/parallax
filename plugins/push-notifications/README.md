# parallax-push-notifications

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The device's push token, and the pushes that reach the app, on Apple's push service, Firebase and UnifiedPush.

```rust
use parallax_push_notifications::{Firebase, PushEvent, listen, register};

listen(cx, |event, _cx| match event {                    // once, at launch, with or without a window
    PushEvent::Token(subscription) => send_to_my_server(subscription),
    PushEvent::Message(push) => println!("{:?}", push.title),
    PushEvent::Failed(words) => eprintln!("{words}"),
})?;
register(Some(Firebase::new(app_id, api_key, project_id, sender_id)), window, cx);   // Task<Result<PushSubscription, Error>>
```

A tapped push is an `AppOpened` by `OpenedBy::Notification` (through `parallax-notifications`). Sending pushes is your server's job; this crate
does not send.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `POST_NOTIFICATIONS`, `INTERNET`; iPhone: the `aps-environment` entitlement and `UIBackgroundModes: remote-notification` (written for you); the Mac: set the push entitlement yourself |
| Libraries | Android: `firebase-messaging`; Apple: none |
| Setup | Apple: the Push Notifications capability and an APNs key; Android: a Firebase project, whose four ids go in `[android.firebase]` of `parallax.toml` (or you pass them as `Firebase`), or a UnifiedPush distributor installed on the phone |
| Native code | Apple: `Push.swift`; Android: `Push.kt`, `FirebaseTapReader.kt` and `UnifiedPush.java`, compiled by `cargo parallax` |
| Windows | WNS through the Windows App SDK's `PushNotificationManager` (`src/windows.rs`, its projection in `src/windows_app_sdk.rs`); the app must be an MSIX (`cargo parallax package windows --format msix`) with `[windows] wns_app_id` and `wns_remote_id` (the Entra app registration's application and object ids). A push for a closed app starts it through the manifest's COM server: `started_by_push()` is true, so open no window, and the process ends once `listen`'s handler has the push. A channel lasts 30 days: `register` at each launch, and it renews itself a day before it expires (a `Token` event). Not run on a PC yet |
| The web | Web Push with a VAPID key: serve `WEB_PUSH_WORKER` (`web/push-worker.js`, ported from Prism) from the app's origin and call `register_web_push(vapid_public_key, worker_url, cx)` from a click; the token is the browser's subscription as JSON |
| Other targets | `Error::NotAvailable`: Linux |
| Not here yet | the web's tap as an `AppOpened` |

## Compatibility

| parallax-push-notifications | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
