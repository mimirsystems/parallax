//! The homepage's widget showcase (docs/site-islands.md): the generic widgets, each as the harness builds it
//! (crates/widget-harness), composed for the page's device frames and drawn in the site theme
//! (crate::site_theme). Stateful demos are a small view each, made once per island, so their subscriptions and
//! timers are set up once.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, BackdropMaterial, FontWeight, MouseButton, SharedString, TouchDragKind, hsla,
};
use parallax::prelude::*;
use parallax::widgets::banner::elastic::{BannerInput, BannerModel, ElasticBanner};
use parallax::widgets::button::elastic::{
    ButtonClicked, ElasticButton, ElasticButtonState, Icon, Phase, Variant,
};
use parallax::widgets::checkbox::elastic::{Check, CheckModel, ElasticCheckbox};
use parallax::widgets::choice_kit::ChoiceState;
use parallax::widgets::containers::avatar::{AvatarModel, ElasticAvatar};
use parallax::widgets::containers::carousel::{CarouselMetrics, CarouselModel, ElasticCarousel};
use parallax::widgets::containers::kit::ContainerState;
use parallax::widgets::date_picker::elastic::{DatePickerInput, DatePickerModel, DatePickerTuning};
use parallax::widgets::feedback::Live;
use parallax::widgets::pickers::{Picker, PickerState};
use parallax::widgets::radio::elastic::{ElasticRadioGroup, RadioModel};
use parallax::widgets::segmented::elastic::{ElasticSegmented, SegmentedModel};
use parallax::widgets::select::SelectState;
use parallax::widgets::select::elastic::{ElasticSelect, ElasticSelectState};
use parallax::widgets::select_list::SelectItem;
use parallax::widgets::text_field::TextField;
use parallax::widgets::text_field::elastic::{ElasticField, ElasticFieldState};
use parallax::widgets::toast::elastic::{ElasticToast, ToastInput, ToastModel};
use parallax::widgets::{ElasticSlider, ElasticSliderState, ElasticSwitch, ElasticSwitchState};
use parallax::widgets::{TouchHold, TouchPointer};

/// The width every control column takes: the harness's 300, so each widget sits at its designed size.
const COLUMN: f32 = 300.;
/// The profile screen's form column and the gap to the date picker (which is 316 px wide, open or not): together
/// they fill the page's largest frame (672 px, less the host's 24 px margins).
const PROFILE_COLUMN: f32 = 288.;
const PROFILE_GAP: f32 = 16.;
/// The date picker's reserved width: its open calendar (`DatePickerMetrics::open_w`).
const PICKER: f32 = 316.;

/// The column a demo can take in its island: [`COLUMN`], or less in a phone-sized frame (the host keeps 24 px each
/// side).
pub(crate) fn column(window: &Window) -> f32 {
    (f32::from(window.viewport_size().width) - 48.).min(COLUMN)
}

fn labels(items: &[&str]) -> Vec<SharedString> {
    items
        .iter()
        .map(|item| SharedString::from(item.to_string()))
        .collect()
}

/// The page's small heading (`.px-layers h3`): heavy, upper case, tight.
fn heading(text: &'static str, size: f32) -> parallax::gpui::Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.1))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(text.to_uppercase())
}

/// Motion, Switch: two switches; tap or drag the knob.
pub fn site_switch(window: &mut Window, cx: &mut App) -> AnyElement {
    let wifi = window.use_keyed_state("site-switch-wifi", cx, |_, cx| {
        ElasticSwitchState::new(true, cx)
    });
    let air = window.use_keyed_state("site-switch-air", cx, |_, cx| {
        ElasticSwitchState::new(false, cx)
    });
    let w = column(window);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(ElasticSwitch::new(&wifi).label("Wi-Fi").width(w))
        .child(ElasticSwitch::new(&air).label("Aeroplane mode").width(w))
        .into_any_element()
}

