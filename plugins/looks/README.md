# parallax-looks

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

OS looks for [Parallax](https://github.com/xuckless/parallax) apps, each a theme (data) over `parallax-widgets`:
Matter, liquid27, laptop-liquid27, Doors11 and Donux, plus the neutral theme. It keeps the plugin contract
(docs/plugins.md): it depends on the `parallax` facade only and is not re-exported by it.

```toml
[dependencies]
parallax = "0.10"
parallax-looks = "0.10"
```

```rust
let theme = parallax_looks::Look::Matter.theme(Appearance::Dark, &behaviour);
```

## Compatibility

| parallax-looks | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
| 0.8.x | 0.8.x | 1.100.0 |
| 0.7.x | 0.7.x | 1.100.0 |
| 0.6.x | 0.6.x | 1.100.0 |

## Licence

Apache-2.0 AND BSD-3-Clause AND MIT: values ported from Flutter (LICENSE-FLUTTER), Framework7 (LICENSE-FRAMEWORK7),
macos_ui (LICENSE-MACOS-UI), microsoft-ui-xaml (LICENSE-WINUI) and fluent_ui (LICENSE-FLUENT-UI); see NOTICE.
