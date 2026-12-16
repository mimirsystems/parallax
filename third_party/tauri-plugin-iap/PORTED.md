# Code ported from tauri-plugin-iap

[Choochmeque/tauri-plugin-iap](https://github.com/Choochmeque/tauri-plugin-iap) is MIT (`LICENSE` here, shipped as
`LICENSE-TAURI-PLUGIN-IAP`). One row per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit:
`51f529c`. No Tauri framework code is taken.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `android/src/main/java/app/tauri/iap/IapPlugin.kt` | `51f529c` | `plugins/in-app-purchases/android/kotlin/io/github/xuckless/parallax/purchases/Billing.kt` | port (Kotlin) | Tauri's plugin base, `Invoke` and argument classes, subscription offers, upgrades and downgrades, profile ids, `consumePurchase`, history, the `purchaseUpdated` event. Changed: one object with one client; answers to Rust's pointer as JSON; purchases are acknowledged as they arrive; the product type is found by asking one-time products, then subscriptions |
| `src/windows.rs`, `ios/Sources/IapPlugin.swift`, `macos/Sources/IapPlugin.swift` | `51f529c` | none yet | oracle | Windows (Microsoft Store) is not ported: those targets answer `NotAvailable`. Apple's side is Prism's StoreKit 2 bridge (`PrismPurchases.swift`), checked against this plugin's |
