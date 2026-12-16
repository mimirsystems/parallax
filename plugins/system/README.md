# parallax-system

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Native OS UI for [Parallax](https://github.com/xuckless/parallax) apps: alerts, action sheets, popup and context
menus, the app's menu bar, date, file, image and colour pickers, and the share sheet. One function per item, the
same on every OS; where the OS has none, a parallax-widgets stand-in. Built by `cargo parallax new --plugin`, it
keeps the plugin contract (docs/plugins.md): it depends on the `parallax` facade only and is not re-exported by it.

```toml
[dependencies]
parallax = "0.10"
parallax-system = "0.10"
```

```rust
parallax::widgets::init(cx);
parallax_system::init(cx);
let answer = parallax_system::alert(window, cx, Alert::new("Delete the file?")
    .button(AlertButton::cancel("Cancel"))
    .button(AlertButton::destructive("Delete")));
```

What each OS shows: `parallax_system::route(item)` and docs/system-routes.md. Guide: docs/system.md.

## Compatibility

| parallax-system | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
| 0.8.x | 0.8.x | 1.100.0 |
| 0.7.x | 0.7.x | 1.100.0 |
| 0.6.x | 0.6.x | 1.100.0 |
| 0.4.x | 0.4.x | 1.100.0 |

## Licence

Apache-2.0 ([LICENSE](LICENSE)) for Parallax's code, with code ported from GPUI Kit (Apache-2.0,
[LICENSE-GPUI-KIT](LICENSE-GPUI-KIT)), React Native (MIT, [LICENSE-REACT-NATIVE](LICENSE-REACT-NATIVE)) and
Chromium (BSD-3-Clause, [LICENSE-CHROMIUM](LICENSE-CHROMIUM)): `Apache-2.0 AND MIT AND BSD-3-Clause`. Credits in
[NOTICE](NOTICE).
