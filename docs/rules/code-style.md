# Code style: Caveman Code, errors, tests

Up: [AGENTS.md](../../AGENTS.md) · See also: [porting](porting.md), [workflow](workflow.md), [known flaky checks](../known-flaky.md)

Code small. Code obvious. Apply the `caveman-code` principles to every change. Priority order, earlier wins:

1. **Declarative.** Behaviour is data (tables, maps, `const` arrays) read by a small engine.
   A `match`/`if` chain on one key becomes a lookup. Example: target → platform, target → `ScrollPhysics`,
   Android key code → GPUI key are each one table.
2. **Explicit state.** Every lifecycle is one enum with data attached to the variant that owns it.
   Never two `bool`s for one thing's mode. Transitions live in one place (`state × event → next`).
   Matches are exhaustive: no `_ =>` arm that hides a new variant.
   Example: Android surface = `enum Surface { None, Ready(ANativeWindow), Lost { since: Instant } }`.
3. **Simplest implementation** that keeps 1 and 2. No speculative options, layers, generics or caching.

Hard rules:

- **No implicit state.** No globals, thread-locals or statics holding mutable state unless the OS forces it
  (e.g. JNI callbacks). When forced, wrap it in one named type and document why at the definition.
  One allowed exception (owner decision, 2026-12-08): the native overlay presenter is an app-scoped GPUI `Global`
  installed explicitly by `set_native_overlay_presenter` (`crates/widgets/src/adaptive.rs`), because
  `parallax-widgets` cannot depend on the system plugin.
  A second (owner decision, 2026-12-08): the debug-only layout inspector keeps per-window state in a GPUI `Global`
  (`crates/widgets/src/inspector.rs`), compiled out of release builds and cleared when a window closes.
  Three more (owner decision, 2026-12-11), each an app-scoped GPUI `Global` made by the first inlay that needs it,
  because the OS calls back with an id, a connection or a window and not with who asked: the inlay engine
  (`plugins/inlay/src/engine.rs`), its Wayland connection (`plugins/inlay/src/linux/hub.rs`) and the owners of a
  window's media controls on Windows (`plugins/inlay-video/src/windows.rs`).
- **No hidden behaviour.** No action at a distance: no `Drop` side effects beyond freeing resources (closing the OS
  window a platform window owns counts as freeing it, as upstream's macOS and iOS windows do; on Android that finishes
  the Activity),
  no `Deref` to fake inheritance, no `Default` that picks platform behaviour silently, no magic env vars.
  Platform-dependent defaults live in a visible table, and the docs say so.
- **Decide in pure functions, act at the edges.** OS and FFI calls sit in a thin shell. Logic that decides
  what to do takes plain values and returns plain values, so it is testable without a device.
- **Search before you write; port before you write.** Reuse upstream GPUI types and helpers first, then Parallax ones;
  for anything missing, port proven code (Flutter, mature crates) before writing new code. One source of truth per value.
- **No duplication. No single-use helpers.** Inline a helper with one caller.
- **Comments say why, not what.** Every table that drives behaviour gets a one-line comment on how to extend it.
- **Unsafe / FFI:** every `unsafe` block has a `// SAFETY:` comment naming the invariant.

## Errors

- Each library crate has one error enum (`thiserror` is fine). No `anyhow` in library public APIs.
- No `unwrap`, `panic!` or `todo!` in library code (enforced by workspace clippy lints).
- `expect("why this cannot fail")` only for states that are impossible by construction. The message names the invariant.
- Examples, the CLI and tests may use `anyhow` and `unwrap`.

## Tests

- **New tests, and runs of whole suites, only when the owner asks.** CI runs the suites. A test your change breaks is brought
  up to date in the same change, and you run that one.
- Test pure logic with **table-driven unit tests**: cases as data, one loop, a name per row. State machines get one row per
  `(state, event) → next`, including rejected events.
- Test behaviour through public inputs and outputs; mock only at I/O edges. No throwaway tests.
- Never write a test that locks in a bug. Fix the code.
- Looks and motion are judged by eye, in the running app, by the owner ([widget harness](../widget-harness.md)).

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
