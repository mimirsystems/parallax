# Native views that share scrolls and touches with the page

What `NativeViewPointerInput::SharedWithPage` ([native-view-style.md](native-view-style.md#pointer-input)) means for a
scroll or a finger over the view.

## Scrolls over a shared view

A wheel's or trackpad's scroll, and a drag past the slop, go to whoever can still scroll that way, the view first
(patch [0197](../patches/0197-native-view-scroll-to-who-can.patch), core's `window/native_view_scroll.rs`):

1. the view, along an axis it keeps (`drags_kept_by_view`) or towards an edge its content can still scroll to;
2. else the page around it;
3. else, where nothing in the page moves by a wheel either, the view after all: a web page's own map still zooms. A container
   that turns a sideways wheel into its own axis has moved.

The first step that moves decides for the whole scroll, momentum included (`gpui::wheel_scroll_decision`), so a view that
reaches its edge keeps the scroll it has, and the page gets the next one. Whether the view can scroll is:

- `NativeView::set_can_scroll_towards(|towards| …)`, the app's answer, if set; inlays set it from
  `InlayImplementedInRust::can_scroll_towards`;
- else the platform's: the `NSScrollView`s or `UIScrollView`s under the pointer (patch
  [0198](../patches/0198-apple-native-view-scroll.patch)), or an Objective-C `- (BOOL)gpuiCanScrollTowards:(NSInteger)`
  (0 top, 1 bottom, 2 left, 3 right) on a view that scrolls another way; Android's `canScrollVertically` and
  `canScrollHorizontally`. On iOS a drag on a web page's code block finds the page's own scroller too, which WebKit may
  put beside the block's;
- without either, no.

On Windows and Wayland the element's `on_scroll` passes a scroll to the view and stops it when
`view.owns_current_scroll(window)`, and leaves it alone otherwise ([hear.rs](../plugins/inlay/src/hear.rs)). A scroll
that starts with Ctrl held is the view's there, for it to zoom.

Limits: an iPad trackpad's scroll is UIKit's to give before it moves, so a view with any room or a kept axis has it. A
web page's answer comes from a script ([ScrollableEdgesScript.swift](../plugins/inlay-web-view/apple/ScrollableEdgesScript.swift)):
frames of another site and pages with JavaScript off don't answer, and the page around has their scrolls. A page keeps
all of its scrolls with `overscroll-behavior: contain` on its root. Android's `WebView` itself answers for the document
only, not for a scroller inside it: so it does where it is too old to run the script before a page (androidx.webkit's
`DOCUMENT_START_SCRIPT`), and for a `WebView` of the app's own.

## Touches a view shares with GPUI

With `SharedWithPage`, iOS gives a touch to the view and to GPUI (`TouchEvent::also_given_to_native_view`), and core
decides (patch [0186](../patches/0186-native-view-touch-arena.patch), `gestures/native_view.rs`):

| The touch | Whose |
|---|---|
| a tap, a long press | the view's; nothing behind it clicks |
| a drag past the slop, mostly along an axis the view keeps, or [towards an edge it can scroll to](#scrolls-over-a-shared-view) | the view's, for good |
| another drag, with a scroll container or a competing touch drag there | GPUI's: the view's touch is cancelled |
| any drag, with nothing around it to move | the view's |
| it lands on a moving scroller, or an ancestor claims touches as they start | GPUI's at once |
| anything, with both axes kept | the view's, except on a moving scroller |

GPUI has won once the dispatch returns `default_prevented`; the platform then cancels the view's touch and goes on
reporting it to GPUI.

A gesture on one view has one owner, however many fingers join it (patch [0210](../patches/0210-native-view-gesture-owner.patch), `NativeViewTouches::start`):

| Before a finger starts | The finger that starts |
|---|---|
| nobody yet | the view's: two undecided fingers are a pinch, which nothing in the page can take |
| the view | the view's |
| the window | the window's, so an extra finger never flips the gesture back |

A finger that joins an undecided gesture makes the earlier ones the view's too, and GPUI hears a cancel for each; the touch keeps the view it started on, so a later event may leave `also_given_to_native_view` out (as its docs allow).

- **iOS** (patch [0187](../patches/0187-ios-native-view-touches.patch)):
  [native-view-apple.md](native-view-ios.md#touches).
- **macOS 27** (patch [0199](../patches/0199-macos-touches-over-native-views.patch)):
  [desktop-touch-macos.md](desktop-touch-macos.md#the-glue).
- **Android**: a `View` may also keep the drag itself ([native-view-android.md](native-view-android.md)).
- A backend outside the fork reads the scene: `scene.native_views[i].style` is a public `PaintNativeViewStyle` in device
  pixels (`corner_radii`, `corner_shape`, `stacking`, `pointer_input`, `group`).

## Tests

In GPUI's lib tests ([patch-tests.md](patch-tests.md)): a press by policy and platform (patch 0180,
`native_view/tests/window_input.rs`), a touch's one winner (0186, `native_view_touch/tests.rs`), and one scroll table run
three ways, as a wheel the platform gives, as one the app passes on and as a finger (0197, `native_view_scroll/tests.rs`).
What a view made of Rust is passed, by policy: [pointer.rs](../plugins/inlay/src/tests/pointer.rs).
Their steps have trackpad phases or explicit times, so no clock ends a scroll.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
