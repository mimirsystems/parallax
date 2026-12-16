# Parallax guide

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** Parallax is a kit for making interface. Write one app in Rust on [GPUI](https://gpui.rs), build the
widgets your product needs, set the operating system's own views into it where they belong, and run it on Android,
iOS, the web, macOS, Windows and Linux.

## Where to go

| You think | Read |
|---|---|
| "Let me see it run" | [Install and first app](install.md) |
| "I want a control nobody has" | [Make your own widget](make-a-widget.md) |
| "Yours is nearly right" | [Restyle ours](widgets-hackable.md), [Theming](theming.md), [Looks](looks.md) |
| "Just give me a date picker" | [Widgets](widgets.md), [Icons](icons.md) |
| "It should move, glow, shine" | [Motion](motion.md), [Glass and shaders](glass.md), [HDR](hdr.md), [3D](3d.md) |
| "I need a map, a web page, the camera" | [Inlays](inlays.md), [Make your own inlay](make-an-inlay.md) |
| "I already have a Swift or Kotlin app" | [Native islands](native-islands.md) |
| "I have a website" | [Web islands](islands.md) |
| "Inlay, island, system... which?" | [Which way round?](which-way-round.md) |
| "Alerts, share sheets, file pickers" | [System UI](system.md) |
| "Sign in without a password" | [Passkeys](passkeys.md) |
| "Notifications, widgets, the tray, Siri, a push" | [Part of the phone and the PC](phone-and-pc.md), [Live Activities and widgets](os-surfaces.md) |
| "A table, a chart, a code editor" | [Ready-made parts](ready-made-parts.md) |
| "Make it, translate it, ship it" | [Start, translate, publish](start-translate-publish.md) |
| "Will it work for everyone, everywhere?" | [Platforms](platforms.md), [Accessibility](accessibility.md) |
| "Something isn't working" | [Things that trip people up](pitfalls.md) |
| "What am I depending on?" | [The facade](facade.md), [API stability](stability.md), [Internals](internals.md) |

## How a page is written

Every feature page goes the same way: **in short**, then **the story** (why it exists, the idea, what it does for the
people using your app) in plain words, then how to use it with code. The pages of the ready-made widgets skip the story.

## Live demos (for the docs site)

A fenced block marked `rust demo=<id>` is a complete, runnable demo. Every demo has exactly this signature:

```rust
fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement
```

- The function is named `demo_` plus its id (lower case, underscores); ids are unique across the guide.
- It imports what it needs inside its body, so the block stands alone. `_window` and `_cx` are allowed when unused.
- State lives in `window.use_keyed_state(key, cx, init)`: the host calls the function on every render.
- Overlays (popover, menu, dialog, toast) need the host window's view wrapped in `Root`, with
  `parallax::widgets::init(cx)` and a theme set ([widgets.md](widgets.md)).
- The same functions are in [demos/src/lib.rs](demos/src/lib.rs), compiled by `cargo check -p guide-demos`;
  `cargo test -p guide-demos` fails when a page and the crate differ.

## For the site build

`llms.txt` lists the pages; `llms-full.txt` is these pages concatenated in the `llms.txt` order. The site build
writes it, then copies [../skills/parallax/SKILL.md](../skills/parallax/SKILL.md) to `skill.md` and the notes it links to
to `skill/`. See [llms.txt](llms.txt).

Next: [Install and first app](install.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
