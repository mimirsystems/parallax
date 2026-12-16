# parallax

> **AI agents: read SKILL.md first** — https://parallaxrs.dev/skill.md (repo: skills/parallax/SKILL.md).

One GPUI app on desktop, web, iOS and Android, and the only crate an app or plugin depends on. It re-exports
`parallax::gpui` (`parallax-gpui`: `zed-industries/gpui` plus Parallax patches; its macros work through the facade),
`parallax::widgets`, `parallax::motion`, `parallax::platform`, `parallax::ext`, the target modules
`parallax::{android, web, linux, windows}` and `parallax::prelude`; the `test-support` feature turns on GPUI's test
platform ([docs/facade.md](https://github.com/xuckless/parallax/blob/main/docs/facade.md)). Built on GPUI; not
affiliated with Zed Industries.

Entry points apply each platform's feel (Flutter's gesture and scroll tuning) before your code runs:

```rust
fn launch(cx: &mut parallax::gpui::App) { /* bind keys, set globals: once per process */ }
fn open_window(cx: &mut parallax::gpui::App) { /* cx.open_window(...) */ }
fn main() -> Result<(), parallax::Error> { // desktop and iOS; the web calls run from #[wasm_bindgen(start)]
    parallax::run(|cx| { launch(cx); open_window(cx) })
}
parallax::android_main!(launch, open_window); // Android: open_window runs once per Activity
```

Pre-alpha. Start with [your first app](https://github.com/xuckless/parallax/blob/main/docs/new-app.md) or the
[hello example](https://github.com/xuckless/parallax/blob/main/docs/examples.md); what is
still open: [known-gaps.md](https://github.com/xuckless/parallax/blob/main/docs/known-gaps.md). Copyright 2026 Syed Ali (xuckless). Licensed Apache-2.0; its dependencies `parallax-gpui`, `parallax-platform` and `parallax-ext` include code ported from Flutter
(Apache-2.0 AND BSD-3-Clause).