/// Motion, Segmented: one indicator shared by three segments.
pub fn site_segmented(window: &mut Window, cx: &mut App) -> AnyElement {
    let range = window.use_keyed_state("site-segmented", cx, |_, cx| {
        ChoiceState::new(|t| SegmentedModel::new(3, 0, t), cx)
    });
    ElasticSegmented::new(&range, labels(&["Day", "Week", "Month"])).into_any_element()
}

/// The carousel's pages: the page's depth planes (`.px-plane`), near to far.
const PLANES: [(&str, u32); 4] = [
    ("Desktop", 0xFFFFFF),
    ("iOS", 0xD4D4D4),
    ("Android", 0x8A8A8A),
    ("Web", 0x3D3D3D),
];

/// Motion, Carousel: four pages that follow the finger and snap.
pub fn site_carousel(window: &mut Window, cx: &mut App) -> AnyElement {
    let metrics = CarouselMetrics::derive(CarouselMetrics::DESIGN.base, column(window), 150.);
    let pages = window.use_keyed_state("site-carousel", cx, |_, cx| {
        ContainerState::new(CarouselModel::new(metrics, PLANES.len(), 0.), cx)
    });
    let mut carousel = ElasticCarousel::new(&pages);
    for (name, ink) in PLANES {
        carousel = carousel.child(
            div()
                .size_full()
                .p(px(16.))
                .flex()
                .items_end()
                .justify_end()
                .bg(rgb(0x000000))
                .border_2()
                .border_color(rgb(ink))
                .text_color(rgb(ink))
                .child(heading(name, 26.)),
        );
    }
    carousel.into_any_element()
}

/// Motion, Toast and banner: the banner dismisses with its cross; Send shows a toast for a moment.
pub fn site_notify(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-notify", cx, |window, cx| Notify::new(window, cx))
        .into_any_element()
}

/// How long a toast stays before the app hides it (the toast has no timer of its own).
const TOAST_FOR: Duration = Duration::from_millis(2600);

struct Notify {
    banner: Entity<Live<BannerModel>>,
    toast: Entity<Live<ToastModel>>,
    send: Entity<ElasticButtonState>,
    again: Entity<ElasticButtonState>,
    /// Counts sends, so only the latest send's timer hides the toast.
    sent: u32,
}

impl Notify {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let send = cx.new(|cx| ElasticButtonState::new(Icon::ArrowUp, cx));
        let again = cx.new(|cx| ElasticButtonState::new(Icon::Plus, cx));
        let banner = cx.new(|_| Live::new(|t| BannerModel::new(true, t)));
        let toast = cx.new(|_| Live::new(|t| ToastModel::new(false, t)));
        cx.subscribe(&send, |this, _, _: &ButtonClicked, cx| {
            this.sent += 1;
            let sent = this.sent;
            this.toast.update(cx, |t, cx| t.input(ToastInput::Show, cx));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TOAST_FOR).await;
                this.update(cx, |this, cx| {
                    if this.sent == sent {
                        this.toast.update(cx, |t, cx| t.input(ToastInput::Hide, cx));
                    }
                })
                .ok();
            })
            .detach();
        })
        .detach();
        cx.subscribe(&again, |this, _, _: &ButtonClicked, cx| {
            this.banner
                .update(cx, |b, cx| b.input(BannerInput::Show(true), cx));
        })
        .detach();
        Self {
            banner,
            toast,
            send,
            again,
            sent: 0,
        }
    }
}

impl Render for Notify {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .child(
                ElasticBanner::new(&self.banner, 344.).message("You're offline. Edits save later."),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(ElasticButton::new(&self.again, "Banner").variant(Variant::Ghost))
                    .child(
                        ElasticButton::new(&self.send, "Send")
                            .variant(Variant::Primary)
                            .trailing_icon(Icon::ArrowUp),
                    ),
            )
            .child(ElasticToast::new(&self.toast).message("Message sent"))
    }
}

/// Motion, Publish: press it; the arrow turns into a spinner, which opens into a tick.
pub fn site_publish(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-publish", cx, |window, cx| Publish::new(window, cx))
        .into_any_element()
}

/// How long the pretend publish takes (the harness's 1.6 s).
const PUBLISHING: Duration = Duration::from_millis(1600);

