# System UI on macOS

[macos.rs](../plugins/system/src/macos.rs) is `parallax-system`'s macOS backend ([system.md](system.md)):
AppKit's own UI for the items upstream GPUI has none for, behind the routes of [system-routes.md](system-routes.md).
The menu bar (`set_menus`), the alert (`window.prompt` → NSAlert sheet) and the file panels (NSOpenPanel /
NSSavePanel, filters from patch 0128) are upstream GPUI's; they are verified on macOS 27. Patch
[0136](../patches/0136-macos-alert-default-button.patch) orders the alert's buttons: the first non-cancel answer is
the default (rightmost, Return), the first cancel next (Escape), as gpui_platform_ios's alert prefers it, so `alert`'s iOS
order ("Cancel", "Delete") gives Delete the default.

| Item | AppKit UI | Port source |
|---|---|---|
| `popup_menu`, `native_context_menu` (right click) | NSMenu `popUpMenuPositioningItem:atLocation:inView:` at the point; rows tagged by index, a disabled row has no tag | GPUI Kit `native_menu/macos.rs` ([ledger](../third_party/gpui-kit/PORTED.md)) |
| `action_sheet` | the same NSMenu under the anchor's leading edge, or at the pointer without an anchor, headed by the title (a section header from macOS 14, else a disabled row; the message without a title); the `Cancel` action is left out and dismissing answers its index | RN-macos `RCTActionSheetManager.mm` `presentMenu` ([ledger](../third_party/react-native/PORTED.md)) |
| `pick_date` | NSDatePicker (clock-and-calendar) in a transient NSPopover at the anchor or the pointer; GMT, so the civil value never shifts | glue (RN-macos has no date picker) |
| `share` | NSSharingServicePicker with the text, the link (NSURL) and file URLs, at the anchor or a 1×1 rect at the pointer | Chromium `sharing_service_picker.mm`; RN-macos's activity type rule ([ledger](../third_party/chromium/PORTED.md)) |
| `pick_colour` | the shared NSColorPanel, `showsAlpha` from `ColourPick::alpha` | Chromium `color_panel_bridge.mm` |

**Blocking loops.** NSMenu (and the share picker, where it is a menu) tracks in a nested run loop. Each runs from a
`cx.spawn` task after the current update, so GPUI is not borrowed meanwhile, and the window is refreshed after
(GPUI Kit's rule).

**Answers.**

| Item | Chosen | Dismissed |
|---|---|---|
| menus | the row's id | Escape or a click outside: `None` |
| action sheet | the action's index | the `Cancel` action's index, else `None` |
| date | the last value the person set, when the popover closes (the mode's other part kept from `initial`) | closed unchanged: `None` |
| share | `Shared { target }` (the `com.apple.share.…` type where the description has one) | `Dismissed`; a service cancelled with `NSUserCancelledError` too |
| colour | the last colour chosen (8-bit channels, as the panel shows them) when the panel closes or resigns key | closed unchanged: `None` |

`minute_interval` has no NSDatePicker equivalent (every minute is offered). A service that reports neither success
nor failure keeps the share presented until the app's window closes (Chromium's behaviour too).

**Delegates.** AppKit holds targets and delegates weakly, so the one that is up is owned by `SHOWN`, a thread-local
(the OS forces it, one presentation at a time as [pending.rs](../plugins/system/src/pending.rs)); it is released
into the autorelease pool when its presentation ends.

## Checks

Pure rules (menu tags, the sheet's rows, date flags and GMT round trips, colour rounding, the activity type) are
table tests run on every host. The example's `"backends": ["ax"]` rows run through
[widgets_checks.py](../scripts/widgets_checks.py)'s `Ax` backend ([system-checks.md](system-checks.md)). It
needs a logged-in GUI session with Accessibility access for the terminal, so on pixl-mac over ssh they are owner
checks.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
