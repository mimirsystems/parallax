# Scaffold window chrome

The title bar and window frame a [`Scaffold`](widgets-scaffold.md) draws for a client-decorated window.

`WindowChrome::Native` (default) leaves the title bar to the OS; `Client` asks for a transparent title bar and client
decorations (`WindowChrome::options(window_options)`), and the Scaffold draws gpui-kit's bar: a drag region, double
click to zoom, the window controls on Windows and Linux, and on macOS room for the traffic lights. A Linux window the
compositor leaves client-decorated (GNOME refuses server decorations; KDE grants them, and keeps its own) gets the bar
whatever the chrome; `WindowChrome::draws_bar(window)` tells the app, so it can put its menus in the bar
(`title_bar_child`) or, without one, above its content.

On Linux the bar stands in for GNOME's header bar: libadwaita's 46 px `headerbar.titlebar`, 7 px at its sides, and its
window controls (a 24 px circle of the foreground at 10 %, 15 % hovered, 30 % pressed, 3 px apart, in the desktop's
button layout). Windows keeps full-height caption buttons.

A client-decorated window also gets its frame from the Scaffold ([window_frame.rs](../crates/widgets/src/scaffold/window_frame.rs),
gpui-kit's `window_border.rs`): the Scaffold's own box is the frame, rounded by `window_radius`, outlined by
libadwaita's 1 px `$window_outline_color` (white at 7 %) and casting libadwaita's `window.csd` shadow (fainter while
the window is in the background), inside `window_inset` of transparent room (`Window::set_client_inset`). A 4 px band
either side of the frame's edge resizes it, with the resize cursors. Tiled or maximized, the corners square up and the
shadow goes, as libadwaita's `.tiled` windows. GPUI clips to rectangles, so content that paints its own background into
a window corner (a bottom bar) rounds it by `window_corner_radii(window, cx)`; nothing outside the Scaffold may paint
the whole window, or it covers the room the shadow is drawn in. Dialogs, sheets and their scrim stay inside the frame
and follow its corners; popups and toasts keep clear of it (the positioner's frame insets). Values: libadwaita `src/stylesheet` @ 1.10.0, read for
facts ([ledger](../third_party/libadwaita/PORTED.md)).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
