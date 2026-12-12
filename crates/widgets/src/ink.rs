// Ported from flutter/flutter packages/flutter/lib/src/material/ink_ripple.dart @ the stable tag pinned in
// third_party/flutter/PORTED.md. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Dropped: `InkFeature`/`MaterialInkController` (the render-object ink tree), `InkSplash`/`InkSparkle`, the
// `onRemoved` callback, and `rectCallback`/`customBorder` (the clip is the element's rounded rect).

//! G1: ink. A circle grows from the press point (Flutter's `InkRipple`), fades out after release, and the part's
//! state layer shows hover, focus and press as a flat overlay. Frames are asked for only while a ripple moves.
//! See docs/widgets-parts.md.

use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    Bounds, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, point, px,
};
use parallax_motion::{Curve as _, Curves};
use web_time::Instant;

use crate::{
    ActiveTheme as _, InkKind, InkRipple, InkTokens, pointer::hover_by_touch, press_track,
};

/// What one ripple looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RippleFrame {
    pub radius: Pixels,
    pub center: Point<Pixels>,
    /// Multiplier of the ink's opacity, 0..=1.
    pub alpha: f32,
}

/// Flutter's `_getSplashRadiusForPositionInSize`: the distance from `origin` to the farthest corner of `size`.
pub(crate) fn target_radius(size: gpui::Size<Pixels>, origin: Point<Pixels>) -> Pixels {
    let corners = [
        point(px(0.), px(0.)),
        point(size.width, px(0.)),
        point(px(0.), size.height),
        point(size.width, size.height),
    ];
    corners
        .into_iter()
        .map(|c| (f32::from(c.x - origin.x).powi(2) + f32::from(c.y - origin.y).powi(2)).sqrt())
        .fold(0., f32::max)
        .into()
}

fn interval(elapsed: Duration, begin: Duration, end: Duration) -> f32 {
    let span = end.saturating_sub(begin).as_secs_f32();
    if span <= 0. {
        // A zero-length interval is already complete (an instant ripple), not 0/0 = NaN.
        return if elapsed < begin { 0. } else { 1. };
    }
    ((elapsed.as_secs_f32() - begin.as_secs_f32()) / span).clamp(0., 1.)
}

/// The ripple `since_down` after the press, `since_up` after the release (`None` while held), in a box of `size`
/// pressed at `origin`. `None` once it has faded out. Flutter's controllers: the radius and the origin ease over
/// `radius` from the press point to the centre, alpha rises over `fade_in`, and after release falls over `fade_out`.
pub(crate) fn frame(
    spec: &InkRipple,
    size: gpui::Size<Pixels>,
    origin: Point<Pixels>,
    since_down: Duration,
    since_up: Option<Duration>,
) -> Option<RippleFrame> {
    if since_up.is_some_and(|up| up >= spec.fade_out) {
        return None;
    }
    let target = target_radius(size, origin);
    let ease = |t: f32| Curves::EASE.transform(t);
    let t = ease(interval(since_down, Duration::ZERO, spec.radius));
    let start = f32::from(target) * spec.start_fraction;
    let radius = px(start + (f32::from(target) + f32::from(spec.end_extra) - start) * t);
    let centre = point(size.width / 2., size.height / 2.);
    let center = point(
        origin.x + (centre.x - origin.x) * t,
        origin.y + (centre.y - origin.y) * t,
    );
    let rise = interval(since_down, Duration::ZERO, spec.fade_in);
    let fall = since_up.map_or(1., |up| 1. - interval(up, Duration::ZERO, spec.fade_out));
    Some(RippleFrame {
        radius,
        center,
        alpha: rise * fall,
    })
}

/// Segments per quarter circle of the ripple and of each rounded corner it is cut to.
const ARC_SEGMENTS: usize = 8;

