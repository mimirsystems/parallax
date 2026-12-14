# Decisions: widgets, motion, accessibility, tooling, features

Up: [AGENTS.md](../../AGENTS.md) · See also: [widgets](../widgets.md), [motion](../motion.md), [plugins](../plugins.md), [code style](code-style.md)

Settled: do not reopen without the owner.

| Topic | Decision |
|---|---|
| App build tooling | `cargo-parallax` CLI driven by a declarative `parallax.toml`. Generates Xcode/Gradle projects. |
| Accessibility | AccessKit adapters plus a web semantics DOM, native views in the tree (a placeholder node per view, or a graft of its own tree) on every target. AccessKit follows upstream's line (0.25 from the 0.7 line, owner decision 2026-12-08; official GPUI pins 0.24: 0.7.x and 0.8.x keep 0.25 through fork patch `0000-accesskit-0.25` so they don't break; a later line drops it to follow upstream again (owner decision 2026-12-10)); fixes newer than upstream's line are ported as named commits (ledger `third_party/accesskit/PORTED.md`). iOS: `accesskit_ios` ported to objc2 0.6 in `parallax-ios`, with a small hook patch to `gpui_platform_ios`. Web: Flutter's web engine semantics ported, turned on by Flutter's enabler, apps can force it. Desktop reading order: fork crates `parallax-accesskit-macos` / `-windows`. Text scale filled on Android, iOS and the web (owner decisions, 2026-11-28). |
| Motion | `parallax-motion`, on GPUI's own animation element and springs, never beside them; GPUI patches only for small hooks. A small page stack (Flutter's `Navigator` core) gives per-platform page transitions and back; apps may drive pages themselves (owner decisions, 2026-12-01). |
| Widgets | `parallax-widgets`: behaviour-only widgets ported from GPUI Kit's `gpui-base`, every look from a theme given as data. gpui-base's own motion, navigation and code editor are not ported (`parallax-motion` and the hello text field cover them) (owner decision, 2026-12-02). |
| New features | Ship as plugin crates on the facade (`parallax-system` is the first). After Gate 10 the core takes only bug fixes, upstream syncs, OS-release support and hooks a plugin provably can't do without (owner direction, 2026-12-02). Exception: the layout and app-shell buildout landed in `parallax-widgets` and the facade (owner decision, 2026-12-08; shipped in 0.7.0); the plugin-only rule has resumed. |
| OS services (notifications, location, push, …) | One crate each when adding it makes the app ask the person, a store or Apple for something, or brings in someone else's library; a crate asks only for its own. No calls UI: an app that carries calls links its own Swift and Kotlin (owner decision, 2026-12-14). |
| Errors | Typed errors, no panics in library code (see below). |
| Tests | Pure-logic unit tests plus example smoke runs (see below). |

---
*Last updated: 2026-12-14 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
