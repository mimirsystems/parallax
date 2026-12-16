# Semantic typography

App text names a role, never a size: [typography.rs](../crates/widgets/src/typography.rs) gives `Heading`, `Text`
and `Prose`, which read the theme's type ramp ([widgets-type-and-material.md](widgets-type-and-material.md)), its
colours and the OS text scale (`App::text_scale_factor`), so nothing multiplies sizes by hand any more.

```rust
use parallax::widgets::{Heading, Prose, Text};

div()
    .child(Heading::h1("Settings"))
    .child(Text::muted("Changes save as you go."))
    .child(Text::body(format!("{count} items")).tabular())
    .child(Text::mono("cargo parallax run android"))
    .child(Prose::new(["First paragraph…", "Second paragraph…"]))
```

| Element | Ramp role | Colour | Accessibility |
|---|---|---|---|
| `Heading::display` | `display` | `foreground` | heading, level 1 |
| `Heading::h1`, `h2`, `h3` | `h1`, `h2`, `h3` | `foreground` | heading, level 1, 2, 3 |
| `Text::body` | `body` | `foreground` | text |
| `Text::muted` | `body` | `muted_foreground` | text |
| `Text::caption` | `caption` | `muted_foreground` | text |
| `Text::mono` | `mono`, monospaced family | `foreground` | text |

The table is `TextKind::look` (kind → role, colour, family, heading level); a new kind is a row there.

- **Wrapping.** Inside a flex row a `Text` shrinks to its widest word (CSS's `min-width: auto`, fork patch 0173) and
  wraps between words instead of pushing its row past the window; a word wider than the row overflows, as in CSS.
  `.truncate()` lets it shrink further, cut at the end with an ellipsis (SwiftUI's `Text` in a tight `HStack`). Style it like a `div` to change anything: the app's styles go on last and win.
- **Tabular numerals.** `.tabular()` turns on OpenType `tnum` (equal-width digits) for numbers that change; a font
  without them keeps its own digits.
- **Monospaced family.** `TextTokens::mono_families` (Radix Themes' code stack plus each OS's own) is resolved once by
  the window's [`Root`](../crates/widgets/src/root.rs) with the family list, as the main family is; none present (or
  no `Root`): the window's family, never a family GPUI cannot load.
- **Heading ids.** A heading's accessibility node needs an element id: by default a hash of the call site and the
  text (as GPUI's `text!` uses the call site). Give `.id(…)` to keep one node while the text changes.
- **Prose** fills its parent up to `TextTokens::measure` widths of "0" (65, Tailwind Typography's measure), measured
  in the font it is set in (CSS's `ch`; 0.5 em when the font cannot say), with paragraphs `paragraph_gap` em apart
  (1.25, whole px). `.measure(ch)` sets one block's.

Sources: Radix Themes' heading and code values ([PORTED.md](../third_party/radix-themes/PORTED.md)), Tailwind
Typography's measure and paragraph gap ([PORTED.md](../third_party/tailwindcss-typography/PORTED.md)), Flutter's
`TextTheme` roles. See it: `cargo run -p widgets -- --page type-space`
([examples-widgets.md](examples-widgets.md)).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
