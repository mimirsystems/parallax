# parallax-inlay-web-view

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

A web page in a Parallax app: WKWebView, Android's WebView, WebView2, WPE WebKit. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-web-view = "0.10"
```

```rust
use parallax_inlay::{Inlay, NativeObject};
use parallax_inlay_web_view::{WebSession, WebSessionCommand, WebView};

// Once, kept in your view: the page lives on while it is off the screen.
let page = NativeObject::new(WebSession::new("https://example.com"), window, cx)?;
page.send_command(WebSessionCommand::Reload, cx);

// Where it shows:
Inlay::new("page", WebView::new(page.clone())).placeholder("Loading").size_full()
```

On Android the app declares what pages may ask the person for: `CAMERA`, `RECORD_AUDIO` with `MODIFY_AUDIO_SETTINGS`,
`ACCESS_FINE_LOCATION`. What a browser hides of another site's page is in
[inlay-media-web.md](https://github.com/xuckless/parallax/blob/main/docs/inlay-media-web.md).

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-web-view | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