struct Publish {
    button: Entity<ElasticButtonState>,
}

impl Publish {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let button = cx.new(|cx| ElasticButtonState::new(Icon::ArrowRight, cx));
        // The harness's cycle (crates/widget-harness/src/subjects/button.rs): ready → publishing → published →
        // ready again on the next press.
        cx.subscribe(&button, |_, button, _: &ButtonClicked, cx| {
            let next = match button.read(cx).phase() {
                Phase::Idle => Phase::Loading,
                Phase::Loading => return,
                Phase::Done => Phase::Idle,
            };
            button.update(cx, |b, cx| b.set_phase(next, cx));
            if next == Phase::Loading {
                cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(PUBLISHING).await;
                    button.update(cx, |b, cx| {
                        if b.phase() == Phase::Loading {
                            b.set_phase(Phase::Done, cx)
                        }
                    });
                })
                .detach();
            }
        })
        .detach();
        Self { button }
    }
}

impl Render for Publish {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ElasticButton::new(&self.button, "Publish")
            .phase_labels("Publishing", "Published")
            .variant(Variant::Primary)
            .trailing_icon(Icon::ArrowRight)
    }
}

/// "What's in the box", Widgets: a profile screen built from the generic widgets: the form beside a date picker,
/// and the form alone on a phone.
pub fn site_widgets(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-widgets", cx, |window, cx| Profile::new(window, cx))
        .into_any_element()
}

struct Profile {
    avatar: Entity<ContainerState<AvatarModel>>,
    name: Entity<ElasticFieldState>,
    language: Entity<ElasticSelectState>,
    birthday: Entity<PickerState<DatePickerModel>>,
    news: Entity<ChoiceState<CheckModel>>,
    seen_by: Entity<ChoiceState<RadioModel>>,
    cancel: Entity<ElasticButtonState>,
    save: Entity<ElasticButtonState>,
}

impl Profile {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("site-name", cx).placeholder("Your name"));
        field.update(cx, |f, cx| f.set_text("Ada Lovelace", window, cx));
        let languages = ["English", "Français", "Deutsch", "Español", "Italiano"];
        let select = cx.new(|cx| {
            SelectState::new(
                languages.iter().map(|l| SelectItem::new(*l)).collect(),
                Some(0),
                cx,
            )
        });
        Self {
            avatar: cx.new(|cx| ContainerState::new(AvatarModel::new(0.), cx)),
            name: cx.new(|cx| ElasticFieldState::new(field, cx)),
            language: cx.new(|cx| ElasticSelectState::new(select, cx)),
            // Open from the start: the calendar fills its column, and a press on the field closes it.
            birthday: cx.new(|cx| {
                let mut picker =
                    PickerState::new(DatePickerModel::new(DatePickerTuning::default(), 0.), cx);
                picker.input(DatePickerInput::Open(true), cx);
                picker
            }),
            news: cx.new(|cx| ChoiceState::new(|t| CheckModel::new(Check::On, t), cx)),
            seen_by: cx.new(|cx| ChoiceState::new(|t| RadioModel::new(3, Some(1), t), cx)),
            cancel: cx.new(|cx| ElasticButtonState::new(Icon::Close, cx)),
            save: cx.new(|cx| ElasticButtonState::new(Icon::Check, cx)),
        }
    }
}

