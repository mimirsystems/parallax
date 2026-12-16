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
- Highlighting is [`parallax-syntax-highlighting`](syntax-highlighting.md) (`src/highlighter/` keeps the editor's adapters over it): off by default. `tree-sitter` plus one feature per language (`tree-sitter-rust`, ...;
  `tree-sitter-languages` for all) builds the grammars, each a C library; `syntect` is the portable, regex-based one. With
  neither, and always on wasm32 (where `build.rs` leaves the grammars out), text is drawn plain. The syntax colours are
  `Theme::code`, derived from the colour roles; diagnostics read `Theme::feedback`'s status colours. Call `init(cx)` at start-up and
  give each editor `highlighter_factory()`.
- The styled layer (`src/editor_view/`, GPUI Kit's `crates/component/src/input`): `editor_view::Editor` with its border and sizes,
  the completion menu, hover popover, diagnostic popover, code-action menu, search and replace panel, and the touch selection
  overlay (`src/touch_overlay/`). It stands on GPUI Kit's `List` (`src/list/`) and menu row (`src/menu/`); `src/ui_glue.rs` maps
  the rest of the names those files call (sizes, icons, button, label, spinner, popup surface) onto ours. Input heights and
  paddings are `Theme::code` rows, derived from the control sizes. The list popup (`Input::list`) and the number and
  one-time-code inputs are left out; our [`TextField`](widgets.md) is the field. The hover's Markdown shows as written until
  `parallax-rich-text` draws it (it depends on this crate's highlighting, so the editor cannot depend on it). The right-click
  menu is our in-app [`ContextMenu`](widgets.md) around the input (`NativeMenu::into_items` maps the model to its rows; the
  items are rebuilt each frame, so they follow the cursor the click moves).
- Left out: the editor's own overscroll bounce and its wheel claiming among nested scrollers (the fork bounces every scroll area,
  patch 0017), the scrollbar placement (the theme's scrollbar sits right and bottom), the cursor blink policy of the theme.
- Tests: GPUI Kit's are in `third_party/gpui-kit/tests/code-editor/`, unbuilt and not run.

Touch: it has touch code of its own (long press selects, handles, an edit menu); to check on phones: the handles against the
touch target, the soft keyboard over the caret, scrolling against the page behind.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
