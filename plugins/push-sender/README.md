# parallax-push-sender

Send a push notification from **your server** to a Parallax app. Use it in an Axum handler, a worker or a cron job. It is
not a UI crate: it has no GPUI and no facade dependency, and it runs no server of its own. The device side is
[`parallax-push-notifications`](../push-notifications/README.md).

One `Push` (title, subtitle, body, `link`, `data`, `silent`, `badge`) becomes the right request for each service, with the
keys the device reads, so a tap opens `link` on every target.

| Service | Key you hold |
|---|---|
| APNs (iPhone, Mac) | the `.p8` key, its key id and your team id |
| FCM v1 (Android with Firebase) | the service account JSON |
| Web Push and UnifiedPush | a VAPID private key |
| WNS (Windows, MSIX) | your Entra app's client credentials |

```rust
use parallax_push_sender::{Push, PushError, Sender, Subscription, apns::ApnsKey, fcm::ServiceAccount};

async fn notify(subscription_json: &str) -> Result<(), PushError> {
    let sender = Sender::new()?
        .apns(ApnsKey::from_p8(&std::fs::read_to_string("AuthKey_ABC123.p8")?, "ABC123", "TEAM123456")?)
        .fcm(ServiceAccount::from_json(&std::fs::read_to_string("service-account.json")?)?);
    // The JSON the app got from `PushSubscription` and sent to your server.
    let subscription = Subscription::from_json(subscription_json)?;
    match sender.send(&subscription, &Push::new().title("Order shipped").body("It arrives tomorrow").link("/orders/42")).await {
        Err(PushError::Gone) => { /* delete the subscription: the app was removed or the token changed */ Ok(()) }
        other => other,
    }
}
```

- Keys come from you and are never logged; `Debug` of a request hides the device token and credentials.
- Without the default `send` feature there is no HTTP client: you get the requests (`apns::request` and friends) and Web
  Push encryption and decryption in pure Rust, to send with your own client.
- Endpoints a subscription names are checked: public HTTPS only, unless you `trust_origin` your own distributor.
- Ported from Prism's `prism-push` (MIT), used under MIT: [ledger](../../third_party/prism/PORTED.md).
