# The facade and its three tiers

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** your app asks for one thing, `parallax`, and gets a set of parts that were tested together. Extras, like
maps or 3D, are added one by one when you want them.

## The story

Behind Parallax are more than a dozen crates: a drawing engine, one backend per system, widgets, motion. If you had to
pick a version of each, one bad pairing would cost you an evening.

So there is a front door. `parallax` is a thin crate that opens onto all of it, and one version of it means one set
that is known to work. Things not every app needs stay outside, so a notes app doesn't carry a camera.

```toml
[dependencies]
parallax = "0.10"
```

Never name `parallax-gpui*` or a crate behind the door yourself.

## The three tiers

| Tier | What | Crates |
|---|---|---|
| **Core** | The GPUI fork, the platform backends and tables, extension traits, the facade and the CLI | `parallax`, `parallax-gpui*`, `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-web`, `parallax-ext`, `cargo-parallax` |
| **Essentials** | Everyday widgets, motion, icons, and the looks as theme data | `parallax-widgets`, `parallax-motion`, `parallax-icons`, `parallax-looks` |
| **Plugins** | Features added on the facade: OS views, OS dialogs, 3D, CSS-style motion | `parallax-inlay` and `parallax-inlay-*` ([inlays](inlays.md)), `parallax-system` ([system UI](system.md)), `parallax-passkeys` ([passkeys](passkeys.md)), `parallax-3d`, `parallax-style`, `parallax-inlay-code-generator` (the CLI's `inlays`) |

Each crate's exact public API: [docs.rs/parallax](https://docs.rs/parallax), [parallax-widgets](https://docs.rs/parallax-widgets),
[parallax-motion](https://docs.rs/parallax-motion), [parallax-platform](https://docs.rs/parallax-platform),
[parallax-looks](https://docs.rs/parallax-looks), [parallax-system](https://docs.rs/parallax-system),
[cargo-parallax](https://docs.rs/cargo-parallax); the checked-in snapshots are [api/](../api/).

Core and Essentials move with `parallax` in lockstep. Plugins keep their own release train
([stability.md](stability.md)). A plugin or `parallax-looks` is a separate dependency: the facade does not
re-export it.

## What the facade holds

| Path | What |
|---|---|
| `parallax::gpui` | GPUI, whole and not wrapped |
| `parallax::widgets` | widgets and the `Theme` ([widgets.md](widgets.md)) |
| `parallax::motion` | curves, springs, navigator ([motion.md](motion.md)) |
| `parallax::platform` | target and behaviour tables ([platforms.md](platforms.md)) |
| `parallax::ext` | extension traits on GPUI elements |
| `parallax::icons` | Lucide icons |
| `parallax::prelude` | GPUI's prelude, common widgets and theme, `run` |
| `parallax::app`, `run`, `android_app!`, `android_main!`, `set_gesture_tuning`, `Error` | entry points |
| `parallax::native_islands!`, `parallax::native_island` | your views in a Swift or Kotlin app ([native islands](native-islands.md)) |

```rust
use parallax::prelude::*;                 // div(), px(), Button, Theme, ...
use parallax::widgets::{Slider, Select};  // the rest of the widgets
use parallax::gpui::BackdropMaterial;     // anything in GPUI
```

Errors are typed: `parallax::Error` from `run`, one enum per crate, no panics in library code.

Next: [Widgets](widgets.md), [Stability](stability.md), [Internals](internals.md).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
