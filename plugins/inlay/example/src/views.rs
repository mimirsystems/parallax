//! The views page: a video, a map and a web page with a pane of glass to drag over them. The glass bends what the OS
//! draws, which GPUI never sees, through the pictures the views give it (docs/live-images.md). A badge of the app's own
//! lies over each view and under the glass; "No glass" shows what the page costs without it.

use parallax::gpui::{
    AnyElement, App, BackdropMaterial, Context, HitboxBehavior, IntoElement, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Styled as _, TouchDragEvent,
    TouchPhase, Window, canvas, div, hsla, point, px,
};
use parallax::widgets::{Button, ButtonVariant};
use parallax_inlay::{Error, Inlay, NativeObject, bundled_asset_address};
use parallax_inlay_map::{MapCamera, MapCoordinate, MapView};
use parallax_inlay_video::{VideoFit, VideoPlayer, VideoView};
use parallax_inlay_web_view::{WebSession, WebView};

use crate::Demo;

/// The pane's width and height.
const PANE: (f32, f32) = (240., 150.);
/// The pane's glass: its button's label and its material. To add one: a row.
const LOOKS: [(&str, Option<BackdropMaterial>); 3] = [
    ("No glass", None),
    (
        "Clear",
        Some(BackdropMaterial::clear().bezel(28.).depth(24.)),
    ),
    ("Frosted", Some(BackdropMaterial::glass())),
];
/// Straight lines, so a bend shows, and a bar that never stops, so a picture that is late does too.
const WEB_PAGE: &str = "<!doctype html><meta name=viewport content='width=device-width'><style>
body{margin:0;font:600 17px system-ui;background:repeating-linear-gradient(90deg,#fff 0 22px,#dbe7ff 22px 24px)}
h1{margin:12px 16px;font-size:24px;color:#1647c9}p{margin:8px 16px}
i{display:block;width:64px;height:26px;border-radius:8px;background:#e5382d;animation:go 3s linear infinite alternate}
@keyframes go{to{transform:translateX(calc(100vw - 64px))}}
</style><h1>A web page</h1><i></i><p>Scroll me, and drag the glass over these lines of text.<p>The red bar is the page's own
animation.<p>One<p>Two<p>Three<p>Four<p>Five<p>Six<p>Seven<p>Eight<p>Nine<p>Ten";

/// The objects behind the views, made on the first draw (they need the window), and the pane.
pub struct State {
    player: Option<Result<NativeObject<VideoPlayer>, Error>>,
    web: Option<Result<NativeObject<WebSession>, Error>>,
    look: usize,
    /// The pane's top left corner on the page.
    pane: Point<Pixels>,
    /// While it is dragged: from the pointer to the pane's corner.
    grab: Option<Point<Pixels>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            player: None,
            web: None,
            look: 1,
            pane: point(px(90.), px(120.)),
            grab: None,
        }
    }
}

/// A view in its third of the page, the app's badge over it.
fn tile(label: &'static str, view: Result<AnyElement, String>) -> impl IntoElement {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(view.unwrap_or_else(|why| div().p(px(12.)).child(why).into_any_element()))
        .child(
            div()
                .absolute()
                .left(px(12.))
                .bottom(px(12.))
                .px(px(10.))
                .py(px(4.))
                .rounded_full()
                .bg(hsla(0.12, 1., 0.55, 1.))
                .text_color(hsla(0., 0., 0.1, 1.))
                .child(label),
        )
}

impl State {
    /// A pointer on the pane, the mouse or a finger, with a finger's phases.
    fn drag(&mut self, phase: TouchPhase, at: Point<Pixels>) {
        match phase {
            TouchPhase::Started => self.grab = Some(self.pane - at),
            TouchPhase::Moved => self.pane = self.grab.map_or(self.pane, |grab| at + grab),
            TouchPhase::Ended | TouchPhase::Cancelled => self.grab = None,
        }
    }
}

/// Over the pane: hears the mouse and the finger that went down on it.
fn drag_layer(cx: &Context<Demo>) -> impl IntoElement {
    let demo = cx.weak_entity();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::BlockMouse),
        move |_, hitbox, window, _| {
            let drag = move |phase, at, cx: &mut App| {
                // The window may have closed since.
                demo.update(cx, |demo, cx| {
                    demo.views.drag(phase, at);
                    cx.notify();
                })
                .ok();
            };
            window.on_mouse_event({
                let (drag, hitbox) = (drag.clone(), hitbox.clone());
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble() && hitbox.is_hovered(window) {
                        drag(TouchPhase::Started, event.position, cx);
                    }
                }
            });
            window.on_mouse_event({
                let drag = drag.clone();
                move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.dragging() {
                        drag(TouchPhase::Moved, event.position, cx);
                    }
                }
            });
            window.on_mouse_event({
                let drag = drag.clone();
                move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        drag(TouchPhase::Ended, event.position, cx);
                    }
                }
            });
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                if event.phase == TouchPhase::Started {
                    if !hitbox.is_hovered(window) {
                        return;
                    }
                    // Takes the finger: it is no tap, and scrolls nothing.
                    window.prevent_default();
                }
                drag(event.phase, event.position, cx);
            });
        },
    )
    .absolute()
    .size_full()
}

pub fn draw(demo: &mut Demo, window: &mut Window, cx: &mut Context<Demo>) -> AnyElement {
    let state = &mut demo.views;
    let player = state.player.get_or_insert_with(|| {
        let film = bundled_asset_address("h264-480.mp4");
        let film = VideoPlayer::new(film).playing(true).looping(true);
        NativeObject::new(film.muted(true), window, cx)
    });
    let web = state.web.get_or_insert_with(|| {
        NativeObject::new(WebSession::new("").html(Some(WEB_PAGE.into())), window, cx)
    });
    let corners = px(20.);
    let video = player.as_ref().map(|player| {
        Inlay::new(
            "views-video",
            VideoView::new(player.clone()).fit(VideoFit::Cover),
        )
        .corner_radii(corners)
        .size_full()
        .into_any_element()
    });
    let map = Inlay::new(
        "views-map",
        MapView::new(MapCamera::new(MapCoordinate::new(38.7223, -9.1393), 13.)),
    )
    .corner_radii(corners)
    .size_full()
    .into_any_element();
    let page = web.as_ref().map(|web| {
        Inlay::new("views-web", WebView::new(web.clone()))
            .corner_radii(corners)
            .size_full()
            .into_any_element()
    });
    let pane = LOOKS[state.look].1.map(|glass| {
        div()
            .absolute()
            .left(state.pane.x)
            .top(state.pane.y)
            .w(px(PANE.0))
            .h(px(PANE.1))
            .rounded(px(36.))
            .backdrop(glass)
            .flex()
            .items_center()
            .justify_center()
            .child("Drag me")
            .child(drag_layer(cx))
    });
    let look = state.look;
    let looks = LOOKS.iter().enumerate().map(|(index, (label, _))| {
        Button::new(*label)
            .variant(match index == look {
                true => ButtonVariant::Primary,
                false => ButtonVariant::Ghost,
            })
            .label(*label)
            .on_click(cx.listener(move |demo, _, _, cx| {
                demo.views.look = index;
                cx.notify();
            }))
    });
    div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(12.))
        .child(div().flex().gap(px(4.)).children(looks))
        .child(tile("Video", video.map_err(Error::to_string)))
        .child(tile("Map", Ok(map)))
        .child(tile("Web page", page.map_err(Error::to_string)))
        .children(pane)
        .into_any_element()
}
