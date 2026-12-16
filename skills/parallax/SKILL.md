---
name: parallax
description: Build, theme, animate and ship apps with Parallax, a Rust UI framework (GPUI is its engine) that runs one app on Android, iOS, the web, macOS, Windows and Linux. Use when a task mentions Parallax, `parallax` or `cargo parallax`, a Rust or GPUI app on mobile or the web, making or restyling a custom widget, animation, WGSL shaders, glass, HDR, themes or OS looks, putting an OS view (map, video, web page, camera, SwiftUI or Kotlin view) inside a GPUI app (inlays), putting a Parallax view inside a SwiftUI, UIKit, Compose or Android app (native islands) or a website (web islands), or native OS dialogs and pickers, or making the app part of the phone and the PC (notifications, push, widgets, Live Activities, the tray, `on_app_opened`) and shipping it (`cargo parallax new`, `doctor`, `package`, `publish`). Teaches how to make a widget and an inlay step by step, then covers the rules, the CLI and where to look things up.
---

# Parallax

A UI framework in Rust: one app on Android, iOS, the web, macOS, Windows and Linux. GPUI is the engine inside. Version
line 0.10.

It is made for *making* interface; it is not a box of finished widgets. The ready-made ones are built from the same
public parts you have. When a design asks for something we don't ship, build it; don't settle for the nearest match.

**How to read this skill:** this page is what every task needs. Open the one note your task names; each note links to its
neighbours, the guide and the reference docs. Don't load them all.

## Start here: which of the four

Ask in this order and stop at the first yes.

1. **Does a ready-made widget fit?** Use it: [widgets](app/widgets.md).
2. **Does it fit but look wrong?** Restyle it, never fork it: [restyle](make/restyle.md).
3. **Is it the product's own idea?** Make a widget: [make a widget](make/widget.md), with [your own shader](make/shader.md).
4. **Must it be the operating system's own?** (map, web page, video, camera, pay button, SwiftUI or Kotlin view) Use an
   [inlay](native/inlays.md), or [make one](native/make-an-inlay.md). Never for looks alone: on Windows, Linux and the web
   our own widget stands in for controls anyway.

## A widget in one breath

State is one `enum`; `div()` is its shape; `.transition(..)` or `window.animated(..)` moves it between states; every
colour and size comes from `cx.theme()`; a surface is a fill, glass or your WGSL with a fallback colour; input is
`.on_click`, or mouse handlers **and** `.on_touch` for a hold or drag; a role and a label make it readable aloud.

**Done when** it works with a mouse, a finger, the keyboard and a screen reader; in light and dark; with reduce motion
on; with a long label; and it draws no frames at rest.

## Rules for every app

1. **Depend on `parallax = "0.10"` only**, plus `parallax-looks` and the plugins you use. Never `gpui`, `parallax-gpui*`,
   `parallax-widgets` or `parallax-motion`: they are inside, as `parallax::gpui`, `parallax::widgets`, ….
2. **Build with the CLI**: `cargo parallax run [android|ios|web]`, no target for this desktop. Plain `cargo run` builds no
   Swift or Kotlin.
3. **Theme, never numbers**: no hex colour, font size or pixel gap in a widget. [Layout](app/layout.md)
4. **You keep the state**: a widget shows your value and reports changes; what you don't store springs back.
   [State](app/state.md)
5. **Overlays need `Root`** around the window's view (`parallax::app` does it).
6. **Label everything**: `.accessibility_label(..)` on widgets, `.role(..)` and `.aria_label(..)` on your own elements.
7. **No `unwrap` or `panic!` in library code**; errors are typed.
8. **Never invent API.** Check the [exact names](reference/find.md) first.

## Find your note

| You want to | Note | Then |
|---|---|---|
| start an app, pick crates, open a window | [app/start](app/start.md) | [install](../../guide/install.md), [platforms](../../guide/platforms.md) |
| set theme, text, spacing, sizes | [app/layout](app/layout.md) | [theming](../../guide/theming.md), [looks](../../guide/looks.md) |
| build a form, a grid, tabs or a sidebar | [app/structure](app/structure.md) | [navigation shell](../../docs/widgets-navigation-shell.md) |
| use a ready-made widget | [app/widgets](app/widgets.md) | its guide page |
| hold state, open a dialog, label things | [app/state](app/state.md) | [accessibility](../../guide/accessibility.md) |
| draw an icon | [app/icons](app/icons.md) | [icons](../../guide/icons.md) |
| make a widget | [make/widget](make/widget.md) | [whole example](../../guide/make-a-widget.md) |
| write a shader, glass, HDR, 3D | [make/shader](make/shader.md) | [glass](../../guide/glass.md), [HDR](../../guide/hdr.md), [3D](../../guide/3d.md) |
| restyle ours | [make/restyle](make/restyle.md) | [every number](../../docs/hackable-widgets.md) |
| translate CSS, Tailwind or Framer Motion | [style/css-to-parallax](style/css-to-parallax.md) | its recipe notes, [motion](../../guide/motion.md) |
| animate a press, hover or toggle | [style/recipes-state](style/recipes-state.md) | |
| animate something in and out | [style/recipes-enter-exit](style/recipes-enter-exit.md) | |
| tie motion to scrolling | [style/recipes-scroll](style/recipes-scroll.md) | |
| slide, morph, reorder, share an element | [style/recipes-layout](style/recipes-layout.md) | |
| loop, count, shake, pop | [style/recipes-loops](style/recipes-loops.md) | |
| tell an inlay, a system call and an island apart | [native/which-way-round](native/which-way-round.md) | [the story](../../guide/which-way-round.md) |
| show an OS view in your page | [native/inlays](native/inlays.md) | [every one, per OS](../../guide/inlays.md) |
| wrap your own SwiftUI or Kotlin view | [native/make-an-inlay](native/make-an-inlay.md) | [worked example](../../examples/inlay-wheel/) |
| put Parallax in a Swift or Kotlin app | [native/native-islands](native/native-islands.md) | [guide](../../guide/native-islands.md) |
| put Parallax in a website | [native/web-islands](native/web-islands.md) | [guide](../../guide/islands.md) |
| ask the OS for an alert, menu, picker, share sheet | | [system UI](../../guide/system.md) |
| sign people in without a password | | [passkeys](../../guide/passkeys.md) |
| notify, push, widgets, Live Activities, tray, share sheet, Siri, purchases; run with no window | [app/services](app/services.md) | [guide](../../guide/phone-and-pc.md), [surfaces](../../guide/os-surfaces.md) |
| use a table, chart, palette, dock, code editor, diff or rich text | [app/services](app/services.md) | [ready-made parts](../../guide/ready-made-parts.md) |
| start, translate, package, publish | [app/services](app/services.md) | [start to store](../../guide/start-translate-publish.md) |
| know a crate, an exact name, an example | [reference/crates](reference/crates.md), [reference/find](reference/find.md) | [API stability](../../guide/stability.md) |
| move an app from 0.9 | | [what changed](../../docs/migrations/0.10.md) |
| fix something that isn't working (emulator, Windows, islands on phones) | | [things that trip people up](../../guide/pitfalls.md) |
| follow the brand | | [brand](../../guide/brand.md) |

Only have this folder, not the repo? A guide link is `https://xuckless.github.io/parallax/docs/<page>.md`; any other
file is under `https://github.com/xuckless/parallax/blob/main/`. Changing Parallax itself? Read
[AGENTS.md](../../AGENTS.md) instead.

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
