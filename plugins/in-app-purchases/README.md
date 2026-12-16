# parallax-in-app-purchases

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Products, buying, what the person owns and when it changes, on the App Store and Google Play.

```rust
use parallax_in_app_purchases::{PurchaseState, products, purchase, watch};

watch(window, cx, |owned, _cx| println!("owns {owned:?}"))?;           // now, and on every change
let shelf = products(&["pro.unlock"], window, cx);                       // Task<Result<Vec<Product>, Error>>
purchase("pro.unlock", None, window, cx);                                // Task<Result<PurchaseState, Error>>
```

A purchase ends in `Purchased`, `Pending` or `Cancelled`. Send the person's receipt to your own server when the app needs
proof: this crate trusts StoreKit's verified transactions and Play's purchase state.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | Android: `com.android.vending.BILLING`; iOS and macOS: the In-App Purchase capability |
| Libraries | `StoreKit`; Android: `com.android.billingclient:billing` |
| Setup | register the products in App Store Connect and Play Console; Play needs the app uploaded to a testing track |
| Native code | Apple: `Purchases.swift` (ported from Prism), Android: `Billing.kt` (ported from tauri-plugin-iap), compiled by `cargo parallax` |
| Windows | the Microsoft Store's `StoreContext` (`src/windows.rs`, ported from tauri-plugin-iap); the app must be packaged for the Store (MSIX) with its add-ons in Partner Center, and `account` is ignored |
| Not here yet | subscription offers and upgrades, consumables, a Windows trial phase |

## Compatibility

| parallax-in-app-purchases | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
