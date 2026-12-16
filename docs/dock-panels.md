# Dock panels

Up: [widgets](widgets.md) · See also: [kit base](kit-base.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-dock-panels` (`plugins/dock-panels`, on the facade and `parallax-kit-base`): the look of a dock area, over the dock
behaviour in the kit base. A `DockArea` wearing a `DockSkin` has tab groups with a tab strip, a title row for a single panel,
side and bottom docks that collapse, zoom, an ellipsis menu per panel, drag to rearrange, a drop placeholder that flies to its
place, and the resize handles of the splits. Ported from GPUI Kit (`e226cb2`, `crates/component/src/dock` and
`crates/component/src/resizable.rs`). Call `parallax_dock_panels::init(cx)` at start-up and build the area with
`DockSkin::dock_area(..)`.

- GPUI Kit's `Button`, `Tab`, `TabBar` and `PopupMenu` are small builders in `kit_glue.rs` over our `Button`, `DropdownMenu` and
  `MenuItem`; its start and end styling helpers (`ps`, `me`, `border_s`) follow `LayoutDirection`.
- Colours and motion are `Theme::dock` (tab bar, displayed tab, drop target, drag line, the placeholder's spring), derived from
  the colour roles; sizes are the theme's small control. The resize handle's pill moves with `theme.motion.hover`.
- Strings: `Text::DockUnnamed`, `DockUnavailablePanel`, `DockZoomOut`, `DockZoomIn`, `DockCollapse`, `DockExpand` and `Close`.
- Left out: the key binding in the zoom button's tooltip, and GPUI Kit's inline tests (kept unbuilt in
  `third_party/gpui-kit/tests/dock-panels/`).
- A right-to-left tab strip counts the empty space before the tabs always (one line changed in `tab_panel.rs`), as our `TabBar`
  lays it out.

Touch: the tabs drag and drop with a pointer and a press-drag; there is no long press to start a drag and the tab bar is the
small control's height, below the touch target. To check on phones: dragging a tab, the dock toggle buttons, the ellipsis menu as a sheet.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
