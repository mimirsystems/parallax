# Scroll groups of native views on Android

Views painted with the same `NativeViewStyle::group` scroll as one. Java's
[NativeViewGroup](../crates/android/java/io/github/xuckless/parallax/NativeViewGroup.java) gives them one parent, where
each keeps its place in the content: a scroll step moves the parent, lays nothing out and redraws nothing.
[native_view_placement.rs](../crates/android/src/native_view_placement.rs) decides the places from the core's
([native-view-placement.md](native-view-placement.md)); [native-view-android.md](native-view-android.md) is the whole
path.

| Container | When | A scroll step |
|---|---|---|
| `InSurface` | API 34+, no accessibility service running | one transaction that GPUI's next buffer carries (`applyTransactionToFrame`), so views and holes land together |
| `InWindow` | otherwise | `scrollTo` on a `FrameLayout` in the underlay: up to a frame behind GPUI, as any `View` |

`SurfaceControl`s, `in_surface` views and [StaysInWindow](../crates/android/java/io/github/xuckless/parallax/StaysInWindow.java)
views are never in the container: each frame places them on GPUI's surface.

## The surface

One `SurfaceControlViewHost` per group draws the views. Its surface holds the viewport and a quarter of it more on each
side (`MARGIN`). Two layers move it, because two things do:

- `content`, at the content's origin and cropped to the viewport, moves with **GPUI's** buffer, every scroll step;
- `drawn`, the host's own surface inside it, moves with **the views'** buffer, when the viewport nears the margin's
  edge: `scrollTo` and the new position go in one `applyTransactionOnDraw`, so nothing on screen moves.

A jump further than the margin shows the underlay's colour for the frame or two the views need to draw. A row that
scrolls in is drawn by the views' next buffer, a frame after its hole.

Whatever shows, hides or re-parents such a surface goes with GPUI's buffer too (`NativeViews.applyWithFrame`).
SurfaceFlinger keeps the order of one queue only, and `Transaction.apply()` has another: a group hidden as it was made
by the one, and shown by the other, could stay hidden.

A group's surface frees its buffers while no view of it shows, and goes with its last view.

Android tells only the windows `WindowManager` knows of a new configuration (dark mode, font scale, density, locale).
`ParallaxSurfaceView.onConfigurationChanged` passes it on (`SurfacePackage.notifyConfigurationChanged`) to each group's
window, and to each `in_surface` view's.

## Input, focus, accessibility

- **Touches** are all GPUI's view's: the host's window has an empty touchable region. `NativeViewTouchDispatcher`
  hands them to the child `View` directly, offset by the group's origin and the view's place, which is what a parent
  does. Compose and the platform's widgets read only those coordinates.
- **Focus and the IME** don't reach a `View` in a group's surface, so a kind that needs them says `StaysInWindow`, or
  is painted without a group.
- **Popups** anchored to such a view open where nobody can use them. `WindowManagerGlobal.addView` finds the host by the
  popup's token and adds the popup to the host's surface: cut to the viewport, under GPUI's drawing, its touches GPUI's
  view's. `StaysInWindow` again, which a view of somebody else's class carries as its tag. Dialogs use the Activity's
  window and work.
- **Accessibility** services read a `View` only in the Activity's window. While one runs, groups are `InWindow`, and
  TalkBack reads each view in its placeholder's place as always ([android-a11y.md](android-a11y.md#native-views)). A
  service that starts moves the groups there at once; one that stops changes only new groups.

## Stacking

A group has one place among the frame's views, that of its view painted last. Inside it, views that overlap stack as
painted; views that don't all have the same layer, so a row that scrolls in restacks no other. An `InSurface` group is
above every plain `View`, as any `SurfaceControl` is.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
