# System UI routes per target

[route.rs](../plugins/system/src/route.rs)'s `ROUTES` as it stands; [native.rs](../plugins/system/src/native.rs)
lists which module shows each `Native` row per target. N = the OS draws it, F = a parallax-widgets fallback, U =
unsupported (`Error::Unavailable`). The source is in brackets. The check table names the same routes, and a test
fails when they differ ([system-checks.md](system-checks.md)).

| Item | macOS | Windows | Linux | Web | iOS | Android |
|---|---|---|---|---|---|---|
| `AppMenus` | N (upstream NSMenu) | N (muda HMENU; `CustomTitleBar` probe → F) | F | F | N on an iPad (`MenuBar` probe; 0131), else U | U (no menu bar) |
| `PopupMenu` | N (NSMenu) | N (TrackPopupMenuEx) | F | F | N (UIMenu at the point, iOS 17.4; before, UIEditMenuInteraction) | N (PopupMenu) |
| `ContextMenu` | N (NSMenu at a right click) | N (right click) | F | F | N (UIContextMenuInteraction, 0135) | N (after GPUI's long press) |
| `Alert` | N (upstream NSAlert) | N (upstream TaskDialog) | F | F | N (0129) | N (parallax-android's AlertDialog) |
| `ActionSheet` | N (NSMenu at the anchor) | N (menu at the anchor) | F | F | N (UIAlertController) | N (list dialog) |
| `PickDate` | N (NSDatePicker popover) | F | F | N with `showPicker()`, else F | N (UIDatePicker) | N (Date/TimePickerDialog) |
| `Share` | N (NSSharingServicePicker) | N (share window) | F (Copy, Email portal) | N with `navigator.share`, else F | N (UIActivityViewController) | N (chooser) |
| `PickFiles`, `SaveFile` | N (upstream panels) | N (upstream dialogs) | N (portal) | N (file input; `showSaveFilePicker` or `<a download>`) | N (0130) | N (parallax-android's SAF) |
| `PickImages` | N (file dialog, image filters) | N | N | N (file input, `accept`) | N (PHPicker) | N (photo picker) |
| `PickColour` | N (NSColorPanel) | N (ChooseColorW) | F (widgets `ColorPicker`) | N with `showPicker()`, opaque, else F | N (UIColorPickerViewController) | F |
| `FileFilters` | N (0128, 0140) | N (0128, 0141) | N (0128, 0142: portal `filters`) | N (`accept`) | N (0130) | N (MIME types) |

## Changing a row

1. Land the native code with its port (ledger row, tests copied as named rows).
2. Flip the row in `ROUTES`; a run-time condition (a browser feature, the window's title bar) is a `Probe` variant
   and a row above the `Always` one.
3. Point the item at its module in [native.rs](../plugins/system/src/native.rs) for that target (every module
   has the same signature per item).
4. Change `routes` in [checks/expected.json](../plugins/system/example/checks/expected.json) and add the
   target's `native` check rows; update this table.

Probes today: `ShowPicker` and `WebShare` (web.rs reads the browser; off the web they never hold), `CustomTitleBar` (a window that draws its own title bar gets the in-window menu bar on Windows; a probe about a window holds only when the call names one, so `route()` answers the system title bar's row) and `MenuBar` (an iPad; iOS only). The check table's `web` and `ios` columns are the route where the probe fails; `web-chromium`, `web-firefox` and `ios-ipad` name what the harness's browsers and the iPad answer ([system-web.md](system-web.md)). `init` reads the alert row once at start-up.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
