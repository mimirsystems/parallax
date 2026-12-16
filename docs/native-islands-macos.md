# Native islands on macOS: not yet

[Native islands](native-islands.md) run on iOS and Android. On macOS the fork's `parallax-gpui-macos` cannot put a window
in someone else's `NSWindow` without changing upstream's code throughout, against the patch rules (small hooks, new code
in new files: [AGENTS.md](../AGENTS.md), patch rule 4). What was read, at the commit in [UPSTREAM](../upstream/UPSTREAM):

| `gpui_platform_macos` | Why it stops an island |
|---|---|
| `window.rs`, `MacWindow::open` (350 lines) | Allocates `GPUIWindow` or `GPUIPanel`, sets its style mask, title bar, level, tabbing, delegate and frame, and orders it front, interleaved with making the view |
| `window.rs`, the window's delegate methods | Resize, occlusion, screen, key state, move and fullscreen arrive as methods of `GPUIWindow`. A host's window has none of them |
| `window.rs`, `MacWindowState::native_window` (about 130 uses) | One pointer means both "the window I own" (title, close, style, traffic lights, background) and "the window I am in" (scale, screen, key state). A host needs them apart |
| `events.rs`, `window.rs` | Pointer positions are the window's, flipped by the window's height: right only for a view that fills its window |
| `get_window_state` | Reads GPUI's variable from a window; from a host's window it panics |
| `platform.rs`, `run` | Needs `NSApplication` to be its `GPUIApplication` and the app delegate to be its own, which hold the pointer back to GPUI |

iOS had one window object, made in one place, and UIKit's view controllers to carry the rest; its patch is small.

A proven route for later: `native_window` becomes the host's window (the view knows it), the calls that mean "mine" go
behind one check, positions go through `convertPoint:fromView:`, and the view observes the window's notifications.
Ten of the fork's patches already change `window.rs`, so this belongs upstream first, as a split of that field.

Until then the way round on macOS is the other one: a Parallax app with the OS's views in it
([native-view-apple.md](native-view-apple.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
