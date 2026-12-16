# Data table

Up: [widgets](widgets.md) · See also: [kit base](kit-base.md), [charts](charts.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-data-table` (`plugins/data-table`, on the facade and `parallax-kit-base`): a virtualized table with sortable,
resizable, movable and frozen columns, row, column and cell selection, a loading view and an empty view. Ported from GPUI Kit
(`e226cb2`), near-verbatim: `TableState<D: TableDelegate>`, `DataTable`, `Column`. Call `parallax_data_table::init(cx)` at
start-up with the widgets' `init`.

- **Colours** are `Theme::table` ([`TableTokens`](../crates/widgets/src/theme_table.rs): the header, the row line, the selected
  row and cell, the stripe, the hover, the drag line), derived from the colour roles.
- **`kit_glue`** (`plugins/data-table/src/kit_glue.rs`) is everything the ported files take from GPUI Kit's other crates.
  `Size` maps to a control size, and the row height and cell padding of each are `TableTokens::row_height` / `cell_padding`,
  derived from the control metrics (so from the density); the scrollbar track width is the list tokens'.
- **Row menus**: the delegate's `context_menu(row_ix, PopupMenu, ..)` adds `MenuItem`s; each row is wrapped in a `ContextMenu`
  (right click or long press) when it adds any.
- **Strings**: the sort button's label is `Text::SortBy` and `Text::SortPriority`.
- `ScrollBounce` and `ScrollableMask` are kept as no-ops on purpose: list overscroll and fling are the fork's own (patch 0017, as the
  [tree](tree.md) and the lists), so the table's rows already have them. Only the wheel claim between nested scrollers (GPUI Kit's)
  is missing, so a table in a scrolling page lets the wheel through at its edge.

Touch: the table has no touch code of its own; a row's long press opens its menu through `ContextMenu`, the column resize handle
is a mouse drag. Not checked yet on phones: the header sort button and the resize handle against the touch target, a fling of the
body, a long press on a row.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
