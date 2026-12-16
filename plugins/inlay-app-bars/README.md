# parallax-inlay-app-bars

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The OS's own chrome over a Parallax app: a glass tab bar, toolbars and a floating button. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-app-bars = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_app_bars::{BarItem, TabBar, TabBarInlayExt as _};

let tabs = [BarItem::new("home", "Home"), BarItem::new("search", "Search")];
Inlay::new("tabs", TabBar::new(tabs, self.tab.clone()))
    .on_item_selected(cx.listener(|this, id: &SharedString, _, cx| {
        this.tab = id.clone();
        cx.notify();
    }))
```

On Windows, Linux and the web Parallax's own bar stands in.

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-app-bars | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
