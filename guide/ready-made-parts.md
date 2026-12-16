# Ready-made parts

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** a data table, charts, a command palette, docks, a code editor, rich text, a diff viewer and a tree
view, each a crate you add when your app needs it. They are ported from GPUI Kit and wear your theme, so they match
the widgets beside them.

## What is in each

Each crate has an `init(cx)` for start-up, after `parallax::widgets::init(cx)` and a theme. Colours, sizes and motion
come from a group of the theme (`Theme::table`, `charts`, `dock`, `code`, `diff`), derived from the colour roles, so a
new theme restyles them. Their words are in the widgets' language tables.

| You want | Crate | Gives you |
|---|---|---|
| a big table | [`parallax-data-table`](../docs/data-table.md) | `TableState`, `DataTable`, `Column`: virtualized, sortable, resizable, movable and frozen columns, row and cell selection |
| a chart | [`parallax-charts`](../docs/charts.md) | line, area, bar, pie, radar, candlestick and sankey, with the hover tooltip |
| Cmd+K | [`parallax-command-palette`](../docs/command-palette.md) | `Command`, `CommandState`, `CommandItem`: search over commands, groups, key hints |
| an IDE layout | [`parallax-dock-panels`](../docs/dock-panels.md) | `DockArea` with tab groups, side docks, drag to rearrange, resizable splits |
| to edit code | [`parallax-code-editor`](../docs/code-editor.md) | a rope buffer, selections, search, folding, diagnostics, completions, touch handles |
| Markdown or HTML | [`parallax-rich-text`](../docs/rich-text.md) | `markdown(..)` and `html(..)`, selectable across the window |
| a patch | [`parallax-diff-viewer`](../docs/diff-viewer.md) | unified or split, word changes, folded lines, conflict resolution |
| a folder tree | [`parallax::widgets::tree`](../docs/tree.md) | `TreeState` and `Tree`, in the widgets themselves |

The table, the palette and the docks stand on [`parallax-kit-base`](../docs/kit-base.md), which holds the row virtualizer
and the dock's behaviour. Code colours come from [`parallax-syntax-highlighting`](../docs/syntax-highlighting.md): off by
default, as each tree-sitter grammar is a C library; turn on `tree-sitter` plus a language feature, or `syntect`, which
is portable and the only one on the web.

## A chart

```rust
use parallax_charts::chart::LineChart;

parallax_charts::init(cx);
LineChart::new(sales)                 // any iterator of your own rows
    .x(|row| row.month.clone())      // a label
    .y(|row| row.total)              // a number
    .natural()                       // a smooth curve; .linear() and .step_after() too
    .dot()
    .accessibility_label("Sales by month")
```

## A command palette

```rust
use parallax_command_palette::{Command, CommandItem, CommandState};

parallax_command_palette::init(cx);
let state = cx.new(|cx| CommandState::new(window, cx));
Command::new(&state)
    .item(CommandItem::new().label("New note").action(Box::new(NewNote)))
    .placeholder("Type a command")
```

An item with an action shows the key it is bound to, and runs it on Enter.

## A code editor with colours

```toml
parallax-code-editor = { version = "0.10", features = ["tree-sitter-rust"] }
```

Call `parallax_code_editor::init(cx)` at start-up and give each editor `highlighter_factory()` ([the
editor's page](../docs/code-editor.md)). Without a grammar, text is drawn plain.

What is not checked on phones yet (touch targets, soft keyboards, flings) is in [known gaps](../docs/known-gaps.md).

Next: [Start, translate, publish](start-translate-publish.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
