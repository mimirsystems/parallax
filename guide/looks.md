# Looks

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** a look is a complete [theme](theming.md) someone has already worked out: colours, type, sizes, glass and
motion in the manner of one system. Pick one and the same widgets wear it.

## The story

A widget is a body, a look is its clothes. The switch that flips, listens to your finger and speaks to a screen reader
is the same switch everywhere. Whether it is a frosted pill or a flat block is only numbers.

So you don't need one app per system, or a pile of `if android`. You can dress the app like its surroundings, so it
feels at home there. Or wear the same clothes everywhere, so people know it is yours. Many apps do the second, and
`Neutral` is a plain start for it.

A look is *drawn by Parallax* in a system's manner. It is not the system's own control. When you need the real one,
use an [inlay](inlays.md).

## Wear one

`parallax-looks` is a dependency of its own, not part of the facade:

```toml
parallax-looks = "0.10"
```

```rust
use parallax_looks::Look;
let row = parallax::platform::behaviour::current_behaviour()?;
Look::Liquid27.theme(Appearance::Dark, &row).set(cx);
```

| `Look` | In words |
|---|---|
| `Neutral` | the built-in plain theme: flat, solid, light or dark |
| `Matter` | a solid, rounded, expressive look for phones |
| `Liquid27` | a glass look for 2026-era phones: frosted, translucent surfaces |
| `LaptopLiquid27` | the glass look tuned for laptop windows, menus and sidebars |
| `Doors11` | a desktop look with layered surfaces and the system accent |
| `Donux` | a flat, solid look for Linux desktops, with no glass |

`LOOKS` is the table of names (`neutral`, `matter`, `liquid27`, `laptop-liquid27`, `doors11`, `donux`);
`Look::from_name(name)` reads it. `Look` is `#[non_exhaustive]`. Click through them:

```rust demo=looks
fn demo_looks(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    use parallax_looks::LOOKS;
    div().flex().flex_wrap().gap_2().children(LOOKS.map(|(name, look)| {
        Button::new(name).variant(ButtonVariant::Secondary).child(name).on_click(move |_, _, cx| {
            match parallax::platform::behaviour::current_behaviour() {
                Ok(row) => look.theme(Appearance::Dark, &row).set(cx),
                Err(error) => log::error!("no behaviour row: {error}"),
            }
        })
    }))
}
```

## Follow the OS accent

`Look::theme_dynamic(appearance, &row, &system_colors)` takes the OS's accent and contrast. Read them with
`observe_system_colors(window, cx, f)`, which calls `f` now and after each change:

```rust
observe_system_colors(window, cx, |colors, window, _| { /* colors.accent, colors.contrast */ window.refresh(); })
```

`SystemColors` has `accent`, `accent_text`, `label`, `secondary_label`, `background`, `secondary_background`,
`separator`, `selection`, `link` and `contrast`. It is in `parallax::platform`.

API: [docs.rs/parallax-looks](https://docs.rs/parallax-looks), [api/parallax-looks.txt](../api/parallax-looks.txt).
Reference: [looks](../docs/looks.md), [system colours](../docs/system-colors.md).

Next: [Glass](glass.md). Up: [Theming](theming.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