/// `count + 1` points of the arc round `centre` of `radius` from angle `from` (radians, y down) a quarter turn on.
fn arc(
    centre: Point<Pixels>,
    radius: Pixels,
    from: f32,
    count: usize,
) -> impl Iterator<Item = Point<Pixels>> {
    (0..=count).map(move |i| {
        let angle = from + std::f32::consts::FRAC_PI_2 * i as f32 / count as f32;
        point(
            centre.x + radius * angle.cos(),
            centre.y + radius * angle.sin(),
        )
    })
}

/// The ripple circle at `center`, cut to the part's surface (`bounds` with corner `radii`) so it never paints into
/// the square corners outside it: both as convex polygons (clockwise, y down), the circle clipped by the rounded
/// rect one edge at a time (Sutherland–Hodgman).
pub(crate) fn clipped_ripple(
    center: Point<Pixels>,
    radius: Pixels,
    bounds: Bounds<Pixels>,
    radii: gpui::Corners<Pixels>,
) -> Vec<Point<Pixels>> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let radii = radii.clamp_radii_for_quad_size(bounds.size);
    let (left, top) = (bounds.origin.x, bounds.origin.y);
    let (right, bottom) = (left + bounds.size.width, top + bounds.size.height);
    // (corner centre, radius, start angle) per corner, clockwise from the top left.
    let corners = [
        (
            point(left + radii.top_left, top + radii.top_left),
            radii.top_left,
            PI,
        ),
        (
            point(right - radii.top_right, top + radii.top_right),
            radii.top_right,
            -FRAC_PI_2,
        ),
        (
            point(right - radii.bottom_right, bottom - radii.bottom_right),
            radii.bottom_right,
            0.,
        ),
        (
            point(left + radii.bottom_left, bottom - radii.bottom_left),
            radii.bottom_left,
            FRAC_PI_2,
        ),
    ];
    let surface: Vec<_> = corners
        .into_iter()
        .flat_map(|(centre, radius, from)| arc(centre, radius, from, ARC_SEGMENTS))
        .collect();
    let mut shape: Vec<_> = (0..4)
        .flat_map(|quarter| arc(center, radius, FRAC_PI_2 * quarter as f32, ARC_SEGMENTS).skip(1))
        .collect();
    // Clockwise with y down: a point is inside an edge a→b when it is on its right, cross(b - a, p - a) >= 0.
    let cross = |a: Point<Pixels>, b: Point<Pixels>, p: Point<Pixels>| {
        f32::from(b.x - a.x) * f32::from(p.y - a.y) - f32::from(b.y - a.y) * f32::from(p.x - a.x)
    };
    for (i, &a) in surface.iter().enumerate() {
        let b = surface[(i + 1) % surface.len()];
        if a == b || shape.is_empty() {
            continue;
        }
        let input = std::mem::take(&mut shape);
        for (j, &p) in input.iter().enumerate() {
            let q = input[(j + 1) % input.len()];
            let (p_side, q_side) = (cross(a, b, p), cross(a, b, q));
            if p_side >= 0. {
                shape.push(p);
            }
            if (p_side >= 0.) != (q_side >= 0.) {
                let t = p_side / (p_side - q_side);
                shape.push(point(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t));
            }
        }
    }
    shape
}

/// One press: where, when, and when it was let go.
#[derive(Clone, Copy)]
struct Press {
    origin: Point<Pixels>,
    down: Instant,
    up: Option<Instant>,
}

/// The ripples of one ink layer, kept in keyed state, and whether the pointer is over it (for a surface that does not
/// track hover itself).
#[derive(Default)]
struct Ripples {
    presses: Vec<Press>,
    hovered: bool,
}

impl Ripples {
    /// The element's origin is not known here: the window position is stored, `paint` subtracts it.
    fn press(&mut self, origin: Point<Pixels>, now: Instant) {
        self.presses.push(Press {
            origin,
            down: now,
            up: None,
        });
    }

    fn release(&mut self, now: Instant) {
        self.presses
            .iter_mut()
            .filter(|p| p.up.is_none())
            .for_each(|press| press.up = Some(now));
    }

