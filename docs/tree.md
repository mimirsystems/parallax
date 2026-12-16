# Tree view

Up: [widgets](widgets.md) · See also: [lists](widgets.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax_widgets::tree`: a virtualized tree of [`TreeItem`](../crates/widgets/src/tree.rs)s (an id, a label, children,
`expanded`, `disabled`, `folder` for an empty or lazily loaded branch). Ported from GPUI Kit (`e226cb2`), behaviour as written:

- `TreeState` (an entity) holds the flattened visible entries, the selected index, the focus handle and the scroll
  handle, and emits `TreeEvent::Expanded` and `Collapsed`. A click selects a row and toggles a folder; Up and Down move
  over enabled rows and wrap; Left and Right collapse and expand (swapped in right to left); a right click marks the row
  `is_right_clicked`; `reveal_item` expands the ancestors and scrolls to an item.
- `UnstyledTree` draws nothing of its own: `.item(|ix, entry, state, window, cx| …)` returns each row's element.
- `Tree` (GPUI Kit's component `Tree`) draws the theme's `ListRow` for each row: `tree(&state, |ix, entry, selected, _, _|
  ListRow::new(ix).title(entry.item().label.clone()))`, marks it selected and disabled, shows the theme's `Scrollbar`,
  and `.context_menu(|ix, entry| vec![MenuItem::new("Rename"), …])` gives a row the `ContextMenu` the theme draws.

Accessibility: the tree is a `Role::Tree` and each row a `Role::TreeItem` with its label, selected and expanded state.

What is not here, against GPUI Kit's: the row menu's submenus built per row (a `MenuItem` list is built per row instead),
the second highlight for the right-clicked row (`secondary_selected`), Shift+F10 forwarded from the focused tree to the
selected row, and the scroll bounce wrapper (a list overscrolls natively, [overscroll-lists.md](overscroll-lists.md)).
GPUI Kit's tests for the tree are copied to [third_party/gpui-kit/tests/tree/](../third_party/gpui-kit/tests/tree/), not built.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