impl Render for Profile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().colors.muted_foreground;
        let wide =
            f32::from(window.viewport_size().width) >= PROFILE_COLUMN + PROFILE_GAP + PICKER + 48.;
        let col = (f32::from(window.viewport_size().width) - 48.).min(PROFILE_COLUMN);
        let who = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(ElasticAvatar::new(&self.avatar, "Ada Lovelace"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(heading("Ada Lovelace", 18.))
                    .child(div().text_sm().text_color(muted).child("ada@example.com")),
            );
        let first = div()
            .w(px(col))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(who)
            .child(ElasticField::new(&self.name).label("Name").width(col))
            .child(
                ElasticSelect::new(&self.language)
                    .label("Language")
                    .placeholder("Choose")
                    .width(col),
            )
            .child(
                ElasticCheckbox::new(&self.news)
                    .label("Email me news")
                    .width(col),
            )
            .child(
                ElasticRadioGroup::new(&self.seen_by, labels(&["Everyone", "Friends", "Only me"]))
                    .width(col),
            );
        let actions = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(ElasticButton::new(&self.cancel, "Cancel").variant(Variant::Ghost))
            .child(ElasticButton::new(&self.save, "Save").variant(Variant::Primary));
        if !wide {
            return div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(first)
                .child(actions);
        }
        let second = div()
            .w(px(PICKER))
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .child(Picker::new(&self.birthday, PICKER).label("Birthday"))
            .child(actions);
        div()
            .size_full()
            .flex()
            .justify_center()
            .gap(px(PROFILE_GAP))
            .child(first)
            .child(second)
    }
}

/// "What's in the box", Glass: the owner's lens and clean pane over a typeset page (the harness's Glass page,
/// crates/widget-harness/src/glass_page.rs, `lens_stage`), filling the island. The lens wanders until a pointer
/// takes it; both drag.
pub fn site_glass(window: &mut Window, cx: &mut App) -> AnyElement {
    window
        .use_keyed_state("site-glass", cx, |_, _| Glass::new())
        .into_any_element()
}

/// Which pane a press took, and where the press was from its centre.
#[derive(Clone, Copy)]
enum Held {
    Nothing,
    Lens { grab: (f32, f32) },
    Clean { grab: (f32, f32) },
}

/// The homepage lens, stronger than the harness's (curve 2, gap 2r) so the page visibly bends at the rim and
/// grows in the middle at the island's size: a rounder surface (curve 1.4: radius of curvature 1.4 × the bezel, the
/// bezel the whole radius), the page 2.4 radii back, a little more glass and colour fringe. The clean pane keeps the owner's
/// values.
const LENS_CURVE: f32 = 1.4;
const LENS_GAP: f32 = 2.4;
const LENS_DEPTH: f32 = 10.;
const LENS_DISPERSION: f32 = 0.008;

struct Glass {
    started: web_time::Instant,
    /// The lens centre, or None while it still wanders.
    lens: Option<(f32, f32)>,
    /// The clean pane's centre, or None at its resting place.
    clean: Option<(f32, f32)>,
    held: Held,
    /// A finger's drag on a pane, which the stage takes as the mouse's press, moves and release.
    touch: TouchHold,
}

const ESSAY: &str = "Glass bends light because light slows down inside it. The amount of slowing is the refractive index: about 1.5 for window glass, which means light crosses it at two thirds of its speed in air. A ray that meets the surface head on carries straight through. A ray that meets it at an angle turns towards the perpendicular going in and away from it coming out. A lens is a surface whose angle changes steadily from the middle to the rim, so rays further from the centre turn more, and they all lean towards one point. Hold the lens closer to the page than that point and the page looks larger. Hold it further away and the page flips upside down. Blue light slows a little more than red, so each colour bends by a slightly different amount, and a bright edge seen through the rim of a lens splits into a faint fringe. ";

/// The owner's `pane()` defaults (glass_page.rs `pane`).
fn pane() -> BackdropMaterial {
    let mut m = BackdropMaterial::glass();
    (
        m.bezel,
        m.curve,
        m.depth,
        m.soft,
        m.ior,
        m.dispersion,
        m.gap,
    ) = (20., 1.06, 14., 0., 1.5, 0.015, 0.);
    (
        m.frost,
        m.milk,
        m.stain,
        m.saturation,
        m.luminosity,
        m.grain,
    ) = (0., 0., 0., 1., 0., 0.);
    (m.edge, m.shine, m.opacity, m.shadow) = (0., 1., 1., 0.22);
    m.tint = hsla(0., 0., 1., 1.);
    m
}

impl Glass {
    fn new() -> Self {
        Self {
            started: web_time::Instant::now(),
            lens: None,
            clean: None,
            held: Held::Nothing,
            touch: TouchHold::IDLE,
        }
    }

