# Syntax highlighting

Up: [code editor](code-editor.md) · See also: [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-syntax-highlighting` (`plugins/syntax-highlighting`, on the facade): GPUI Kit's highlighter (`e226cb2`), moved out of
the code editor so rich text and the diff viewer can share it without depending on the editor.

- Off by default. `tree-sitter` plus one feature per language (`tree-sitter-rust`, ...; `tree-sitter-languages` for all) builds
  the grammars, each a C library; `syntect` is the portable, regex-based one (`syntect_backend`: `highlight_code`, `capture_names`).
  With neither, and always on wasm32 (where `build.rs` leaves the grammars out), `wasm_stub` draws plain text.
- It holds `SyntaxHighlighter`, `LanguageRegistry`, `HighlightTheme` (built from `Theme::code` by `highlight_theme`), the
  `HighlightStyleResolver` trait, and the rope helpers (`RopeExt`, `InputEdit`) the highlighter edits trees with. The editor
  re-exports them from `input`.
- The editor keeps the adapters (`InputHighlighter` over tree-sitter or syntect, fold ranges, diagnostic styles): they need its state.
- Features of the editor forward to this crate's, with the same names.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