    /// A press that leaves nothing to fade: the state layer alone follows it.
    fn forget(&mut self, _: Instant) {
        self.presses.clear();
    }
}

/// What an ink layer listens for, from its tokens: nothing, the press (for the state layer), or ripples too.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tracking {
    Off,
    PressState,
    Ripple,
}

/// G1: the ink layer. Put it as the last child of a `relative` part (the button's surface); it fills the part, paints
/// the state layer and ripples over it, and lets every pointer event through. With the default [`InkKind::None`] it paints nothing and asks for no frame.
/// `hovered` is the surface's own hover, or `None` for the layer to track the pointer over itself (it covers the
/// surface).
pub(crate) fn ink(
    id: impl Into<gpui::ElementId>,
    tokens: InkTokens,
    surface: Surface,
    hovered: Option<bool>,
    focused: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) -> impl IntoElement {
    let color = tokens.color.unwrap_or(cx.theme().colors.foreground);
    let layer = tokens.state_layer;
    let ripples = window.use_keyed_state(id, cx, |_, _| Ripples::default());
    let own_hover = hovered.is_none() && layer.hover > 0.;
    let hovered = hovered.unwrap_or_else(|| ripples.read(cx).hovered);
    let pressed = ripples.read(cx).presses.iter().any(|p| p.up.is_none());
    let overlay = [
        (pressed, layer.press),
        (focused, layer.focus),
        (hovered, layer.hover),
    ]
    .into_iter()
    .find_map(|(on, alpha)| (on && alpha > 0.).then_some(alpha))
    .unwrap_or(0.);
    let tracking = match (tokens.kind, layer.press > 0.) {
        (InkKind::Ripple, _) => Tracking::Ripple,
        (_, true) => Tracking::PressState,
        (_, false) => Tracking::Off,
    };
    let ripple_spec = (tracking == Tracking::Ripple).then_some(tokens.ripple);
    let paint_state = ripples.clone();
    let hover_state = ripples.clone();
    let layer = div()
        .id("ink-layer")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .when(own_hover, move |el| {
            el.on_hover(move |on, window, cx| {
                if *on && hover_by_touch(window) {
                    return;
                }
                hover_state.update(cx, |r, _| r.hovered = *on);
                window.refresh();
            })
        });
    let layer = match tracking {
        Tracking::Off => layer,
        Tracking::PressState => press_track::listen(
            layer,
            &ripples,
            |r, at, now| r.press(at, now),
            Ripples::forget,
        ),
        Tracking::Ripple => press_track::listen(
            layer,
            &ripples,
            |r, at, now| r.press(at, now),
            Ripples::release,
        ),
    };
    layer.child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                paint(
                    bounds,
                    surface,
                    overlay,
                    color,
                    ripple_spec.as_ref(),
                    &paint_state,
                    window,
                    cx,
                )
            },
        )
        .absolute()
        .size_full(),
    )
}

/// The shape of the surface the ink paints over: its corner radii and corner shape, so the state layer and the
/// ripples stay inside its rounded corners.
#[derive(Clone, Copy)]
pub(crate) struct Surface {
    radii: gpui::Corners<gpui::AbsoluteLength>,
    corner_shape: gpui::CornerShape,
}

