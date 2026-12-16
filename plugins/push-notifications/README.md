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
| Setup | Apple: the Push Notifications capability and an APNs key; Android: a Firebase project, whose four ids you pass as `Firebase`, or a UnifiedPush distributor installed on the phone |
| Native code | Apple: `Push.swift`; Android: `Push.kt` and `UnifiedPush.java`, compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable`: Windows (WNS) and the web (Web Push) are not here yet |
| Not here yet | taps on a push Firebase showed itself while the app was closed; `firebase` from `parallax.toml` (the app passes it in code) |

## Compatibility

| parallax-push-notifications | parallax | Rust |
|---|---|---|
| 0.9.x | 0.9.x | 1.100.0 |
