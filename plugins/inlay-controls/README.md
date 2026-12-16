# parallax-inlay-controls

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The OS's own controls in a Parallax app: switch, slider, stepper, segmented control, button, menu button, date picker, colour well. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-controls = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_controls::{Slider, SliderInlayExt as _};

Inlay::new("volume", Slider::new(self.volume)) // from 0 to 1
    .accessibility_label("Volume")
    .on_value_changed(cx.listener(|this, value: &f64, _, cx| {
        this.volume = *value;
        cx.notify();
    }))
```

Windows, Linux and the web have no such controls to borrow, so Parallax's own widget stands in there.

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-controls | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