/// `surface` with the ink layer over it when the theme's `parts.ink` asks for ink or a state layer, else `surface`
/// as it was. Every pressable widget with a surface calls this once, after styling it (the ink takes its corners),
/// so a look turns ink on for all of them. The surface becomes `relative` and clips its children to its bounds.
pub(crate) fn pressable<E: gpui::Styled + gpui::ParentElement>(
    mut surface: E,
    id: impl Into<gpui::ElementId>,
    hovered: Option<bool>,
    focused: bool,
    window: &mut Window,
    cx: &mut gpui::App,
) -> E {
    let tokens = cx.theme().parts.ink;
    let layer = tokens.state_layer;
    let on =
        tokens.kind != InkKind::None || layer.press > 0. || layer.hover > 0. || layer.focus > 0.;
    if !on {
        return surface;
    }
    let style = surface.style();
    let mut radii = gpui::Corners::default();
    gpui::Refineable::refine(&mut radii, &style.corner_radii);
    let shape = Surface {
        radii,
        corner_shape: style.corner_shape.unwrap_or_default(),
    };
    // `InkTokens::color`'s `None` is the part's own text colour, so a filled button's ripple matches its label.
    let color = tokens
        .color
        .or(style.text.color)
        .unwrap_or(cx.theme().colors.foreground);
    surface.relative().overflow_hidden().child(ink(
        id,
        InkTokens {
            color: Some(color),
            ..tokens
        },
        shape,
        hovered,
        focused,
        window,
        cx,
    ))
}

