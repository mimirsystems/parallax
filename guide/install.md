# Install and first app

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** install Rust and one tool, write three small files, and run the same app on your desktop, a phone or a
browser. Per-target SDKs are on [Platforms](platforms.md).

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo install cargo-parallax --version "^0.10"
cargo new --lib myapp && cd myapp
```

## Files

`rust-toolchain.toml` is the line's Rust (1.100.0 on 0.10) plus the mobile and web targets:

```toml
[toolchain]
channel = "1.100.0"
targets = ["aarch64-linux-android", "x86_64-linux-android", "aarch64-apple-ios", "aarch64-apple-ios-sim", "wasm32-unknown-unknown"]
```

`Cargo.toml` depends on the facade only ([The facade](facade.md)):

```toml
[lib]
crate-type = ["cdylib", "rlib"]   # the Android .so and the web .wasm; rlib for main.rs

[dependencies]
parallax = "0.10"
log = "0.4"
```

`parallax.toml` names the app:

```toml
[app]
name = "My App"
id = "com.example.myapp"
```

## The code

`src/lib.rs`, shared by every target:

```rust
use parallax::prelude::*;

struct Counter { taps: u32 }

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().gap(px(12.)).p(px(24.))
            .child(format!("Tapped {} times", self.taps))
            .child(Button::new("tap").variant(ButtonVariant::Primary).child("Tap").on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| { this.taps += 1; cx.notify(); }),
            ))
    }
}
```

The entry points (`launch`, `open_window`, `main.rs`, Android's `android_main!`, the web's `start`) are in
[docs/new-app-code.md](../docs/new-app-code.md). Then:

```sh
cargo parallax run            # this machine's desktop; add android, ios or web
```

Next: [Make your own widget](make-a-widget.md), [Widgets](widgets.md), [Platforms](platforms.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
