# Code ported from tauri-plugin-iap

[Choochmeque/tauri-plugin-iap](https://github.com/Choochmeque/tauri-plugin-iap) is MIT (`LICENSE` here, shipped as
`LICENSE-TAURI-PLUGIN-IAP`). One row per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit:
`51f529c`. No Tauri framework code is taken.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `android/src/main/java/app/tauri/iap/IapPlugin.kt` | `51f529c` | `plugins/in-app-purchases/android/kotlin/io/github/xuckless/parallax/purchases/Billing.kt` | port (Kotlin) | Tauri's plugin base, `Invoke` and argument classes, subscription offers, upgrades and downgrades, profile ids, `consumePurchase`, history, the `purchaseUpdated` event. Changed: one object with one client; answers to Rust's pointer as JSON; purchases are acknowledged as they arrive; the product type is found by asking one-time products, then subscriptions |
| `src/windows.rs` (`get_store_context`, `query_associated_products`, `convert_store_product_to_product`, `purchase`, `restore_purchases`, `app_product_id`, `formatted_price_to_micros`) | `51f529c` | `plugins/in-app-purchases/src/windows.rs` | port (Rust) | the Tauri plugin and events, subscription offers and trial phases, the Store ID key, consuming, the purchase-token envelope, product status. Changed: answers are the crate's JSON; each call blocks on its own thread; the Store's licence-change event feeds `watch` |
| `ios/Sources/IapPlugin.swift`, `macos/Sources/IapPlugin.swift` | `51f529c` | none yet | oracle | Apple's side is Prism's StoreKit 2 bridge (`PrismPurchases.swift`), checked against this plugin's |
