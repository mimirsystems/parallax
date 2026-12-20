// Ported from longbridge/gpui-kit crates/component/src/window_border.rs @ 57db94a (itself from zed-industries/gpui's
// examples/window_shadow.rs). Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Kept: the shadow padding on each untiled side (positioner's `frame_insets`), `set_client_inset` kept at the full
// size even while tiled (gpui-kit: clearing it makes the first resize after a restore double-count the shadow),
// `set_client_corner_radii`, the 1 px frame border on untiled sides, resizing from a narrow band (`RESIZE_HIT_SIZE`, 4)
// around the visible frame (`resize_edge`) with a cursor zone per edge and corner (corners after edges, so they win),
// only while the window is resizable; the shadow fainter in an inactive window.
// Changed: the frame is the Scaffold's own root, which paints the opaque ground, so it casts the shadow itself
// (gpui-kit's clipped shadow regions keep a translucent window's content clean; a Scaffold's ground is opaque); every
// corner is square once any edge is tiled, as libadwaita's `.tiled-*` windows; the radius and inset are
// `ScaffoldTokens`; the shadow layers and the outline are libadwaita's (`src/stylesheet/widgets/_window.scss` @ 1.10.0,
// values only, third_party/libadwaita/PORTED.md); `resize_edge` and the cursor zones are tables.
// Dropped: the `WindowBorder` element and its setters, `window_paddings`, `window_content_insets`,
// `window_safe_insets` (dialog.rs has it), the text-selection and drag hand-off on a resize press, the tests.

//! A client-decorated window's frame, drawn by the [`crate::Scaffold`] where the compositor leaves decorations to the
//! app (GNOME): rounded corners, a soft shadow and a hairline outline as libadwaita's `window.csd`, square and flush
//! while tiled or maximized, and resizing from its edges. See docs/widgets-scaffold.md.

use gpui::{
    AnyElement, App, BoxShadow, Corners, CursorStyle, Decorations, Div, Edges, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point,
    ResizeEdge, Size, Stateful, Styled as _, Tiling, Window, div, hsla, point,
    prelude::FluentBuilder as _, px,
};

use crate::{ActiveTheme as _, positioner::frame_insets, scaffold::ScaffoldTokens};

/// Half the width of the resize band on each side of the visible frame's edge (gpui-kit's `RESIZE_HIT_SIZE`).
const RESIZE_HIT_SIZE: Pixels = px(4.);

/// libadwaita's `window.csd` box-shadow layers (`_window.scss` @ 1.10.0): (CSS blur radius, spread, black alpha),
/// focused and backdrop (unfocused). GPUI's `blur_radius` is the Gaussian's sigma, half CSS's blur radius. The last row
/// is the 1 px ring that edges a window on a light background. To change the shadow: a number.
const SHADOW: [(f32, f32, f32); 3] = [(14., 5., 0.15), (5., 2., 0.10), (0., 1., 0.05)];
const BACKDROP_SHADOW: [(f32, f32, f32); 3] = [(14., 5., 0.), (10., 5., 0.08), (0., 1., 0.05)];
/// libadwaita's `$window_outline_color` (`_colors.scss` @ 1.10.0): white at 7 %, drawn just inside the window's edge.
const OUTLINE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 1.,
    a: 0.07,
};
/// libadwaita's `--border-opacity` (`_colors.scss`): a tiled window's edge is the foreground at 15 %.
const TILED_BORDER_OPACITY: f32 = 0.15;

/// The window's corner radii: `ScaffoldTokens::window_radius` on every corner of a client-decorated window that is
/// neither tiled nor maximized, square otherwise (and always square under server decorations). Content that paints
/// its own background into a window corner (a bottom bar) rounds that corner by these too: GPUI clips children to a
/// rectangle, so the frame's radius alone leaves their square corner showing.
pub fn window_corner_radii(window: &Window, cx: &App) -> Corners<Pixels> {
    let radius = cx.theme().layout.scaffold.window_radius;
    match window.window_decorations() {
        Decorations::Client { tiling } if !tiling.is_tiled() => Corners::all(radius),
        Decorations::Client { .. } | Decorations::Server => Corners::default(),
    }
}

/// Makes `root` (the Scaffold's own box, which paints the ground) the window's frame when the window is
/// client-decorated: rounded, outlined and casting libadwaita's shadow while it floats, square with a hairline on its
/// free sides while tiled, flush while maximized. Under server decorations `root` is unchanged.
pub(crate) fn frame(root: Stateful<Div>, window: &Window, cx: &App) -> Stateful<Div> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return root;
    };
    let radii = window_corner_radii(window, cx);
    let (color, layers) = match (tiling.is_tiled(), window.is_window_active()) {
        (false, true) => (OUTLINE, SHADOW.as_slice()),
        (false, false) => (OUTLINE, BACKDROP_SHADOW.as_slice()),
        (true, _) => (
            cx.theme().colors.foreground.opacity(TILED_BORDER_OPACITY),
            [].as_slice(),
        ),
    };
    let shadows = layers
        .iter()
        .map(|&(blur, spread, alpha)| BoxShadow {
            color: hsla(0., 0., 0., alpha),
            offset: point(px(0.), px(0.)),
            blur_radius: px(blur / 2.),
            spread_radius: px(spread),
            inset: false,
        })
        .collect();
    root.rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .rounded_bl(radii.bottom_left)
        .rounded_br(radii.bottom_right)
        .border_color(color)
        .when(!tiling.top, |this| this.border_t_1())
        .when(!tiling.bottom, |this| this.border_b_1())
        .when(!tiling.left, |this| this.border_l_1())
        .when(!tiling.right, |this| this.border_r_1())
        .shadow(shadows)
}

