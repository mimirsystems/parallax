<p align="center"><img src="assets/brand/wordmark.svg" alt="Parallax" height="44"></p>
<p align="center"><a href="https://crates.io/crates/parallax"><img src="https://img.shields.io/crates/v/parallax?label=crates.io&color=FF4A1C" alt="Latest release on crates.io"></a> <a href="https://docs.rs/parallax"><img src="https://img.shields.io/docsrs/parallax" alt="docs.rs"></a> <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Apache-2.0"></a></p>

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

<p align="center"><img src="assets/brand/hero-animated.svg" alt="Platform marks fold into the Parallax mark" width="100%"></p>
<p align="center"><sub>Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the platforms Parallax runs on; no affiliation or endorsement.</sub></p>

**A UI framework in Rust. One app on Android, iOS, web, macOS, Windows and Linux.** Parallax is built on
[GPUI](https://gpui.rs) and has each platform's touch, scroll and text-input feel. Make the widgets your product needs, and set the operating system's own
views into your pages where nothing else will do.

## Make it yours

Parallax is a kit for making interface, not a box of finished parts. Ask in this order:

1. **Does a ready-made widget fit?** Use it ([widgets](guide/widgets.md)).
2. **Only the look is wrong?** Restyle it: every size, colour and spring is a field ([restyle](guide/widgets-hackable.md)).
3. **Your product's own idea?** Build it from the same parts ours are made of: state, theme, springs, your own WGSL
   shader, touch and screen-reader support ([make a widget](guide/make-a-widget.md)).
4. **Must it be the OS's own?** Set the real thing into your page as an **inlay**: a map, a web page, video, camera,
   Apple Pay, a SwiftUI or Compose view of yours ([inlays](guide/inlays.md), [make one](guide/make-an-inlay.md)).

It works the other way round too: show a Parallax view inside a Swift or Kotlin app
([native islands](guide/native-islands.md)) or a website ([web islands](guide/islands.md)).
[Which way round?](guide/which-way-round.md)

## What you get

[GPUI](https://github.com/zed-industries/gpui), the engine behind the Zed editor, draws your app. Parallax is everything
around it that a full app needs:

- **More platforms.** One Rust app on Android, iOS, the web, macOS, Windows, Linux and touchscreen laptops.
- **GPUI stays GPUI.** Built on official `zed-industries/gpui` and re-synced every two weeks, so Zed's updates reach you.
- **Touch that feels right.** Scrolling, flinging, pinching and typing behave like each platform. The code is ported
  from Flutter (touch, scroll physics, text input, the Android integration), and Flutter's own tests check it.
- **Proven code from 40+ projects.** Also ported from React Native, Reanimated, AccessKit, Chromium, Tailwind, Motion,
  React Aria and more, each one credited ([credits](docs/credits.md)).
- **Ready-made widgets.** Buttons, text fields, selects, date pickers, lists, sliders, navigation, overlays and icons,
  in five looks you switch with one line.
- **Everything moves.** Every widget animates on springs and follows your finger. Page transitions are built in.
- **CSS-style styling.** Transitions, Tailwind-style variants, shared-element morphs and scroll-driven animation
  ([`parallax-style`](plugins/style/README.md)).
- **Graphics extras.** Glass and blur materials, your own WGSL shaders, HDR and a 3D viewport.
- **Native where it counts.** The OS's own alerts, menus, pickers and share sheets ([system UI](guide/system.md)), and
  its maps, players, pages and controls as [inlays](guide/inlays.md). Sign-in with [passkeys](guide/passkeys.md).
- **Accessible.** Screen readers work on every target.
- **One CLI.** `cargo parallax run android`, `ios`, `web` or this desktop.
- **Under the hood.** 150+ small patches to GPUI fix bugs and add hooks: touch on every desktop OS, mobile text input,
  accessibility, native views and materials. They ship as the `parallax-gpui` crates, so `cargo add` is enough.

| | | | |
|---|---|---|---|
| <img src="assets/brand/icon-platforms.svg" width="48" alt=""><br>**Six targets**<br>one app, one CLI | <img src="assets/brand/icon-touch.svg" width="48" alt=""><br>**Touch first**<br>touch, pen, mouse | <img src="assets/brand/icon-widgets.svg" width="48" alt=""><br>**Widgets**<br>themed as data | <img src="assets/brand/icon-motion.svg" width="48" alt=""><br>**Motion**<br>springs, pages |
| <img src="assets/brand/icon-glass.svg" width="48" alt=""><br>**Glass**<br>backdrop materials | <img src="assets/brand/icon-hdr.svg" width="48" alt=""><br>**HDR**<br>windows and images | <img src="assets/brand/icon-native.svg" width="48" alt=""><br>**System UI**<br>alerts, pickers, views | <img src="assets/brand/icon-access.svg" width="48" alt=""><br>**Accessible**<br>screen readers |

## Quick start

```sh
cargo install cargo-parallax --version "^0.10"
cargo new --lib myapp && cd myapp   # then: parallax = "0.10" in Cargo.toml, a parallax.toml
cargo parallax run                  # this desktop; add android, ios or web
```

```rust
use parallax::prelude::*;

struct Counter { taps: u32 }

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("tap").label(format!("Tapped {} times", self.taps))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| { this.taps += 1; cx.notify(); }))
    }
}

// One window with the theme, safe-area insets and a scrolling body.
fn main() -> Result<(), parallax::Error> {
    parallax::app("Counter", |_, _| Counter { taps: 0 })
}
```

Android and the web start the same view with `parallax::android_app!` and from `#[wasm_bindgen(start)]`: see
[examples/hello-app](examples/hello-app/) and [Install and first app](guide/install.md).

## Docs

- **Docs site:** https://xuckless.github.io/parallax/ and the [guide](guide/README.md): short pages, live demos
- **For AI agents:** [SKILL.md](skills/parallax/SKILL.md), [llms.txt](guide/llms.txt)
- **API:** [docs.rs/parallax](https://docs.rs/parallax), [api/](api/) snapshots
- [Install and first app](guide/install.md), [Make a widget](guide/make-a-widget.md), [Inlays](guide/inlays.md), [Motion](guide/motion.md), [Moving to 0.10](docs/migrations/0.10.md)
- [Changelog](CHANGELOG.md), [Known gaps](docs/known-gaps.md), [Internals](docs/README.md), [Contributing rules](AGENTS.md)

## Status

Pre-alpha (latest release: [![crates.io](https://img.shields.io/crates/v/parallax?label=)](https://crates.io/crates/parallax)): checked on emulators, simulators and CI, not yet on phones or touch PCs. Built on
[GPUI](https://github.com/zed-industries/gpui), shipped with our patched fork (`parallax-gpui*`,
[compatibility](docs/compatibility.md)); not affiliated with Zed Industries or Google. Ports code from Flutter and other
projects: [credits](docs/credits.md).

Copyright 2026 Syed Ali (xuckless). Code under Apache 2.0 with ported code under its own licences:
[LICENSE](LICENSE), [NOTICE](NOTICE). The brand in [assets/brand](assets/brand/README.md) is not under that licence.
