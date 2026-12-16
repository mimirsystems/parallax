# What is ours and what is GPUI's

Up: [AGENTS.md](../../AGENTS.md) · See also: [upstream and patches](patches.md), [upstream.md](../upstream.md), [the facade](../facade.md)

An app is written against Parallax. GPUI draws it: the element language (`div()`, styling, entities, actions), the window, the
renderers and text. Know which side a thing lives on before you build it, and never build twice what GPUI has.

| Area | GPUI gives | Parallax gives |
|---|---|---|
| Widgets and layout | Elements, flex and grid, lists, text | `parallax-widgets`: everyday widgets, scaffold, navigation, forms, size classes, theme as data; `parallax-icons` |
| Motion and styling | Animation element, springs | `parallax-motion` (values, chains, page stack), `parallax-style` (CSS-like transitions, variants, keyframes), CSS transforms |
| Surfaces | Quads, shadows, window blur | Glass, backdrop materials, your own WGSL, HDR, live pictures |
| OS views | A native view on macOS | `parallax-inlay` and its kinds (video, map, web page, camera, controls, PDF, pay) on every target but X11; a code generator for your own |
| OS dialogs and services | Clipboard, files, notifications on desktops | `parallax-system` (alerts, menus, pickers, share), passkeys; more services as crates |
| Parallax inside other apps | Nothing | Native islands (SwiftUI, UIKit, Compose), web islands |
| Touch and gestures | Touch events, tap, pan, long press, touch on iOS and the web | Flutter's velocity, physics, pinch and overscroll; any number of fingers; touch on Windows, Linux and macOS; one behaviour table |
| Android | Nothing | `parallax-android`: the whole backend, on Flutter's ported embedding |
| iOS | `gpui_platform_ios`: UIKit, Metal, text input | Accessibility, text-input fixes, native views |
| Web | `gpui_platform_web`: WebGPU and WebGL2, touch, IME | A semantics DOM for screen readers, several windows per page |
| Accessibility | An AccessKit tree; macOS, Windows and Linux adapters | Android, iOS and web adapters, native views in the tree, fixes elsewhere |
| Build and ship | Nothing for phones | `cargo parallax`: run and build on every target |

GPUI moves fast: check this table at every sync, and drop our version when GPUI's is as good.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
