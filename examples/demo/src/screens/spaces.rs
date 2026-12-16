//! Spaces: live audio rooms. The list shows the live rooms as cards (a pinging LIVE dot, the host, the listeners'
//! faces) and the scheduled ones as rows with a reminder toggle. A room (`Route::Room`) is X's "Watch live": a 3D
//! stage on top (parallax-3d's `Viewport3d` drawing the Parallax mark, its bars bouncing to the speakers' voices; a
//! poster where a target has no native views), LIVE badge and listener count over it, a live scrubber with volume and
//! mute, the speakers with pulsing rings and level meters, and a floating toolbar of reactions that rise and fade.
//!
//! The voices are fake: a fixed oscillator per speaker (`voice`), ticked by a timer while the room is open.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, Context, Entity, FontWeight, Hsla, ImageSource, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Task, Window, div, img, point,
    prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::{
    AnimateExt as _, Chain as _, Controlled as _, ImplicitExt as _, ReduceMotion, Spring,
};
use parallax::widgets::button::elastic::Variant;
use parallax::widgets::generic;
use parallax::widgets::{
    ActiveTheme as _, AutoGrid, Avatar, AvatarGroup, AvatarSize, Button, ButtonVariant,
    FloatingToolbar, LevelBar, LevelMode, ScrollView, Space, Text,
};
use parallax_3d::{FrameTime, Next, Renderer, Status, SurfaceSize, Viewport3d, wgpu};
use parallax_inlay::InlayScrollGroup;
use parallax_inlay_controls::{Slider, SliderInlayExt as _, Switch, SwitchInlayExt as _};
use parallax_style::aliases::{LoopExt as _, PING};
use parallax_style::choreo::{KeyframesExt as _, keyframes};
use parallax_system::NativeMenuItem;
use web_time::Instant;

use crate::art::{Art, Style};
use crate::data::{self, SPACE_TIMES, SpaceId, UserId};
use crate::nav::{self, Route};
use crate::post;
use crate::state::{self, Paraphrase};
use crate::theme::Palette;

/// Cover art seeds for live rooms' cards, by space id (seeds picking the warm, magenta and violet art palettes).
const COVERS: [u64; 3] = [14, 4, 2];

pub struct Spaces {
    pub app: Entity<Paraphrase>,
    covers: Vec<Art>,
    reminders: HashSet<SpaceId>,
}

