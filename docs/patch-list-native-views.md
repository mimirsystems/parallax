# Patch list: native views, input and focus (0180 on)

What the native view patches of the 0.9 line change. Earlier patches: [patch-list.md](patch-list.md) and
[patch-list-motion.md](patch-list-motion.md); how patches work: [upstream.md](upstream.md).

| Patch | What it does |
|---|---|
| [0180](../patches/0180-native-view-style.patch) | `NativeViewStyle`: a native view's corners, its side of the content and who gets its pointer input (the page by default, on every target), plus scroll groups (`with_native_view_scroll_group`) and their pure placement ([native-view-style.md](native-view-style.md)) |
| [0181](../patches/0181-wgpu-rounded-native-view-holes.patch) | wgpu: antialiased rounded native-view holes ([native-view-hole.md](native-view-hole.md)) |
| [0182](../patches/0182-metal-rounded-native-view-holes.patch) | Metal: the same; the layer stays opaque while only views above the content show |
| [0183](../patches/0183-d3d11-rounded-native-view-holes.patch) | Direct3D 11: the same |
| [0184](../patches/0184-apple-native-views-over-and-in-groups.patch) | macOS and iOS: native views above GPUI's, clipped to their shape, and a clip view per scroll group ([native-view-style.md](native-view-style.md#above-gpuis-content)) |
| [0185](../patches/0185-d3d11-native-view-groups.patch) | Windows: a visual per scroll group ([native-view-windows.md](native-view-windows.md)) |
| [0186](../patches/0186-native-view-touch-arena.patch) | Touches shared with a native view (`TouchEvent::also_given_to_native_view`): the view's taps and the drags it keeps against GPUI's scrolls and touch drags ([native-view-style.md](native-view-shared-input.md#touches-a-view-shares-with-gpui)) |
| [0187](../patches/0187-ios-native-view-touches.patch) | iOS: touches on such a view reach it, Flutter's forwarding recognizer gives them to GPUI too; edge swipe over native views ([native-view-apple.md](native-view-ios.md#touches)) |
| [0188](../patches/0188-wayland-native-view-part.patch) | Wayland: a native view shows a part of its picture (`NativeViewBuffers::set_part`), for a video or camera that fills its place ([inlay-linux.md](inlay-linux.md)) |
| [0189](../patches/0189-ios-embedded-app.patch) | iOS: GPUI inside an app someone else wrote: `IosPlatform::set_runs_inside_host_app`, windows as view controllers the host places ([native-islands.md](native-islands.md)) |
| [0195](../patches/0195-list-scroll-chain.patch) | A `list` inside a scrolling page: a scroll moves the list, and at its edge the page, as `Div` and `uniform_list` do (patch 0111's chain) |
| [0196](../patches/0196-wheel-scroll-decision.patch) | `gpui::wheel_scroll_decision`: who a wheel scroll goes to, decided once and held to its end (Chromium's `MouseWheelPhaseHandler`) |
| [0197](../patches/0197-native-view-scroll-to-who-can.patch) | A scroll or drag over a shared native view goes to whoever can scroll that way (`ScrollTowards`, `NativeView::set_can_scroll_towards`, `owns_current_scroll`) ([native-view-style.md](native-view-shared-input.md#scrolls-over-a-shared-view)) |
| [0198](../patches/0198-apple-native-view-scroll.patch) | macOS, iOS: the view's scrollers answer 0197, and macOS gives each scroll-wheel event to the side that has the scroll |
| [0199](../patches/0199-macos-touches-over-native-views.patch) | macOS 27: a finger on a native view is the view's and GPUI's (0186's contest) ([desktop-touch-macos.md](desktop-touch-macos.md)) |
| [0200](../patches/0200-native-view-focus-protocol.patch) | One keyboard focus between a window and its native views: Tab goes in at an end and out at the other, and a view under a modal (`aria_modal`) takes no pointer, keyboard or screen reader ([native-view-focus.md](native-view-focus.md)) |
| [0201](../patches/0201-macos-native-view-focus.patch) | macOS: Tab through a native view's parts and out at either end, and a first press on a native view in a window without the keyboard acts ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0202](../patches/0202-ios-native-view-focus.patch) | iOS: first responder and GPUI's focus move together, for native views and a host app's fields; Tab through a view and out ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0203](../patches/0203-web-native-view-focus.patch) | Web: Tab through a native view's elements and out, a view under a modal `inert`, and a page's field takes GPUI's focus ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0204](../patches/0204-windows-native-view-focus.patch) | Windows: GPUI's window takes the keyboard back from a native view's own window (WebView2) when focus leaves the view ([native-view-focus.md](native-view-focus.md#per-platform)) |
| [0205](../patches/0205-vertical-drags-content-uses.patch) | A touch's start tells the platform which vertical drags the content uses (`VerticalDragsContentUses`, `PlatformWindow::set_vertical_drags_content_uses`), from the scroll views and drag competitors under it ([web-islands-input.md](web-islands-input.md)) |
| [0206](../patches/0206-web-gestures-shared-with-page.patch) | Web: a canvas in a page shares the wheel and a finger's drags with the page (`data-gpui-pointer-input`, `gestures_shared_with_page.rs`; needs 0196) ([web-islands-input.md](web-islands-input.md)) |
| [0207](../patches/0207-native-view-having-drag.patch) | `PlatformWindow::on_native_view_having_drag`: whose a finger's drag over a native view is, before GPUI's slop (needs 0197) |
| [0208](../patches/0208-web-native-view-shared-input.patch) | Web: a DOM element shares the wheel and a finger's drags with GPUI's page around it (needs 0197, 0206, 0207) ([native-view-web-input.md](native-view-web-input.md)) |
| [0210](../patches/0210-native-view-gesture-owner.patch) | A gesture shared with a native view has one owner, however many fingers join it: two undecided fingers are the view's pinch, and an extra finger never flips a decided gesture; the touch keeps the view it started on ([native-view-shared-input.md](native-view-shared-input.md#touches-a-view-shares-with-gpui)) |
| [0211](../patches/0211-repeated-flings-speed-up.patch) | iOS: quick flings in a row speed up as `UIScrollView`'s do (it replaced 0209) ([scroll-physics.md](scroll-physics.md#repeated-flings)) |
| [0212](../patches/0212-lists-overscroll.patch) | `list` and `uniform_list` overscroll as `div` scroll containers do, and one of several nested scroll views moves with a pan ([overscroll-lists.md](overscroll-lists.md)) |
| [0213](../patches/0213-gestures-for-every-finger.patch) | Any number of fingers at once: a gesture, long press and fling for each, one pan per scroll view (`MultitouchDragStrategy`), a pinch per element ([many-fingers.md](many-fingers.md)); `Window::current_touch_id` and `is_touch_down` ([pointer-source.md](pointer-source.md#which-finger-patch-0213)) |
| [0214](../patches/0214-live-images.patch) | Live images (`LiveImage`, `live_image()`): pictures whose frames present the window without drawing it, and glass that refracts a native view given a picture of it (`NativeView::set_picture_for_glass`); wgpu first ([live-images.md](live-images.md)) |
| [0215](../patches/0215-metal-live-images.patch) | Metal (macOS, iOS): draws live images, and the pictures of native views under glass (needs 0214) ([material-metal.md](material-metal.md)) |
| [0216](../patches/0216-directx-live-images.patch) | Live images and the pictures of native views under glass on Direct3D 11: frames from memory, linear light toned onto the headroom, and Direct3D textures, also shared ones with a keyed mutex ([material-directx.md](material-directx.md)) |
| [0220](../patches/0220-web-lost-touch-ends.patch) | Web: a finger whose end never came is cancelled by the next start; every finger can tap a text field ([native-view-web-input.md](native-view-web-input.md)) |
| [0221](../patches/0221-macos-touches-on-several-views.patch) | macOS: fingers on the page and on several native views are gestures of their own ([desktop-touch-macos.md](desktop-touch-macos.md)) |
| [0222](../patches/0222-ios-native-view-touch-reset.patch) | iOS: a native view's touch recognizer counts each sequence from no fingers ([native-view-ios.md](native-view-ios.md)) |
| [0223](../patches/0223-ios-launch-without-scene.patch) | iOS: GPUI's launch runs when the app finishes launching, before a scene, so a background start runs the app ([run-without-a-window.md](run-without-a-window.md)) |
| [0224](../patches/0224-apple-app-delegate-hooks.patch) | Apple: GPUI's delegates call functions an app registers for a push token, a push and a home screen shortcut (`AppDelegateHook`), where plugins swizzled ([services-phone.md](services-phone.md)) |
| [0225](../patches/0225-apple-user-activity-hook.patch) | Apple: GPUI's delegates give an `NSUserActivity` that is not a web link (a Spotlight result) to a registered function ([services-opened.md](services-opened.md)); on macOS a web link goes to `open_urls`, as on iOS, and the function never sees it |
| [0226](../patches/0226-windows-new-window-on-work-area.patch) | Windows: a new window is kept on its monitor's work area: a frame larger than it shrinks to fit (never below the window's min size), then slides on, title bar first; windows that fit and fullscreen are untouched |
| [0227](../patches/0227-windows-menu-bar-press.patch) | Windows: a non-client press on an `HMENU` menu bar (`HTMENU`) is left to `DefWindowProc`, so the menu opens |
| [0228](../patches/0228-windows-redirection-bitmap-for-opaque-windows.patch) | Windows: `WindowParams` carries `window_background`; under DirectComposition only a see-through window (transparent, blurred, Mica) is created with `WS_EX_NOREDIRECTIONBITMAP`, so an opaque one draws its `HMENU` menu bar ([system-windows.md](system-windows.md)) |

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