    /// The lens centre in a `w × h` stage: where it was put, else its wander (glass_page.rs `step`).
    fn lens_at(&self, w: f32, h: f32) -> (f32, f32) {
        let t = self.started.elapsed().as_secs_f32();
        self.lens.unwrap_or((
            w * (0.5 + 0.3 * (t * 0.31).sin()),
            h * (0.52 + 0.22 * (t * 0.47 + 1.).sin()),
        ))
    }
}

impl Render for Glass {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The host's 24 px margin on each side; the stage fills the rest.
        let view = window.viewport_size();
        let (w, h) = (
            (f32::from(view.width) - 48.).max(200.),
            (f32::from(view.height) - 48.).max(200.),
        );
        if self.lens.is_none() {
            window.request_animation_frame();
        }
        let ink = rgb(0x1b1a17);
        let m = 20f32.max(w * 0.045);
        let big = (w * 0.062).clamp(26., 64.).round();
        let top = m + big * 1.5;
        let cols = if w < 620. { 2 } else { 4 };
        let gut = 22.;
        let cw = (w - m * 2. - gut * (cols as f32 - 1.)) / cols as f32;
        let column = |c: usize| {
            let x = m + c as f32 * (cw + gut);
            let last = c == cols - 1;
            let ph = cw * 1.1;
            let y = if last { top + ph + 25. } else { top + 13. };
            let mut col = div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(cw))
                .h(px((h - m - y).max(0.)))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_size(px(9.))
                .line_height(px(12.5))
                .text_color(ink);
            for _ in 0..6 {
                col = col.child(div().child(ESSAY));
            }
            let plate = last.then(|| {
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(top + 12.))
                    .w(px(cw))
                    .h(px(ph))
                    .bg(rgb(0xb9b2a4))
            });
            [Some(col), plate]
        };
        let ruler = parallax::gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (mut i, mut x) = (0, m);
                while x <= w - m {
                    let len = match (i % 10, i % 5) {
                        (0, _) => 18.,
                        (_, 0) => 12.,
                        _ => 7.,
                    };
                    window.paint_quad(parallax::gpui::fill(
                        parallax::gpui::Bounds::new(
                            bounds.origin + parallax::gpui::point(px(x), px(top - 14.)),
                            parallax::gpui::size(px(1.), px(len)),
                        ),
                        ink,
                    ));
                    i += 1;
                    x += 8.;
                }
            },
        )
        .absolute()
        .size_full();
        // The owner's lens: radius from the stage width, its focus two radii back (glass_page.rs `lens_stage`).
        let r = (w * 0.12).clamp(62., 132.);
        let mut lens = pane();
        (
            lens.depth,
            lens.shadow,
            lens.curve,
            lens.dispersion,
            lens.bezel,
            lens.gap,
        ) = (
            LENS_DEPTH,
            0.3,
            LENS_CURVE,
            LENS_DISPERSION,
            r,
            LENS_GAP * r,
        );
        let mut clean = pane();
        (
            clean.bezel,
            clean.depth,
            clean.frost,
            clean.milk,
            clean.saturation,
        ) = (0., 10., 14., 0.2, 1.35);
        (clean.shine, clean.shadow, clean.dispersion) = (0.8, 0.18, 0.);
        // The owner's clean pane is 680/φ² by 92 on a 1040 px stage; a narrow stage keeps its shape at 0.42 of the width.
        let clean_w = 680. / std::f32::consts::GOLDEN_RATIO.powi(2);
        let kw = clean_w.min(w * 0.42);
        let kh = kw * 92. / clean_w;
        let (lx, ly) = self.lens_at(w, h);
        let (kx, ky) = self.clean.unwrap_or((m + kw / 2., h - m - kh / 2.));
        // Pointer positions are window coordinates; the stage starts 24 px in.
        let local = |p: parallax::gpui::Point<Pixels>| (f32::from(p.x) - 24., f32::from(p.y) - 24.);
        // What a press at `p` holds: the lens, the clean pane or nothing. The mouse's down and a won finger drag.
        let press = move |p: parallax::gpui::Point<Pixels>| {
            let (x, y) = local(p);
            if (x - lx).hypot(y - ly) <= r {
                Held::Lens {
                    grab: (lx - x, ly - y),
                }
            } else if (x - kx).abs() <= kw / 2. && (y - ky).abs() <= kh / 2. {
                Held::Clean {
                    grab: (kx - x, ky - y),
                }
            } else {
                Held::Nothing
            }
        };
        // Moves the held pane under `p`. The mouse's moves and the finger's.
        let follow = move |glass: &mut Self, p: parallax::gpui::Point<Pixels>| {
            let (x, y) = local(p);
            match glass.held {
                Held::Nothing => {}
                Held::Lens { grab } => glass.lens = Some((x + grab.0, y + grab.1)),
                Held::Clean { grab } => glass.clean = Some((x + grab.0, y + grab.1)),
            }
        };
        // Touch: a finger drag on a pane, won past the slop, moves it as the mouse does (so the page scrolls from
        // elsewhere). A pan, as the lens moves on both axes.
        let entity = cx.entity();
        let touch = parallax::gpui::canvas(
            |bounds, window, _| {
                window.insert_hitbox(bounds, parallax::gpui::HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                parallax::widgets::on_touch_pointer(
                    window,
                    &entity,
                    TouchDragKind::Pan,
                    |glass| &mut glass.touch,
                    move |_, event, window| {
                        hitbox.is_hovered(window)
                            && !matches!(press(event.start_position), Held::Nothing)
                    },
                    move |glass, pointer, _, cx| {
                        match pointer {
                            TouchPointer::Down(at) => {
                                glass.held = press(at);
                                if let Held::Lens { .. } = glass.held {
                                    glass.lens = Some((lx, ly));
                                }
                            }
                            TouchPointer::Move(at) => follow(glass, at),
                            TouchPointer::Up => glass.held = Held::Nothing,
                        }
                        cx.notify();
                    },
                );
            },
        )
        .absolute()
        .size_full();
        div()
            .id("site-glass")
            .relative()
            .w(px(w))
            .h(px(h))
            .overflow_hidden()
            .bg(rgb(0xece6d8))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(
                    move |glass, e: &parallax::gpui::MouseDownEvent, window, cx| {
                        // A finger has `touch` above: the mouse events of another one's tap do not end its drag.
                        if window.current_touch_id().is_some() {
                            return;
                        }
                        glass.held = press(e.position);
                        if let Held::Lens { .. } = glass.held {
                            glass.lens = Some((lx, ly));
                        }
                        cx.notify();
                    },
                ),
            )
            .on_mouse_move(cx.listener(
                move |glass, e: &parallax::gpui::MouseMoveEvent, window, cx| {
                    if window.current_touch_id().is_none()
                        && let Held::Lens { .. } | Held::Clean { .. } = glass.held
                    {
                        follow(glass, e.position);
                        cx.notify();
                    }
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|glass, _, window, _| {
                    if window.current_touch_id().is_none() {
                        glass.held = Held::Nothing;
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|glass, _, window, _| {
                    if window.current_touch_id().is_none() {
                        glass.held = Held::Nothing;
                    }
                }),
            )
            .child(touch)
            .child(
                div()
                    .absolute()
                    .left(px(m))
                    .top(px(m - big * 0.2))
                    .text_size(px(big))
                    .line_height(px(big * 1.2))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child("On looking closely"),
            )
            .child(ruler)
            .children((0..cols).flat_map(column).flatten())
            .child(
                div()
                    .absolute()
                    .left(px(kx - kw / 2.))
                    .top(px(ky - kh / 2.))
                    .w(px(kw))
                    .h(px(kh))
                    .rounded(px(kh / 2.))
                    .backdrop(clean),
            )
            .child(
                div()
                    .absolute()
                    .left(px(lx - r))
                    .top(px(ly - r))
                    .w(px(2. * r))
                    .h(px(2. * r))
                    .rounded(px(r))
                    .backdrop(lens),
            )
    }
}
