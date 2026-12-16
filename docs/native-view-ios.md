# Native views on iOS: touches, rotation, keyboard

What only iOS does for a `NativeView`; what it shares with macOS: [native-view-apple.md](native-view-apple.md).

## Touches

For a view painted with `NativeViewPointerInput::SharedWithPage` or `ViewOnly`
([who wins what](native-view-shared-input.md#touches-a-view-shares-with-gpui)), GPUI's `hitTest` answers nil where the view is
topmost, so UIKit gives the touch to the view beneath. Its container (patch
[0187](../patches/0187-ios-native-view-touches.patch), `ios/window/touch_intercepting_view.rs`, ported from Flutter's
touch interceptor) has a recognizer that gives GPUI the same touch. Once GPUI wins, it recognizes: UIKit cancels the
view's touch, and the recognizers inside the view are reset. Unlike Flutter's, nothing delays the view's touches. The
recognizers of a `UIControl` do wait, up to 150 ms, as they do in a `UIScrollView`: a `UISwitch` flips when its recognizer
is cancelled, so a drag GPUI wins must come before that recognizer begins. A finger held longer before it drags is the
control's, also as in a `UIScrollView`. The back swipe's recognizer is on the host view, so it
starts over native views too; a trackpad's scroll over a view stays GPUI's unless the view keeps an axis or has a
scroller with room.

## Rotation

`rotation.rs`: UIKit lays the root view out inside its rotation animation. The host takes the
new size at once (only its centre follows the turn) and GPUI draws the new size in that same transaction, so GPUI's
content, the holes and the views turn as one picture; nothing stretches. (Flutter's `FlutterViewController.mm` only
delays its update to mid-turn, which halves the stretch.) The nesting exists from the window's start, views or not:
GPUI's `CAMetalLayer` is its view's backing layer, so a view can only go beneath it as a sibling, and nesting GPUI's
view later would move it, and the text input view that holds the keyboard, between superviews of a live window.

## Keyboard

Focusing the view's handle (`window.focus(&native_view.focus_handle(cx), cx)`) makes the part of it that had the
keyboard last, else its first, first responder; focusing anything else, dropping the last handle or hiding the view
takes it back. A view whose own field was tapped gets its handle focused (patch
[0202](../patches/0202-ios-native-view-focus.patch), [native-view-focus.md](native-view-focus.md)). While the handle is
focused GPUI's text input never becomes first responder (`KeyboardInput`, one transition table in
`native_view_state.rs`).
Keys the app's view leaves come up the responder chain to GPUI.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
