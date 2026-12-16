# parallax-inlay

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Real OS views inside a [Parallax](https://xuckless.github.io/parallax/) app: switches, maps, video, glass bars, each an
ordinary element with a hole of any shape. This crate is the engine (pools, one batch per frame, synchronous
measuring, lifecycle); the views come from plugins on it.

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-controls = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_controls::{Switch, SwitchInlayExt as _}; // a plugin on this crate

Inlay::new("wifi", Switch::new(self.wifi)) // an id, and what to show
    .accessibility_label("Wi-Fi")
    .on_toggled(cx.listener(|this, on: &bool, _, cx| {
        this.wifi = *on;
        cx.notify();
    }))
```

Ready-made views: `parallax-inlay-controls`, `-app-bars`, `-web-view`, `-video`, `-map`, `-camera`, `-pdf` and
`-pay-button`. To wrap your own Swift or Kotlin view: [Make your own
inlay](https://xuckless.github.io/parallax/docs/make-an-inlay.html).

## Compatibility

| parallax-inlay | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
