# Decisions: widgets, motion, accessibility, tooling, features

Up: [AGENTS.md](../../AGENTS.md) · See also: [widgets](../widgets.md), [motion](../motion.md), [plugins](../plugins.md), [code style](code-style.md)

Settled: do not reopen without the owner.

| Topic | Decision |
|---|---|
| What Parallax is | A real UI framework: everything an app's interface needs, in Rust, on every target. GPUI is the engine inside it, not the product (owner, 2026-12-14). |
| Widgets | Our own come first: one neutral look, the same everywhere, every size, colour and spring a field (instance, then theme, then derived default). Each state change morphs or travels, never jumps. Ported from GPUI Kit's behaviour, checked against Flutter, React Aria and Radix. |
| OS looks | `parallax-looks` stays as it is: fixes only, no new looks and no pixel chase (owner, 2026-12-11). Where the real thing matters, the app shows the real thing. |
| Inlays, islands, system | An *inlay* is the OS's view inside Parallax, an *island* is Parallax inside someone else's app or page, the *system* is what the OS shows by itself. Users write their own Swift and Kotlin. On Windows controls are our widgets: no WinUI 3 hosting (owner, 2026-12-11). |
| App build tooling | `cargo-parallax` CLI driven by a declarative `parallax.toml`. Generates Xcode/Gradle projects. |
| Accessibility | AccessKit adapters plus a web semantics DOM, native views in the tree (a placeholder node per view, or a graft of its own tree) on every target. AccessKit follows GPUI's line (0.25); fixes newer than upstream's line are ported as named commits (ledger `third_party/accesskit/PORTED.md`). iOS: `accesskit_ios` ported to objc2 0.6 in `parallax-ios`, with a small hook patch to `gpui_platform_ios`. Web: Flutter's web engine semantics ported, turned on by Flutter's enabler, apps can force it. Desktop reading order: fork crates `parallax-accesskit-macos` / `-windows`. Text scale filled on Android, iOS and the web (owner decisions, 2026-11-28). |
| Motion | `parallax-motion`, on GPUI's own animation element and springs, never beside them; GPUI patches only for small hooks. A small page stack (Flutter's `Navigator` core) gives per-platform page transitions and back; apps may drive pages themselves (owner decisions, 2026-12-01). |
| New features | Plugin crates on the facade, in three tiers: core, essentials, plugins; a piece moves inwards once most apps need it. The core takes fixes, GPUI syncs, OS releases and hooks a plugin provably can't do without. |
| OS services (notifications, location, push, …) | One crate each when adding it makes the app ask the person, a store or Apple for something, or brings in someone else's library; a crate asks only for its own. No calls UI: an app that carries calls links its own Swift and Kotlin (owner decision, 2026-12-14). |
| Errors | Typed, no panics in library code: [code style](code-style.md#errors). |
| Tests | [Code style](code-style.md#tests). |

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
