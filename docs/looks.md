# Looks

`parallax-looks` ([plugins/looks](../plugins/looks/src/lib.rs)) holds the OS looks, each a
[`Theme`](widgets.md) built as data over parallax-widgets. It is a plugin: it depends on the `parallax` facade only
and the facade does not re-export it ([plugins.md](plugins.md)), so an app lists `parallax-looks` itself.

## The `Look` enum

`Look { Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux }` is `#[non_exhaustive]`.
`Look::theme(appearance, behaviour)` builds the theme; `behaviour` is the target's row, as
`Theme::neutral` takes it. `LOOKS` is the one table of `--look` names (`neutral`, `matter`, `liquid27`,
`laptop-liquid27`, `doors11`, `donux`); `Look::from_name` reads it. To add a look: a variant, a
`LOOKS` row, a module with `pub(crate) fn theme`, a row in `Look::theme`.

## Looks

Each look builds its own theme: [Matter](looks-matter.md) ([Expressive](looks-matter-expressive.md)),
[Liquid27](looks-liquid27.md), [LaptopLiquid27](looks-laptop-liquid27.md), [Doors11](looks-doors11.md),
[Donux](looks-donux.md). `Look::theme_dynamic(appearance, behaviour, &system)` takes the OS's live colours
([system-colors.md](system-colors.md)): Matter, Donux and Doors11 read them; the others return `theme`. The widgets
demo ([examples-widgets.md](examples-widgets.md)) maps `--look` to `LOOKS` ([options.rs](../examples/widgets/src/options.rs));
how a look is checked against its OS: [looks-checks.md](looks-checks.md).

The widgets added for GNOME parity (level bar, banner, expander, spin button, split button, carousel) keep their own shapes;
[derived.rs](../plugins/looks/src/derived.rs), called after a look's sheet, adds only the rows that change a look
(the split button's separator, the carousel's corners) from its colours and radius until each look measures its own.
Donux sets what it measured from GNOME (looks-donux.md); the neutral sheet stays empty.

Licence: `Apache-2.0 AND BSD-3-Clause AND MIT`, for the code the looks port
([AGENTS.md](../AGENTS.md) porting rules 5 and 11).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
