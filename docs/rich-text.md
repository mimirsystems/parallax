# Rich text

Up: [widgets](widgets.md) · See also: [code editor](code-editor.md), [syntax highlighting](syntax-highlighting.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-rich-text` (`plugins/rich-text`, on the facade): GPUI Kit's text view (`e226cb2`), ported near-verbatim. Markdown and
HTML as one document of selectable text: headings, lists, task lists, block quotes, tables, fenced code blocks, images,
links, footnotes, frontmatter, streamed text that fades in, a window-wide selection layer (`text_selection.rs`) and its
touch handles. Call `init(cx)` at start-up; `markdown(source)` and `html(source)` build a `TextView`.

- `src/text/` is GPUI Kit's base text (state, layout, painting, hit tests, the Markdown and HTML parsers); `src/component/` the
  component wrapper (`TextView`, `TextViewStyle`, frontmatter, the theme adapter and the code-block highlighter cache).
  `src/kit_glue.rs` maps the rest of their base and component crates to ours: the theme, our scrollbar, the actions, a small
  `GlobalState` for the text view, motion, fonts.
- Code blocks are highlighted by [`parallax-syntax-highlighting`](syntax-highlighting.md): the `tree-sitter` or `syntect`
  feature here, and the grammar features there. Without them code is plain.
- The code editor draws its hover Markdown with it. The editor depends on this crate and on highlighting; this crate never
  depends on the editor.
- The stream fade's timings and the description list's sizes are `Theme::rich_text`
  ([`RichTextTokens`](../crates/widgets/src/theme_rich_text.rs)).
- Left out: the overscroll bounce and the wheel mask (the fork's, patch 0017), `window_selection.rs` (tests only), the
  frame cover of rounded table corners.
- Tests: GPUI Kit's are in `third_party/gpui-kit/tests/rich-text/`, unbuilt and not run.

Touch: long press selects and the handles follow `touch_selection`; to check on phones: the handles against the touch
target, a table's horizontal scroll against the page behind, and the selection menu.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
