# Diff viewer

Up: [widgets](widgets.md) · See also: [code editor](code-editor.md), [rich text](rich-text.md), [syntax highlighting](syntax-highlighting.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-diff-viewer` (`plugins/diff-viewer`, on the facade): GPUI Kit's diff viewer (`e226cb2`), ported near-verbatim. Parse a
patch into `DiffFile`s, keep one `DiffState` in the owner and build a `Diff` while rendering: a read-only, virtualized view,
unified or split, with word-level changes, folded unchanged lines, selection and copy across the window's text selection
([rich text](rich-text.md)), line annotations and merge-conflict resolution. Call `init(cx)` at start-up.

- `src/kit_glue.rs` maps the rest of their crates to ours: colour roles, our scrollbar (`parallax-kit-base`'s `scroll`),
  `Button`, `Icon` and `Size`, and `t!` over the widgets' text table (`Diff*` rows, every language).
- Code is highlighted by [`parallax-syntax-highlighting`](syntax-highlighting.md) (the `tree-sitter` or `syntect` feature here,
  the grammars there); without them it is plain. It does not depend on the editor.
- Left out: the overscroll bounce and the wheel mask (the fork's, patch 0017). Button text colour and width calls are
  no-ops. Row height, gutter, strip and scroll steps are `Theme::diff`, derived from the mono text role and the control sizes
  ([`DiffTokens`](../crates/widgets/src/theme_diff.rs)). The highlight theme is built from `Theme::code` and cached until the colours or code tokens change.
- Tests: GPUI Kit's are in `third_party/gpui-kit/tests/diff-viewer/`, unbuilt and not run.

Touch: selection is the window's (long press, handles); to check on phones: the expand buttons against the touch target, and
horizontal scroll of a wide patch against the page behind.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
