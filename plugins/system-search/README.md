# parallax-system-search

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The system's search: put what the app has in Spotlight, and hear which result the person tapped.

```rust
use parallax_system_search::{SearchItem, index, listen, remove};

listen(cx)?;                                                                                  // once, at launch
index(&[SearchItem::new("note-42", "Shopping list").description("Milk, eggs").keywords(["groceries"])], cx)
    .detach_and_log_err(cx);
remove(&["note-42"], cx).detach_and_log_err(cx);
```

A tapped result arrives as `AppOpened { by: SystemSearch, page: <the item's id> }`, the app started if it was closed.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none |
| Libraries | iPhone and Mac: `CoreSpotlight` |
| Native code | Apple: `SystemSearch.swift`, compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable`: Android (see [services-opened.md](../../docs/services-opened.md)), Windows, Linux and the web |

## Compatibility

| parallax-system-search | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