impl Spaces {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Spaces {
            app,
            covers: COVERS
                .iter()
                .map(|seed| Art::sized(Style::Mesh, *seed, 2.2, 560.))
                .collect(),
            reminders: HashSet::new(),
        }
    }

    /// A live room's card: cover art, LIVE, the title, the host, the listeners.
    fn card(&self, id: SpaceId, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let space = &store.spaces[id];
        let host = store.user(space.host);
        let app = self.app.clone();
        let faces = space
            .speakers
            .iter()
            .map(|user| Avatar::new().src(store.user(*user).avatar.image.clone()));
        let cover = self.covers[id % self.covers.len()].image.clone();
        div()
            .id(("space-card", id))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Live: {}", space.title)))
            .mx(px(16.))
            .my(px(6.))
            .relative()
            .rounded(px(16.))
            .overflow_hidden()
            .cursor_pointer()
            .child(
                img(ImageSource::from(cover))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(div().absolute().inset_0().bg(palette.scrim.opacity(0.35)))
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(live_dot(
                                ("space-ping", id),
                                palette.on_media,
                                cx.theme().motion.reduce_motion,
                            ))
                            .child(
                                Text::caption("LIVE")
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(palette.on_media),
                            )
                            .child(div().flex_1())
                            .child(
                                Text::caption(space.topic)
                                    .text_color(palette.on_media.opacity(0.8)),
                            ),
                    )
                    .child(
                        Text::body(space.title)
                            .text_size(px(20.))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .line_height(px(24.))
                            .text_color(palette.on_media),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Avatar::new()
                                    .src(host.avatar.image.clone())
                                    .size(AvatarSize::Custom(px(22.))),
                            )
                            .child(
                                Text::body(host.name)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(palette.on_media),
                            )
                            .child(pill(
                                "Host",
                                palette.on_media.opacity(0.2),
                                palette.on_media,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                AvatarGroup::new(("space-faces", id))
                                    .size(AvatarSize::Custom(px(26.)))
                                    .limit(5)
                                    .children(faces),
                            )
                            .child(
                                Text::caption(format!(
                                    "{} listening",
                                    data::count(space.listeners)
                                ))
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.on_media),
                            ),
                    ),
            )
            .on_click(move |_, window, cx| nav::push(&app, Route::Room(id), window, cx))
            .into_any_element()
    }

    /// A scheduled room's row: when, the title, the host, a reminder toggle.
    fn row(&self, id: SpaceId, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let space = &store.spaces[id];
        let host = store.user(space.host);
        let set = self.reminders.contains(&id);
        let reminder = generic::Button::new(
            ("remind", id),
            if set { "Reminder set" } else { "Remind me" },
        )
        .variant(match set {
            true => Variant::Secondary,
            false => Variant::Primary,
        })
        .on_click(cx.listener(move |spaces, _, window, cx| {
            match spaces.reminders.remove(&id) {
                true => state::toast("Reminder removed", window, cx),
                false => {
                    spaces.reminders.insert(id);
                    state::toast("We'll remind you when it starts", window, cx);
                }
            }
            cx.notify();
        }));
        div()
            .px(px(16.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(
                div()
                    .flex_none()
                    .size(px(44.))
                    .rounded(px(12.))
                    .bg(palette.raised)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("calendar-clock").size(px(22.)).color(palette.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        Text::caption(SPACE_TIMES[id % SPACE_TIMES.len()])
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.accent),
                    )
                    .child(
                        Text::body(space.title)
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    )
                    .child(Text::muted(format!("{} · with {}", space.topic, host.name)).truncate()),
            )
            .child(reminder)
            .into_any_element()
    }
}

impl Render for Spaces {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let (live, later): (Vec<_>, Vec<_>) = store
            .spaces
            .iter()
            .map(|s| (s.id, s.live))
            .partition(|(_, live)| *live);
        let cards: Vec<AnyElement> = live.iter().map(|(id, _)| self.card(*id, cx)).collect();
        let rows: Vec<AnyElement> = later.iter().map(|(id, _)| self.row(*id, cx)).collect();
        let section = |title: &'static str| {
            div().px(px(16.)).pt(px(16.)).pb(px(8.)).child(
                Text::body(title)
                    .text_size(px(20.))
                    .font_weight(FontWeight::EXTRA_BOLD),
            )
        };
        let trailing = icon("settings-2")
            .size(px(20.))
            .color(palette.text)
            .into_any_element();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Spaces",
                Some(format!("{} live now", live.len()).into()),
                Some(trailing),
                window,
                cx,
            ))
            .child(
                ScrollView::new("spaces")
                    .flex_1()
                    .child(section("Happening now"))
                    .children(cards)
                    .child(section("Coming up"))
                    .children(rows)
                    .child(div().h(px(96.))),
            )
    }
}

/// A small pill of text.
fn pill(text: &'static str, bg: Hsla, fg: Hsla) -> AnyElement {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(bg)
        .child(
            Text::caption(text)
                .font_weight(FontWeight::BOLD)
                .text_color(fg),
        )
        .into_any_element()
}

/// Tailwind's live dot: a solid dot with a ping behind it.
fn live_dot(id: (&'static str, usize), colour: Hsla, reduce: ReduceMotion) -> AnyElement {
    div()
        .relative()
        .size(px(8.))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded_full()
                .bg(colour)
                .animate(id)
                .animate_loop(&PING)
                .reduce_motion(reduce),
        )
        .child(div().relative().size(px(8.)).rounded_full().bg(colour))
        .into_any_element()
}