/// The window's backdrop around `frame`: transparent room for the shadow on each untiled side (the client inset,
/// told to the platform so the window's geometry leaves it out), and the resize band with its cursors. Always the same
/// element, so ids inside keep their paths when the decorations change at run time.
pub(crate) fn backdrop(
    frame: AnyElement,
    tokens: &ScaffoldTokens,
    window: &mut Window,
) -> AnyElement {
    let decorations = window.window_decorations();
    let Decorations::Client { tiling } = decorations else {
        return div()
            .id("window-backdrop")
            .size_full()
            .child(frame)
            .into_any_element();
    };
    let inset = tokens.window_inset;
    window.set_client_inset(inset);
    // Only Wayland's compositor shapes its effects (blur, shadow) to the window's corners.
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    window.set_client_corner_radii(match tiling.is_tiled() {
        true => Corners::default(),
        false => Corners::all(tokens.window_radius),
    });
    let pad = frame_insets(decorations, inset);
    let size = window.window_bounds().get_bounds().size;
    let resizable = window.is_resizable();
    div()
        .id("window-backdrop")
        .size_full()
        .flex()
        .flex_col()
        .pt(pad.top)
        .pb(pad.bottom)
        .pl(pad.left)
        .pr(pad.right)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let Decorations::Client { tiling } = window.window_decorations() else {
                return;
            };
            let size = window.window_bounds().get_bounds().size;
            if let (true, Some(edge)) = (
                window.is_resizable(),
                resize_edge(event.position, size, pad, tiling),
            ) {
                cx.stop_propagation();
                window.start_window_resize(edge);
            }
        })
        .child(frame)
        .when(resizable, |this| {
            this.child(
                div()
                    .absolute()
                    .size_full()
                    .children(resize_zones(size, pad, tiling)),
            )
        })
        .into_any_element()
}

/// The resize bands: (edge, whether it applies, origin, size) in window coordinates for a window of `size` whose
/// frame sits `pad` in from each side. Corners follow edges, so a corner's cursor and press win where they overlap.
fn zones(
    size: Size<Pixels>,
    pad: Edges<Pixels>,
    tiling: Tiling,
) -> [(ResizeEdge, bool, Point<Pixels>, Size<Pixels>); 8] {
    let (left, right) = (
        pad.left - RESIZE_HIT_SIZE,
        size.width - pad.right - RESIZE_HIT_SIZE,
    );
    let (top, bottom) = (
        pad.top - RESIZE_HIT_SIZE,
        size.height - pad.bottom - RESIZE_HIT_SIZE,
    );
    let band = RESIZE_HIT_SIZE * 2.;
    let across = Size::new(right - left + band, band);
    let down = Size::new(band, bottom - top + band);
    let corner = Size::new(band, band);
    [
        (ResizeEdge::Top, !tiling.top, point(left, top), across),
        (
            ResizeEdge::Bottom,
            !tiling.bottom,
            point(left, bottom),
            across,
        ),
        (ResizeEdge::Left, !tiling.left, point(left, top), down),
        (ResizeEdge::Right, !tiling.right, point(right, top), down),
        (
            ResizeEdge::TopLeft,
            !tiling.top && !tiling.left,
            point(left, top),
            corner,
        ),
        (
            ResizeEdge::TopRight,
            !tiling.top && !tiling.right,
            point(right, top),
            corner,
        ),
        (
            ResizeEdge::BottomLeft,
            !tiling.bottom && !tiling.left,
            point(left, bottom),
            corner,
        ),
        (
            ResizeEdge::BottomRight,
            !tiling.bottom && !tiling.right,
            point(right, bottom),
            corner,
        ),
    ]
}

/// The edge a press at `position` resizes: the last zone holding it (a corner over its edges).
fn resize_edge(
    position: Point<Pixels>,
    size: Size<Pixels>,
    pad: Edges<Pixels>,
    tiling: Tiling,
) -> Option<ResizeEdge> {
    zones(size, pad, tiling)
        .into_iter()
        .rev()
        .find(|(_, applies, origin, size)| {
            *applies && gpui::Bounds::new(*origin, *size).contains(&position)
        })
        .map(|(edge, ..)| edge)
}

/// A cursor-only box per resize zone; the press goes to the backdrop's handler. Laid out in the backdrop's content
/// box, so each zone moves from window coordinates by the padding.
fn resize_zones(size: Size<Pixels>, pad: Edges<Pixels>, tiling: Tiling) -> Vec<AnyElement> {
    zones(size, pad, tiling)
        .into_iter()
        .filter(|(_, applies, ..)| *applies)
        .map(|(edge, _, origin, size)| {
            // Edge → its resize cursor.
            let cursor = match edge {
                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
            };
            div()
                .absolute()
                .left(origin.x - pad.left)
                .top(origin.y - pad.top)
                .w(size.width)
                .h(size.height)
                .cursor(cursor)
                .into_any_element()
        })
        .collect()
}
