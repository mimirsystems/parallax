# Native views: keyboard focus, text input and modals

Who has the keyboard when a window holds native views ([native-view.md](native-view.md)), and how it changes hands.
Core's `window/native_view_focus.rs` decides (patch [0200](../patches/0200-native-view-focus-protocol.patch)); each
platform acts. The shape is Windows' `TakeFocusRequested` / `NavigateFocus` and Chromium's `TakeFocus`: "take it, at
this end" goes in, "Tab went past my end" comes out.

## The protocol

GPUI's focus is the one state: a native view has the keyboard exactly while its `FocusHandle` is focused, it shows, and
no modal covers it. Everything else has it otherwise.

| Focus is on | Event | Next | Who acts |
|---|---|---|---|
| GPUI's content | Tab or Shift+Tab reaches the view's handle | the view | core asks the platform for `AtFirstPart` / `AtLastPart`; the platform focuses that part |
| GPUI's content | a click, or code, focuses the handle | the view | core asks for `AtPartFocusedBefore`; the platform focuses the part that had it last, else the view itself |
| GPUI's content | the OS focuses the view (a tap in its text field) | the view | the platform reports it, core focuses the handle: the GPUI field blurs |
| the view | Tab between two of its parts | the view | the view; GPUI hears nothing |
| the view | Tab past its last part, Shift+Tab before its first | the next or previous Tab stop | the platform reports `PastLastPart` / `BeforeFirstPart`; core presses Tab in the window past the view, so a dialog's focus trap still holds |
| the view | anything focuses another handle, or blurs | that | core tells the platform, which takes the OS's focus back |
| the view, asked to take it by Tab | it has nothing to focus (`NothingToFocus`) | the next stop the same way | core; a view passed over twice in one walk ends it, with the keys GPUI's |
| the view | a modal opens over it | GPUI's content | core tells the platform; the handle stays focused if the modal takes no focus |
| GPUI's content, the handle still focused | the modal closes | the view | core asks for `AtPartFocusedBefore` |
| anything | the OS focuses a view under a modal | unchanged | core has the platform take it back |

A native view is a Tab stop where it is painted. On Windows and Wayland, where the app forwards a view's keys, the app
says how with `NativeView::set_tab_stops(NativeViewTabStops)`: `OneTabStop`, or `PartsAreTabStops(take_focus)` with
`NativeView::leave_focus(exit, window, cx)` when Tab goes past an end. Without it Tab goes past the view there.

## Under a modal

Every native view painted before the frame's last element with `aria_modal(true)` (a widgets dialog or sheet sets it) is
inert: the pointer is the window's (`PageOnly`), it is no Tab stop, the platform keeps focus from it, and it leaves the
accessibility tree. A view inside the modal works. `PaintNativeViewStyle::inert` says so to the platform, which only
ever reads the scene, so a closed modal gives everything back in its next frame. The view stays visible.

## Per platform

| Platform | Tab inside and out | Text input owner | Limits |
|---|---|---|---|
| macOS ([0201](../patches/0201-macos-native-view-focus.patch)) | AppKit sends a Tab that leaves a control or a page to the window, which goes through the view's parts in reading order, then out | the first responder is in the focused view, or GPUI's view | a `nextKeyView` order the app set inside its view isn't followed; buttons are parts only with the user's keyboard navigation on (AppKit's rule); a control in the titlebar that takes the keyboard isn't reported to GPUI |
| iOS ([0202](../patches/0202-ios-native-view-focus.patch)) | a hardware keyboard's Tab goes through the view's parts in subview order, then out | first responder, looked for after a text field's editing, a keyboard notification and a change of GPUI's text input view. In a native view it focuses the handle; in a host app's field GPUI's window turns inactive (blur, no caret) until the field lets go or `show_soft_keyboard` takes it back | a `WKWebView` keeps Tab among its page's fields and never hands it back; a host view that isn't a text field and takes first responder without the keyboard moving isn't noticed |
| Android ([NativeViews.java](../crates/android/java/io/github/xuckless/parallax/NativeViews.java), [NativeViewSlots.java](../crates/android/java/io/github/xuckless/parallax/NativeViewSlots.java)) | `View.requestFocus(FOCUS_FORWARD)` and `focusSearch` go through the view's parts in child order, then out; arrow keys stay in the view | Android focus, heard from the window's global focus listener. A `View` of the app around an island that takes it makes GPUI's window inactive (blur, no caret) until focus comes back | a `SurfaceControl` and an `in_surface` View take no focus from here, so Tab goes past them; a first tap on a button that is `focusableInTouchMode` only focuses it (Android's rule) |
| web ([0203](../patches/0203-web-native-view-focus.patch)) | the browser's own Tab order; an invisible Tab stop on either side of the view's slot hears it leave, an iframe's page included | DOM focus. An element of the page around the canvas that takes it makes GPUI's window inactive (blur, no caret) until the canvas is clicked or its input element focused | a cross-origin iframe is always entered at its start; focus that moves into an iframe of the page itself isn't seen; elements in a shadow root are not looked for as a view's first or last part |
| Windows ([0204](../patches/0204-windows-native-view-focus.patch)) | `PartsAreTabStops`: WebView2's `MoveFocus(NEXT)` / `(PREVIOUS)` in, `MoveFocusRequested` out ([webview2.rs](../examples/native-view/src/windows/webview2.rs)) | GPUI's focus; the window takes Win32 focus back from a child window when it leaves the view | the app wires its view (an inlay's is wired: below); a visual has no focus of its own |
| Wayland | `OneTabStop`, or `PartsAreTabStops` where the producer can say an end was passed | GPUI's focus: a subsurface never has the keyboard, the app forwards its keys | the app wires its view (an inlay's is wired: below) |

An inlay says how Tab treats it there with `InlayImplementedInRust::tab_stops`
([host.rs](../plugins/inlay/src/host.rs)), and `InlayEventSender::tab_went_past_end` is its `leave_focus`. A WebView2
page is `PartsAreTabStops`; a WPE WebKit page, a map and a PDF are `OneTabStop`; videos and the camera take no keys, so
Tab goes past them.

A window that counts as inactive keeps its focus handle, as a desktop window behind another does: its field blurs, and
hears focus again when the window is active again.

## The first press

A press on a view always acts; it is never spent on giving the window or the view the keyboard. macOS makes its window
key before AppKit looks at the press (Command held leaves it behind, as in AppKit). Windows answers `WM_MOUSEACTIVATE`
with `MA_ACTIVATE`, and the browser, UIKit and Wayland deliver it anyway. Android's `focusableInTouchMode` buttons are
the exception, and the view's own choice.

## Tests

`native_view_focus/tests.rs` in patch 0200 is the table above, one row per transition, on a view whose keys the app
forwards; `NativeViewsTest` has Android's side ([android-tests.md](android-tests.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
