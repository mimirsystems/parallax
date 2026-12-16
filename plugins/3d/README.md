# parallax-3d

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

3D in [Parallax](https://github.com/xuckless/parallax) apps: a `Viewport3d` shows what a wgpu renderer draws, in a
native-view surface of its own under GPUI's window, on Wayland, Windows, macOS, iOS, Android and the web (X11 has no
native views). Bring your own renderer (or drive an engine such as Bevy with the device it hands you), or use the
built-in lit cube. It keeps the plugin contract (docs/plugins.md): it depends on the `parallax` facade only.

```toml
[dependencies]
parallax = "0.10"
parallax-3d = "0.10"
```

```rust
use parallax_3d::{LitCube, Viewport3d};
let viewport = Viewport3d::new(LitCube::default(), window, cx);
div().w(px(640.)).h(px(400.)).child(viewport.clone())
```

Limits: nothing GPUI draws blends over the 3D (opaque elements cover it; no glass or translucency over it), one
surface per viewport. Guide: docs/plugin-3d.md.

## Compatibility

| parallax-3d | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
| 0.8.x | 0.8.x | 1.100.0 |
| 0.7.x | 0.7.x | 1.100.0 |
| 0.6.x | 0.6.x | 1.100.0 |

## Licence

Apache-2.0 ([LICENSE](LICENSE)). The built-in lit cube is ported from wgpu's examples (`MIT OR Apache-2.0`, used
under Apache-2.0). Credits in [NOTICE](NOTICE).
