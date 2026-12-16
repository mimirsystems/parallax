# Kit base

Up: [widgets](widgets.md) · See also: [charts](charts.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-kit-base` (`plugins/kit-base`, on the facade only) holds the two files of GPUI Kit's base crate under its data
table, so that the table and its siblings share one copy: `virtual_list` (`VirtualList`, `v_virtual_list`,
`VirtualListScrollHandle`: rows or columns of different sizes, only the visible ones drawn) and `table` (the unstyled table
parts with their roles). It is not [`VirtualList`](widgets-lists.md) of `parallax-widgets`, which is our own list of rows in
sections; this one is the row virtualizer a table needs.

`dock` (the dock area, its layout tree, panels, tab groups, drag geometry and the persisted state: behaviour only, it draws no
chrome) and `resizable` (resizable panel groups and their handles, which the dock stands on) are in it too. The dock's skin (tabs, buttons,
menus) is [`parallax-dock-panels`](dock-panels.md).

Four more files, shared with the [code editor](code-editor.md) and [rich text](rich-text.md): `text_boundary` (word and line ranges), `touch_selection` (handle geometry), `auto_scroll` (drag-near-the-edge scrolling) and `selection` (a byte range).

Dropped: the wheel claim between nested scroll areas (it belongs to GPUI Kit's `ScrollBounce`, not ported) and
`reveal_tab_focus` (a Tab key reveal); both are listed in the ledger. Touch: no touch code of its own; scrolling is GPUI's.
To check on phones: a table body's fling and a table inside a vertical scroll area (the wheel claim is gone).

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
