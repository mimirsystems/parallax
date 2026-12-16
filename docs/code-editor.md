# Code editor

Up: [widgets](widgets.md) · See also: [kit base](kit-base.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-code-editor` (`plugins/code-editor`, on the facade): GPUI Kit's code editor, ported near-verbatim (`e226cb2`). It
keeps its own text input, not our [`TextField`](widgets.md): a rope buffer (`ropey`), soft wrapping and folding (the display
map), selections and multiple carets, an undo history, search, auto-closing pairs, indentation rules, inline tokens,
diagnostics, completions, hover, code actions and inlay hints through the language-server types (`lsp-types`), gutter and
overview-ruler decorations, and touch selection with handles.

- `src/input/` is GPUI Kit's base input; `src/support/` the four base files it stands on (text boundaries, touch selection,
  auto scroll, select actions); `src/kit_glue.rs` the rest of its base crate mapped to ours: our `Scrollbar`, `StateStyle`,
  `RoleOverride`, `LayoutDirection` and the colour roles.
- Highlighting (`src/highlighter/`): off by default. `tree-sitter` plus one feature per language (`tree-sitter-rust`, ...;
  `tree-sitter-languages` for all) builds the grammars, each a C library; `syntect` is the portable, regex-based one. With
  neither, and always on wasm32 (where `build.rs` leaves the grammars out), text is drawn plain. The syntax colours are
  `Theme::code`, derived from the colour roles; diagnostics read `Theme::feedback`'s status colours. Call `init(cx)` at start-up and
  give each editor `highlighter_factory()`.
- Not ported yet: the styled layer over the engine (`crates/component/src/input`: `Editor` with its border and sizes, the
  completion menu, hover popover, code-action menu, search and replace panel, the list popup). It stands on GPUI Kit's
  list, searchable list and beyond-window popups, about 5k lines more, so the engine's own unstyled `input::Editor` is what an
  app draws today; it fills any colour left unset from the theme ([known gaps](known-gaps.md)).
- Left out: the editor's own overscroll bounce and its wheel claiming among nested scrollers (the fork bounces every scroll area,
  patch 0017), the scrollbar placement (the theme's scrollbar sits right and bottom), the cursor blink policy of the theme.
- Tests: GPUI Kit's are in `third_party/gpui-kit/tests/code-editor/`, unbuilt and not run.

Touch: it has touch code of its own (long press selects, handles, an edit menu); to check on phones: the handles against the
touch target, the soft keyboard over the caret, scrolling against the page behind.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