// The room.

/// A colour picked from the palette.
type Tint = fn(&Palette) -> Hsla;

/// A reaction in the toolbar: (icon, name, the floating copy's tint). To add one: a row.
const REACTIONS: [(&str, &str, Tint); 5] = [
    ("heart", "Love", |p| p.like),
    ("flame", "Fire", |p| p.accent),
    ("party-popper", "Celebrate", |p| p.gold),
    ("laugh", "Laugh", |p| p.gold),
    ("thumbs-up", "Agree", |p| p.repost),
];

/// How often the fake voices move.
const TICK: Duration = Duration::from_millis(90);
/// How long a reaction floats.
const FLOAT: Duration = Duration::from_millis(2200);
/// The reactions toolbar floats this far above the room's bottom edge.
const TOOLBAR_GAP: f32 = 16.;
/// The scroll content's bottom padding, so the last speakers scroll clear of the floating toolbar: the gap under it,
/// its height in the tallest look (Matter's 64 + its shadow) and a gap above it.
const TOOLBAR_CLEARANCE: f32 = TOOLBAR_GAP + 72. + TOOLBAR_GAP;

/// The room's "More" menu, the OS's own popup menu (parallax-system): (id, label, destructive, what the toast
/// says). To add one: a row.
const MORE: [(&str, &str, bool, &str); 4] = [
    (
        "share",
        "Share this Space",
        false,
        "Link to the Space copied",
    ),
    ("captions", "Show captions", false, "Captions on"),
    (
        "report",
        "Report this Space",
        true,
        "Thanks, we'll take a look",
    ),
    ("leave", "Leave quietly", false, "You left the Space"),
];

/// A speaker's voice level (0..1) at `t` seconds: a turn-taking gate (who holds the floor) times a syllable wobble,
/// each from fixed frequencies, so the room sounds the same every run.
fn voice(i: usize, t: f32) -> f32 {
    let k = i as f32;
    let turn = ((t * 0.31 + k * 1.9).sin() * 2.2 - 0.2).clamp(0., 1.);
    let syllables = 0.55 + 0.45 * ((t * (7.0 + k)).sin() * (t * (3.1 + 0.7 * k)).sin());
    (0.04 + turn * syllables).clamp(0., 1.)
}

/// The person's place in the room.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Listening,
    Requested,
}

/// One reaction on its way up.
struct Float {
    key: usize,
    reaction: usize,
    /// Sideways drift, px.
    drift: f32,
}

pub struct Room {
    pub app: Entity<Paraphrase>,
    space: SpaceId,
    /// Made on the first render (it needs the window).
    stage: Option<Entity<Viewport3d>>,
    /// The levels the stage's bars follow: three speakers and the room's mean.
    levels: Rc<Cell<[f32; 4]>>,
    started: Instant,
    seconds: f32,
    volume: f64,
    muted: bool,
    paused: bool,
    hand: Hand,
    floats: Vec<Float>,
    sent: usize,
    _tick: Task<()>,
}

