# parallax-receive-shared-content

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Your app in the share sheet: text, links, pictures and files other apps share arrive as `AppOpened { by: SharedContent }`.

```rust
use parallax_receive_shared_content::{listen, shared_items};

listen(cx);                                         // once, at launch (iPhone)
parallax::on_app_opened(cx, |opened, cx| {
    if opened.by == parallax::OpenedBy::SharedContent {
        for item in shared_items(&opened).unwrap_or_default() { /* item.kind, item.value, item.name */ }
    }
});
```

A picture, video, sound or file is the path of a copy the app owns, kept a day.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | iPhone: an App Group `group.<app id>`; Android: none |
| Libraries | none |
| Native code | Android: `ShareIntentReader.kt` and an `<activity-alias>` with `SEND` filters; iPhone: a share extension (`apple/extension`) and `ReceiveShared.swift`, compiled by `cargo parallax` |
| Setup | iPhone: register the App Group `group.<app id>` for the app and its `<app id>.ParallaxShare` extension with your team; the app's id is also its link scheme |
| Other targets | nothing arrives: the Mac, Windows, Linux and the web |

## Compatibility

| parallax-receive-shared-content | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
