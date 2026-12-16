# Size classes and adaptive overlays

[adaptive.rs](../crates/widgets/src/adaptive.rs) in parallax-widgets: how much room a layout has, and where a
select's, combobox's or dropdown menu's list opens.

## SizeClass

`SizeClass::{Compact, Medium, Expanded}` from a width in logical pixels, one table, `SIZE_CLASSES`: compact from 0,
medium from 600, expanded from 840 (flutter_adaptive_scaffold's `Breakpoints`, Material 3's window size classes;
ledger row in [third_party/flutter/PORTED.md](../third_party/flutter/PORTED.md)). A width belongs to the last row it
reaches; add a class with its starting width.

- `SizeClass::from_width(w)`: any width.
- `SizeClass::of_window(window)`: the window's width, for whole-window choices (overlays, the app shell).
- `SizeClassLayout::new(id, |available, window, cx| …)`: a full-width box that builds its child for the width its
  parent gives it (`AvailableWidth { width, size_class }`, Flutter's `LayoutBuilder` for widths). The width is
  measured each frame with [measure.rs](../crates/widgets/src/measure.rs) and kept under `id`; a change redraws the
  next frame. GPUI cannot build for a width before layout, so the very first frame builds for the window's width
  and is drawn invisible (opacity 0): no one-frame flash of the wrong layout. Its child must not set the box's width.
  The box sizes only its width; it is `Styled`, so give it a height as any element (`.h_full()` for a full-height
  app shell, `.flex_1()` in a column).

[Form](widgets-form.md) (#4), AutoGrid and NavigationShell (#5) read it.

## Adaptive overlays

`Select`, `Combobox` and `DropdownMenu` take `.presentation(OverlayPresentation)`: `Auto` (the default), or a forced
`Popover`, `Sheet` or `Native`. `Auto` reads `OVERLAYS`, (window size class × the device that opened the list) →
`OverlaySurface`:

| Size class | Touch | Mouse, pen, key |
|---|---|---|
| Compact | `Native` (a sheet without a presenter) | `Popover` |
| Medium, Expanded | `Popover` | `Popover` |

The rule is React Spectrum's (`Picker`, `MenuTrigger`, `ComboBox`: a tray on a small screen; ledger row in
[third_party/react-aria/PORTED.md](../third_party/react-aria/PORTED.md)), with the device added: a mouse on a narrow
desktop window keeps its popover. The device is `Window::pointer_source` inside the press that opens the list
([pointer-source.md](pointer-source.md)); a key opens a popover. Change a row to change the feel.

- **Sheet:** a bottom sheet (`Modals`, [widgets-dialog.md](widgets-dialog.md)) fitting its content, titled with the
  widget's label, holding the same listbox (or menu) the popover would. A combobox moves its field into the sheet and
  the sheet stays up while nothing matches (React Spectrum's `MobileComboBox`). Picking closes it; a drag, the scrim
  or back cancels. Without a `Root` there is no sheet and the list stays anchored.
- **Native:** parallax-widgets cannot depend on [parallax-system](system.md), so the OS menu comes through a
  hook: `set_native_overlay_presenter(cx, |overlay, answer, window, cx| …)` gets a `NativeOverlay` (anchor bounds,
  label, `NativeOverlayRow`s) and calls `answer` once with the chosen row's path, or `None`. `parallax_system::init`
  installs one (its `popup_menu` under the trigger) where the popup-menu route is `Native` (macOS, Windows, iOS,
  Android); elsewhere, or without the plugin, `Native` is a sheet. A combobox and the date picker have no native form.
  The hook is app-wide, kept in a GPUI global as the theme is (the dependency direction, not the OS, forces it); the
  last presenter installed wins.
- The date picker's `PickerPresentation::Auto` reads the same table (its native row is its sheet).

**The generic widgets.** `ElasticSelect`, `ElasticCombobox` and the elastic menu (`ElasticOverlay` of the menu kind)
take the same `.presentation(..)` (so do the `generic::{Select, Combobox, Menu}` builders) and read the same table at
the press or key that opens them. Their sheet holds their own generic list (one `list_canvas` in
[select/elastic.rs](../crates/widgets/src/select/elastic.rs), with its own springs while the sheet is up); the
select's and combobox's go through the themed path's `present` (one `SheetLook` per surface, themed or generic), the
menu's through the same `open_sheet` in [adaptive.rs](../crates/widgets/src/adaptive.rs). In place, a select's field
and a menu stay closed while their list is in a sheet or the OS menu; a combobox's field moves into its sheet.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