impl Room {
    pub fn new(app: Entity<Paraphrase>, space: SpaceId, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let ticked = this.update(cx, |room, cx| {
                    if room.paused {
                        return;
                    }
                    room.seconds = room.started.elapsed().as_secs_f32();
                    let level = |i| voice(i, room.seconds);
                    let mean = (0..4).map(level).sum::<f32>() / 4.;
                    room.levels.set([level(0), level(1), level(2), mean]);
                    cx.notify();
                });
                if ticked.is_err() {
                    return;
                }
            }
        });
        Room {
            app,
            space,
            stage: None,
            levels: Rc::new(Cell::new([0.3, 0.3, 0.3, 0.3])),
            started: Instant::now(),
            seconds: 0.,
            volume: 70.,
            muted: false,
            paused: false,
            hand: Hand::Listening,
            floats: Vec::new(),
            sent: 0,
            _tick: tick,
        }
    }

    /// Sends reaction `reaction`: a copy floats up from the toolbar and goes after `FLOAT`.
    fn react(&mut self, reaction: usize, cx: &mut Context<Self>) {
        let key = self.sent;
        self.sent += 1;
        // A fixed zigzag of drifts, so each copy takes a different path.
        let drift = [-26., 18., -8., 30., -18., 8.][key % 6];
        self.floats.push(Float {
            key,
            reaction,
            drift,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLOAT).await;
            this.update(cx, |room, cx| {
                room.floats.retain(|f| f.key != key);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The stage: the 3D over its poster, and the badges over both (opaque: nothing blends over the 3D).
    fn stage(&mut self, height: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let ground = Hsla {
            a: 1.,
            ..palette.scrim
        };
        let stage = self.stage.get_or_insert_with(|| {
            let renderer = Mark3d {
                levels: self.levels.clone(),
                gpu: None,
                size: SurfaceSize {
                    width: 1,
                    height: 1,
                },
                srgb: false,
            };
            let stage = Viewport3d::new(renderer, window, cx);
            stage.update(cx, |stage, cx| {
                stage.set_background(ground, cx);
                stage.set_accessibility_label(
                    "The live stage: the Parallax mark moving to the voices",
                );
            });
            stage
        });
        let failed = matches!(stage.read(cx).status(), Status::Failed(_));
        let store = self.app.read(cx).store.clone();
        let space = &store.spaces[self.space.min(store.spaces.len() - 1)];
        let app = self.app.clone();
        let round = |id: &'static str, name: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .size(px(36.))
                .rounded_full()
                .bg(ground)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(icon(name).size(px(20.)).color(palette.on_media))
        };
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(height))
            .bg(ground)
            .overflow_hidden()
            // The poster: the mark in a glow, for targets without native views (X11) and while the GPU starts.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .children([2.4f32, 1.7, 1.15].map(|scale| {
                        div()
                            .absolute()
                            .size(px(height * 0.42 * scale))
                            .rounded_full()
                            .bg(palette.accent.opacity(0.07 * (2.6 - scale)))
                    }))
                    .child(img(ImageSource::from(store.mark.clone())).size(px(height * 0.36))),
            )
            .when(!failed, |s| {
                s.child(div().absolute().inset_0().child(stage.clone()))
            })
            .child(
                div()
                    .absolute()
                    .top(px(12.))
                    .left(px(12.))
                    .right(px(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        round("room-back", "arrow-left", "Back")
                            .on_click(move |_, window, cx| nav::back(&app, window, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .overflow_hidden()
                            .child(
                                div().px(px(8.)).py(px(3.)).bg(palette.accent).child(
                                    Text::caption("LIVE")
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(palette.on_accent),
                                ),
                            )
                            .child(
                                div().px(px(8.)).py(px(3.)).bg(ground).child(
                                    Text::caption(data::count(space.listeners))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(palette.on_media),
                                ),
                            ),
                    )
                    .child(
                        round("room-more", "ellipsis", "More").on_click(|event, window, cx| {
                            let items = MORE
                                .iter()
                                .map(|(id, label, destructive, _)| {
                                    let item = NativeMenuItem::new(*id, *label);
                                    match destructive {
                                        true => item.destructive(),
                                        false => item,
                                    }
                                })
                                .collect();
                            let picked =
                                parallax_system::popup_menu(window, cx, event.position(), items);
                            window
                                .spawn(cx, async move |cx| {
                                    let Ok(Some(id)) = picked.await else {
                                        return;
                                    };
                                    let said = MORE.iter().find(|row| row.0 == id.as_str());
                                    if let Some((.., text)) = said {
                                        cx.update(|window, cx| state::toast(*text, window, cx))
                                            .ok();
                                    }
                                })
                                .detach();
                        }),
                    ),
            )
            .into_any_element()
    }

    /// X's live bar: the progress line at the live edge, pause, LIVE, the time, volume and mute.
    fn scrubber(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let elapsed = 4_312 + self.seconds as u32;
        let clock = format!(
            "{}:{:02}:{:02}",
            elapsed / 3600,
            elapsed / 60 % 60,
            elapsed % 60
        );
        let volume_icon = match (self.muted, self.volume) {
            (true, _) => "volume-x",
            (false, v) if v < 40. => "volume-1",
            (false, _) => "volume-2",
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div().relative().h(px(3.)).bg(palette.accent).child(
                    div()
                        .absolute()
                        .right(px(0.))
                        .top(px(-4.5))
                        .size(px(12.))
                        .rounded_full()
                        .bg(palette.accent),
                ),
            )
            .child(
                div()
                    .px(px(12.))
                    .h(px(52.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(palette.hairline)
                    .child(
                        div()
                            .id("room-pause")
                            .role(Role::Button)
                            .aria_label(if self.paused { "Play" } else { "Pause" })
                            .cursor_pointer()
                            .child(
                                icon(if self.paused { "play" } else { "pause" })
                                    .size(px(22.))
                                    .color(palette.text),
                            )
                            .on_click(cx.listener(|room, _, _, cx| {
                                room.paused = !room.paused;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(palette.accent)
                            .child(
                                Text::caption("Live")
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(palette.on_accent),
                            ),
                    )
                    .child(Text::caption(clock).tabular())
                    .child(div().flex_1())
                    .child(icon(volume_icon).size(px(20.)).color(palette.muted))
                    .child(
                        super::control(
                            "room-mute",
                            "Mute",
                            palette.ground,
                            Switch::new(self.muted).tint_color(palette.accent),
                        )
                        .on_toggled(cx.listener(
                            |room, muted, window, cx| {
                                room.muted = *muted;
                                cx.notify();
                                state::toast(
                                    if *muted { "Room muted" } else { "Sound on" },
                                    window,
                                    cx,
                                );
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    /// A speaker: the avatar in a ring that swells with their voice, name, role, a level meter.
    fn speaker(
        &self,
        at: usize,
        user: UserId,
        host: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let person = store.user(user);
        let level = match self.paused {
            true => 0.,
            false => voice(at, self.seconds),
        };
        // The app's reduce-motion setting (Settings) over the OS's: the ring jumps to each level.
        let ring = match cx.theme().motion.reduce_motion.resolve(cx.reduce_motion()) {
            true => level,
            false => window.animated(("ring", at), level, Spring::SNAPPY, cx),
        };
        let app = self.app.clone();
        div()
            .id(("speaker", at))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .py(px(8.))
            .cursor_pointer()
            .child(
                div()
                    .size(px(72.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .size(px(58. + 16. * ring))
                            .rounded_full()
                            .bg(palette.accent.opacity(0.06 + 0.3 * ring)),
                    )
                    .child(
                        div()
                            .rounded_full()
                            .border_2()
                            .border_color(match ring > 0.25 {
                                true => palette.accent,
                                false => palette.ground,
                            })
                            .child(
                                Avatar::new()
                                    .src(person.avatar.image.clone())
                                    .size(AvatarSize::Custom(px(56.))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .max_w(px(104.))
                    .child(
                        Text::body(person.name)
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    )
                    .children(post::badge(person.badge, cx)),
            )
            .child(Text::caption(if host { "Host" } else { "Speaker" }))
            .child(
                div().w(px(64.)).child(
                    LevelBar::new(("meter", at))
                        .mode(LevelMode::Discrete)
                        .range(0., 6.)
                        .value(level * 6.)
                        .accessibility_label(format!("{} voice level", person.name)),
                ),
            )
            .on_click(move |_, window, cx| nav::push(&app, Route::Profile(user), window, cx))
            .into_any_element()
    }
}

impl Render for Room {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let space = &store.spaces[self.space.min(store.spaces.len() - 1)];
        let compact = nav::compact(window);
        let viewport = window.viewport_size();
        // The stage keeps most of the window for the room: a phone's width, at most 380 beside a side bar.
        let height = match compact {
            true => f32::from(viewport.width) * 0.8,
            false => 380.,
        }
        .min(f32::from(viewport.height) * 0.38);
        // The host first, then each speaker once.
        let mut people = vec![space.host];
        for user in &space.speakers {
            if !people.contains(user) {
                people.push(*user);
            }
        }
        let speakers: Vec<AnyElement> = people
            .iter()
            .enumerate()
            .map(|(at, user)| self.speaker(at, *user, at == 0, window, cx))
            .collect();
        let host = store.user(space.host);
        let listeners = (0..8).map(|i| {
            let user = (space.host * 7 + i * 5 + 3) % store.users.len();
            Avatar::new().src(store.user(user).avatar.image.clone())
        });
        let request = generic::Button::new(
            "request",
            match self.hand {
                Hand::Listening => "Request to speak",
                Hand::Requested => "Requested",
            },
        )
        .variant(match self.hand {
            Hand::Listening => Variant::Primary,
            Hand::Requested => Variant::Secondary,
        })
        .on_click(cx.listener(|room, _, window, cx| {
            room.hand = match room.hand {
                Hand::Listening => {
                    state::toast("The host will see your request", window, cx);
                    Hand::Requested
                }
                Hand::Requested => Hand::Listening,
            };
            cx.notify();
        }));
        let reactions = REACTIONS
            .iter()
            .enumerate()
            .map(|(i, (name, label, _))| {
                Button::new(("react", i))
                    .variant(ButtonVariant::Ghost)
                    .accessibility_label(*label)
                    .child(icon(*name).size(px(22.)))
                    .on_click(cx.listener(move |room, _, _, cx| room.react(i, cx)))
            })
            .collect::<Vec<_>>();
        let reduce = cx.theme().motion.reduce_motion;
        let floats = self
            .floats
            .iter()
            .map(|f| {
                let (name, _, tint) = REACTIONS[f.reaction % REACTIONS.len()];
                let colour = tint(&palette);
                div()
                    .absolute()
                    .bottom(px(0.))
                    .right(px(40.))
                    .size(px(40.))
                    .rounded_full()
                    .bg(colour.opacity(0.15))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(name).size(px(26.)).stroke(2.4).color(colour))
                    .animate(("float", f.key))
                    .move_keyframes(keyframes([
                        (0., point(px(0.), px(0.))),
                        (0.35, point(px(f.drift), px(-90.))),
                        (1., point(px(-f.drift * 0.5), px(-260.))),
                    ]))
                    .fade_keyframes(keyframes([(0., 0.), (0.1, 1.), (0.65, 1.), (1., 0.)]))
                    .scale_keyframes(keyframes([(0., 0.4), (0.15, 1.25), (0.3, 1.), (1., 0.8)]))
                    .duration(FLOAT)
                    // Reduced, it rests at its end: faded out, so nothing flies.
                    .reduce_motion(reduce)
            })
            .collect::<Vec<_>>();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(self.stage(height, window, cx))
            .child(self.scrubber(cx))
            .child(InlayScrollGroup::new(
                "room-page",
                ScrollView::new("room").flex_1().child(
                    div()
                        .p(px(16.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(
                            Text::body(space.title)
                                .text_size(px(22.))
                                .line_height(px(27.))
                                .font_weight(FontWeight::EXTRA_BOLD),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Avatar::new()
                                        .src(host.avatar.image.clone())
                                        .size(AvatarSize::Custom(px(24.))),
                                )
                                .child(Text::body(host.name).font_weight(FontWeight::BOLD))
                                .children(post::badge(host.badge, cx))
                                .child(
                                    Text::muted(format!("@{} · {}", host.handle, space.topic))
                                        .truncate(),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            AvatarGroup::new("listeners")
                                                .size(AvatarSize::Custom(px(28.)))
                                                .limit(4)
                                                .children(listeners),
                                        )
                                        .child(
                                            Text::muted(format!(
                                                "{} listening",
                                                data::count(space.listeners)
                                            ))
                                            .truncate(),
                                        ),
                                ),
                        )
                        .child(
                            div().flex().items_end().gap(px(16.)).child(request).child(
                                div().flex_1().min_w_0().child(
                                    super::control(
                                        "room-volume",
                                        "Volume",
                                        palette.ground,
                                        Slider::new(if self.muted { 0. } else { self.volume })
                                            .max_value(100.)
                                            .tint_color(palette.accent),
                                    )
                                    .on_value_changed(cx.listener(|room, volume, _, cx| {
                                        room.volume = *volume;
                                        room.muted = false;
                                        cx.notify();
                                    }))
                                    .w_full(),
                                ),
                            ),
                        )
                        .child(div().h(px(1.)).bg(palette.hairline))
                        .child(
                            Text::body("Speakers")
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_size(px(17.)),
                        )
                        .child(
                            AutoGrid::min_col("speakers", px(104.))
                                .gap(Space::Tight)
                                .children(speakers),
                        )
                        // Room under the floating toolbar, so the last speakers can scroll above it.
                        .pb(px(TOOLBAR_CLEARANCE)),
                ),
            ))
            .child(
                div()
                    .absolute()
                    .bottom(px(TOOLBAR_GAP))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        FloatingToolbar::new("reactions")
                            .accessibility_label("Reactions")
                            .buttons(reactions)
                            .fab(
                                Button::new("share-space")
                                    .variant(ButtonVariant::Primary)
                                    .accessibility_label("Share this Space")
                                    .child(icon("share").size(px(22.)).color(palette.on_accent))
                                    .on_click(|_, window, cx| {
                                        state::toast("Link to the Space copied", window, cx)
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(96.))
                    .right(px(0.))
                    .w(px(120.))
                    .h(px(0.))
                    .children(floats),
            )
    }
}

// The 3D stage.

/// The stage's renderer: stage.wgsl's ray-marched mark, fed the voice levels each frame.
struct Mark3d {
    levels: Rc<Cell<[f32; 4]>>,
    gpu: Option<MarkGpu>,
    size: SurfaceSize,
    srgb: bool,
}

struct MarkGpu {
    queue: wgpu::Queue,
    device: wgpu::Device,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

/// The uniform block's size: three vec4s (stage.wgsl's `Stage`).
const UNIFORMS: u64 = 48;

impl Renderer for Mark3d {
    fn init(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stage uniforms"),
            size: UNIFORMS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORMS),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stage"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stage"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("stage.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stage"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.srgb = format.has_srgb_suffix();
        self.gpu = Some(MarkGpu {
            queue: queue.clone(),
            device: device.clone(),
            uniforms,
            bind_group,
            pipeline,
        });
    }

    fn resize(&mut self, size: SurfaceSize) {
        self.size = size;
    }

    fn render(&mut self, view: &wgpu::TextureView, time: FrameTime) -> Next {
        let Some(gpu) = &self.gpu else {
            return Next::Frame;
        };
        let levels = self.levels.get();
        // Tube (#FF4A1C) in linear light.
        let accent = [1.0, 0.0685, 0.0116, 1.0];
        let block: [f32; 12] = [
            self.size.width as f32,
            self.size.height as f32,
            time.elapsed.as_secs_f32(),
            if self.srgb { 1. } else { 0. },
            levels[0],
            levels[1],
            levels[2],
            levels[3],
            accent[0],
            accent[1],
            accent[2],
            accent[3],
        ];
        let bytes: Vec<u8> = block.iter().flat_map(|v| v.to_le_bytes()).collect();
        gpu.queue.write_buffer(&gpu.uniforms, 0, &bytes);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("stage"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stage"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&gpu.pipeline);
            pass.set_bind_group(0, &gpu.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
        Next::Frame
    }
}