#[allow(clippy::too_many_arguments)]
fn paint(
    bounds: Bounds<Pixels>,
    surface: Surface,
    overlay: f32,
    color: Hsla,
    spec: Option<&InkRipple>,
    ripples: &gpui::Entity<Ripples>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let radii = surface.radii.to_pixels(window.rem_size());
    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
        if overlay > 0. {
            window.paint_quad(
                fill(bounds, color.opacity(overlay))
                    .corner_radii(radii)
                    .corner_shape(surface.corner_shape),
            );
        }
        let Some(spec) = spec else {
            return;
        };
        let now = cx.background_executor().now();
        let mut moving = false;
        ripples.update(cx, |r, _| {
            r.presses.retain(|press| {
                let local = point(
                    press.origin.x - bounds.origin.x,
                    press.origin.y - bounds.origin.y,
                );
                let Some(f) = frame(
                    spec,
                    bounds.size,
                    local,
                    now - press.down,
                    press.up.map(|up| now - up),
                ) else {
                    return false;
                };
                // Held and fully grown and faded in: nothing moves, so no frame is asked for.
                moving |= press.up.is_some() || now - press.down < spec.radius.max(spec.fade_in);
                let center = point(bounds.origin.x + f.center.x, bounds.origin.y + f.center.y);
                let mut path = gpui::PathBuilder::fill();
                for (i, at) in clipped_ripple(center, f.radius, bounds, radii)
                    .into_iter()
                    .enumerate()
                {
                    match i {
                        0 => path.move_to(at),
                        _ => path.line_to(at),
                    }
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, color.opacity(spec.opacity * f.alpha));
                }
                true
            });
        });
        if moving {
            window.request_animation_frame();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    const SIZE: gpui::Size<Pixels> = size(px(100.), px(40.));

    #[test]
    fn a_zero_duration_ink_interval_is_finite() {
        let spec = InkRipple {
            radius: Duration::ZERO,
            fade_in: Duration::ZERO,
            ..InkRipple::FLUTTER
        };
        let got = frame(&spec, SIZE, point(px(10.), px(10.)), Duration::ZERO, None)
            .expect("an instant ripple starts");
        assert_eq!(got.alpha, 1., "an instant fade-in is complete");
        assert!(f32::from(got.radius).is_finite(), "radius {:?}", got.radius);
        assert!(
            f32::from(got.center.x).is_finite() && f32::from(got.center.y).is_finite(),
            "centre {:?}",
            got.center
        );
    }

    #[test]
    fn target_radius_reaches_the_farthest_corner() {
        // (name, origin, expected)
        let rows = [
            (
                "top left",
                point(px(0.), px(0.)),
                (100f32.powi(2) + 40f32.powi(2)).sqrt(),
            ),
            (
                "centre",
                point(px(50.), px(20.)),
                (50f32.powi(2) + 20f32.powi(2)).sqrt(),
            ),
        ];
        for (name, origin, expected) in rows {
            assert!(
                (f32::from(target_radius(SIZE, origin)) - expected).abs() < 1e-3,
                "{name}"
            );
        }
    }

    #[test]
    fn a_ripple_follows_flutters_timeline() {
        let spec = InkRipple::FLUTTER;
        let origin = point(px(10.), px(10.));
        let ms = Duration::from_millis;
        // (name, since down, since up, expected alpha, radius check)
        let rows: [(&str, Duration, Option<Duration>, Option<f32>); 5] = [
            ("at the press", ms(0), None, Some(0.)),
            ("faded in", ms(75), None, Some(1.)),
            ("held, grown", ms(1000), None, Some(1.)),
            (
                "half faded out",
                ms(300),
                Some(ms(187)),
                Some(1. - 187. / 375.),
            ),
            ("gone", ms(700), Some(ms(375)), None),
        ];
        for (name, down, up, alpha) in rows {
            let got = frame(&spec, SIZE, origin, down, up);
            assert_eq!(
                got.map(|f| (f.alpha * 100.).round() / 100.),
                alpha.map(|a| (a * 100.).round() / 100.),
                "{name}"
            );
        }
        let start = frame(&spec, SIZE, origin, ms(0), None).expect("starts");
        let end = frame(&spec, SIZE, origin, ms(225), None).expect("grown");
        let target = f32::from(target_radius(SIZE, origin));
        assert!(
            (f32::from(start.radius) - target * 0.3).abs() < 1e-3,
            "starts at 30%"
        );
        assert!(
            (f32::from(end.radius) - (target + 5.)).abs() < 1e-3,
            "ends at target + 5"
        );
        assert_eq!(
            end.center,
            point(px(50.), px(20.)),
            "the centre moves to the middle"
        );
    }

    #[test]
    fn a_ripple_is_cut_to_the_rounded_surface() {
        let surface = Bounds::new(point(px(0.), px(0.)), SIZE);
        // (name, centre, radius, corner radius, the polygon's area / the circle's ∩ the surface's (approx.)).
        let pill = 20.;
        let pill_area = 100. * 40. - (4. - std::f32::consts::PI) * pill * pill;
        let rows = [
            (
                "inside the surface: the whole circle",
                (50., 20.),
                10.,
                8.,
                std::f32::consts::PI * 100.,
            ),
            ("over a pill: the pill", (50., 20.), 200., pill, pill_area),
            (
                "over square corners: the rectangle",
                (50., 20.),
                200.,
                0.,
                100. * 40.,
            ),
        ];
        for (name, (x, y), radius, corner, area) in rows {
            let centre = point(px(x), px(y));
            let polygon =
                clipped_ripple(centre, px(radius), surface, gpui::Corners::all(px(corner)));
            // Every vertex lies in the circle and in the rounded rect (by its corner's distance field).
            for p in &polygon {
                let (px_, py) = (f32::from(p.x), f32::from(p.y));
                assert!(
                    ((px_ - x).powi(2) + (py - y).powi(2)).sqrt() <= radius + 0.01,
                    "{name}: {p:?}"
                );
                let qx = (px_ - 50.).abs() - (50. - corner);
                let qy = (py - 20.).abs() - (20. - corner);
                let outside = (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt() - corner;
                assert!(
                    outside <= 0.01,
                    "{name}: {p:?} outside the surface by {outside}"
                );
            }
            // The shoelace area: within 2% of the shape it stands for (its arcs are 8 segments a quarter).
            let shoelace = (0..polygon.len())
                .map(|i| {
                    let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
                    f32::from(a.x) * f32::from(b.y) - f32::from(b.x) * f32::from(a.y)
                })
                .sum::<f32>()
                .abs()
                / 2.;
            assert!(
                (shoelace / area - 1.).abs() < 0.02,
                "{name}: area {shoelace}, expected {area}"
            );
        }
    }

    #[test]
    fn the_default_ink_paints_nothing() {
        assert_eq!(InkTokens::default().kind, InkKind::None);
        assert_eq!(
            InkTokens::default().state_layer,
            crate::StateLayer::default()
        );
    }
}
