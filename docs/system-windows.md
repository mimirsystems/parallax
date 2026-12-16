# System UI on Windows

What [parallax-system](system.md) shows on Windows and how ([win32.rs](../plugins/system/src/win32.rs)).
Alerts (`TaskDialogIndirect`, also `window.prompt`) and the file dialogs (with patch 0128's filters as the dialog's
file types) are upstream GPUI's; the rest is ported glue. Routes: [system-routes.md](system-routes.md).

| Item | Windows UI | Ported from |
|---|---|---|
| `popup_menu`, `.native_context_menu` (right click) | `TrackPopupMenuEx(TPM_RETURNCMD)` at the point | GPUI Kit `native_menu/windows.rs` |
| `action_sheet` | the same menu under the anchor's bottom-left corner, the `Cancel` action left out (pressing outside or Escape chooses it) | React Native macOS `RCTActionSheetManager.mm` (desktop action sheet = popup menu) |
| `set_app_menus` + `AppMenuBar` | an `HMENU` menu bar on the window; `WM_COMMAND` through `SetWindowSubclass` dispatches the row's action to the window; each row shows its shortcut (`Ctrl+Shift+S`) | muda `platform_impl/windows`, `accelerator/windows.rs` |
| `pick_colour` | `ChooseColorW` (`CC_ANYCOLOR`, `CC_FULLOPEN`, `CC_RGBINIT`) on its own thread, owned by the window | Chromium `color_chooser_dialog.cc` |
| `share` | `IDataTransferManagerInterop::ShowShareUIForWindow`; text, link and files (`StorageFile`s behind a deferral) in `DataRequested` | Chromium `webshare/win` |

Rules worth knowing:

- **Menus open after the update.** `TrackPopupMenuEx` runs a modal loop, so the menu opens from a foreground task
  (GPUI Kit's rule); GPUI keeps running its tasks inside the loop (its `WM_ENTERMENULOOP` timer).
- **The menu bar needs `AppMenuBar` in the window.** On Windows it draws nothing and puts the OS bar on its window
  (once per `set_app_menus`); a window with its own title bar (`appears_transparent`) has no room for one, so the
  `CustomTitleBar` route probe gives it the in-window row instead. The bar draws only in a window that opens opaque
  (`WindowBackgroundAppearance::Opaque`, the default): a see-through one has no redirection bitmap for GDI to draw it
  into (patch [0228](../patches/0228-windows-redirection-bitmap-for-opaque-windows.patch)). Presses on the bar go straight to Windows (GPUI
  would take them as its own mouse events; [upstream-notes.md](upstream-notes.md)), so no fork patch is needed: a mouse
  click on `File` opens it (CI run 47200650842). A row's action goes to the
  focused element, else only to app-wide listeners (`cx.on_action`), as on macOS. GPUI's keymap runs the shortcuts;
  the bar only shows them (no accelerator table). Disabled rows are the menus' own `disabled` (no per-frame
  validation).
- **Colour is opaque.** The dialog has no alpha: the initial colour's opacity is kept. Custom colours last one
  dialog (Chromium keeps them for the process).
- **Share answers when the window closes.** `Shared { target }` with the app's name from
  `TargetApplicationChosen`, `Dismissed` on the data package's `ShareCanceled` (Windows 10 2004) or when the app's window is active again
  after the share window took the focus (the CI runner sends no `ShareCanceled`); without that event,
  `Shared { target: None }` once `DataRequested` is filled (Chromium's rule). It fails if `DataRequested` never comes
  in 30 s. The title is blank (required by the share contract).
- No destructive style: Windows menus have none (parity §1.2). Not native here: `pick_date` (Win32 has no date
  dialog; the widgets `DatePicker`).

## Checks

`scripts/widgets-checks.sh --app system windows` (the `system-windows` CI job) runs the `uia` rows of
[checks/expected.json](../plugins/system/example/checks/expected.json). The OS UI is found from the UI Automation
desktop root, not the app's window ([a11y-uia.ps1](../scripts/a11y-uia.ps1) `os`, `os-do`, `win`; Appium NovaWindows' rule):

| Locator | Finds |
|---|---|
| `alert:<text>` | a dialog of the app showing `<text>` (TaskDialog) |
| `window:<name>[:<text>]` | a top-level window by title, showing `<text>` (a file dialog's type filter) |
| `menu:<label>` | a popup menu (`#32768`) of the app with that row |
| `menubar:<label>` | the app window's menu bar item |

What UI Automation does not show is read with Win32's own messages (CI run 47088041132 showed popup menus without
rows and modal dialogs as bare panes under their owner): menu rows and their rectangles (`MN_GETHMENU`, `GetMenu`),
OK (`WM_COMMAND IDOK`), a TaskDialog button (`TDM_CLICK_BUTTON`); a modal dialog is found as a `Window` element
under its owner, a menu bar's dropdown (which UI Automation lists nowhere) by `EnumWindows`.

`os-button dismiss` is Escape. `accept` types a path into a file dialog's focused name box and Enter (Open: a file
it writes, Save As: `saved.txt`), presses a TaskDialog's last button (WebDriverAgent's `FBAlert` rule) or OK.
`#rrggbb` types ChooseColor's red, green and blue and presses OK. A label clicks that menu row (after moving onto it:
a menu ignores a click on the row it opened under), opens that menu bar item from the keyboard (`SC_KEYMENU`, as Alt,
then the arrows) or presses that button; `click:<label>` clicks that menu bar item by mouse at its rectangle's
centre (NovaWindows' element `click`), so the bar's own non-client press is checked too. `right-click` is touch-inject's
right button, `hold` its touch held 1 s (the context menu's long press). A locator that never comes up

Owner checks (by hand): the share window by eye with a real target and closed without one (its CI row was removed,
[known-flaky.md](known-flaky.md#removed-checks)), menus with Narrator, the menu bar's Alt key.

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
