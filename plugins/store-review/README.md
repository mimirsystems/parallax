# parallax-store-review

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Ask for a rating with the store's own prompt.

```rust
use parallax_store_review::{is_available, request_review};

request_review(window, cx).detach_and_log_err(cx);   // Task<Result<(), Error>>; the store decides whether it shows
```

Ask after something good happened, not at launch. The store limits how often the prompt shows and does not say what the
person chose.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | `StoreKit`; Android: `com.google.android.play:review` (needs Google Play on the phone) |
| Native code | Apple: `StoreReview.swift`, Android: `StoreReview.kt` (both ported from expo-store-review), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` |

## Compatibility

| parallax-store-review | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
