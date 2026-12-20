//! Video posts: `parallax-inlay-video`'s picture of the OS's own player, under GPUI's overlays (remaining time or LIVE,
//! mute, progress). Where there is no player, or it fails, the poster stays with a play glyph.
//!
//! Like X's feed: a video plays muted when at least half of it shows, pauses when it doesn't, and one plays at a time
//! ([`Stage`]); tap opens the media viewer, which goes on with the same player. With data saver on (Settings) the feed
//! never plays (poster only) and the viewer takes the lowest rung.
//!
//! The files are `assets/video/` (made by tools/encode-video.sh), shipped by `app.assets` (docs/cli-assets.md);
//! `parallax_inlay::bundled_asset_address` says where they are at run time.
//!
//! [`player`] is the feed's tile. [`viewer`] fills its parent with the clip at 4:5, playing with sound whatever shows;
//! tap pauses and plays.

mod ladder;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use parallax::gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, EntityId, FontWeight,
    Hsla, Image, ImageFormat, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderOnce, StatefulInteractiveElement as _, Styled as _, StyledImage as _, WeakEntity,
    Window, canvas, div, img, prelude::FluentBuilder as _, px, relative, rgb,
};
use parallax::icons::icon;
use parallax::widgets::{Root, Text};
use parallax_inlay::{Inlay, NativeObject, bundled_asset_address};
use parallax_inlay_video as iv;
use web_time::Instant;

use crate::art::Picture;
use crate::data::{Clip, PostId};
use crate::nav::{self, Route};
use crate::state::Paraphrase;
use crate::theme::Palette;

/// The poster frame (an SDR AVIF; GPUI's decoder finds AVIF by its bytes, whatever `ImageFormat` says).
const POSTER: &[u8] = include_bytes!("../../assets/video/poster.avif");
/// The poster's BlurHash: its average colour fills the tile until the poster decodes.
const POSTER_BLURHASH: &str = include_str!("../../assets/video/poster.blurhash");

/// The clip's poster frame as a picture (decoded by GPUI when first drawn).
pub fn poster() -> Picture {
    Picture::upload(
        Arc::new(Image::from_bytes(ImageFormat::PNG, POSTER.to_vec())),
        4. / 5.,
    )
}

/// A clip's player. Every tile of the clip holds the same one, so the viewer goes on where the feed was; it goes with
/// the last of them.
struct Reel {
    player: NativeObject<iv::VideoPlayer>,
    /// Seconds into the clip.
    at: f32,
}

/// The tile a video plays in, as of its last frame.
#[derive(Clone, Copy)]
struct Act {
    tile: EntityId,
    reel: EntityId,
    drawn: Instant,
}

/// Longer than the slowest [`ModeRow::tick`], each of which redraws the playing tile: one not drawn for this long is on
/// a page that another covers.
const GONE: Duration = Duration::from_millis(1500);

/// Which video plays: X plays one at a time. Shared by every clip of the store (data.rs makes one), so it lives as
/// long as the world. A reel that isn't on it stops at its next tick.
#[derive(Clone, Default)]
pub struct Stage {
    on: Rc<Cell<Option<Act>>>,
    reels: Rc<RefCell<HashMap<PostId, WeakEntity<Reel>>>>,
}

impl Stage {
    /// The clip's player: the one another tile has, or a new one. `None` (and a log line) where the target has none.
    fn reel(
        &self,
        clip: &Clip,
        want: ladder::Want,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<Reel>> {
        let shared = self
            .reels
            .borrow()
            .get(&clip.post)
            .and_then(WeakEntity::upgrade);
        if shared.is_some() {
            return shared;
        }
        let source = bundled_asset_address(&want.rung()?.file());
        let player = NativeObject::new(iv::VideoPlayer::new(source).looping(true), window, cx)
            .inspect_err(|error| log::warn!("paraphrase: video: {error}"))
            .ok()?;
        let reel = cx.new(|_| Reel {
            player: player.clone(),
            at: 0.,
        });
        self.reels.borrow_mut().insert(clip.post, reel.downgrade());
        let (stage, me) = (self.clone(), reel.downgrade());
        player.on_event(move |event, cx| stage.hear(&me, event, cx));
        Some(reel)
    }

    fn hear(&self, reel: &WeakEntity<Reel>, event: &iv::VideoPlayerEvent, cx: &mut App) {
        let id = reel.entity_id();
        let heard = reel.update(cx, |reel, cx| {
            match event {
                iv::VideoPlayerEvent::PlaybackTimeUpdated(time) => {
                    reel.at = time.position_seconds as f32;
                    let on = self.on.get().filter(|act| act.reel == id);
                    if on.is_none_or(|act| act.drawn.elapsed() > GONE) {
                        // Off the stage too, so its tile comes back on when its page does.
                        if on.is_some() {
                            self.on.set(None);
                        }
                        reel.player
                            .update_props(cx, |player| player.playing = false);
                    }
                }
                iv::VideoPlayerEvent::PlaybackFailed(why) => {
                    log::warn!("paraphrase: video: {why}");
                    reel.player
                        .update_props(cx, |player| player.playing = false);
                }
                _ => {}
            }
            cx.notify();
        });
        // The last tile went, and its player with it.
        heard.ok();
    }
}

/// Where a player sits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Feed,
    Viewer,
}

struct ModeRow {
    /// Starts muted (the feed, as X) or with sound (the viewer).
    muted: bool,
    /// How often the player says its position, which redraws the overlays.
    tick: Duration,
    /// The share of the tile that must show for it to play.
    show: f32,
    /// It takes the stage from whoever holds it.
    takes: bool,
}

/// Per mode. To add a mode: a variant and its row.
const fn row(mode: Mode) -> ModeRow {
    match mode {
        Mode::Feed => ModeRow {
            muted: true,
            tick: Duration::from_millis(1000),
            show: 0.5,
            takes: false,
        },
        Mode::Viewer => ModeRow {
            muted: false,
            tick: Duration::from_millis(100),
            show: 0.,
            takes: true,
        },
    }
}

/// The widest a post gets, in logical px: the rung is picked for it.
const WIDEST: f32 = 600.;

/// A video post's player filling its parent (the feed's media tile); `id` keys it.
pub fn player(id: impl Into<ElementId>, clip: &Clip) -> AnyElement {
    Video {
        id: id.into(),
        clip: clip.clone(),
        mode: Mode::Feed,
    }
    .into_any_element()
}

/// The media viewer's player: the clip at 4:5 filling its parent's height or width, with sound, playing whatever
/// shows (it takes the stage from the feed); tap pauses and plays.
pub fn viewer(id: impl Into<ElementId>, clip: &Clip) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .max_w_full()
                .max_h_full()
                .h_full()
                .aspect_ratio(4. / 5.)
                .child(Video {
                    id: id.into(),
                    clip: clip.clone(),
                    mode: Mode::Viewer,
                }),
        )
        .into_any_element()
}

#[derive(IntoElement)]
struct Video {
    id: ElementId,
    clip: Clip,
    mode: Mode,
}

/// A clip on screen.
struct Tile {
    stage: Stage,
    mode: Mode,
    /// `None`: no player on this target, or data saver keeps the feed still.
    reel: Option<Entity<Reel>>,
    muted: bool,
}

impl Tile {
    fn new(clip: &Clip, mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saver = app(window, cx).is_some_and(|app| app.read(cx).prefs.data_saver);
        let want = ladder::Want {
            width: window.viewport_size().width.as_f32().min(WIDEST) * window.scale_factor(),
            lowest: saver,
        };
        let reel = match (mode, saver) {
            (Mode::Feed, true) => None,
            (Mode::Feed, false) | (Mode::Viewer, _) => clip.stage.reel(clip, want, window, cx),
        };
        if let Some(reel) = &reel {
            cx.observe(reel, |_, _, cx| cx.notify()).detach();
        }
        let me = cx.entity_id();
        cx.on_release(move |tile, cx| {
            if tile.stage.on.get().is_some_and(|act| act.tile == me) {
                tile.stage.on.set(None);
                // The feed's tile of the same clip takes the player over before its next tick stops it.
                cx.refresh_windows();
            }
        })
        .detach();
        Tile {
            stage: clip.stage.clone(),
            mode,
            reel,
            muted: row(mode).muted,
        }
    }

    /// A frame showed `share` (0 to 1) of the tile: it plays or pauses by the mode's rule and the stage. Only coming on
    /// and leaving say so to the player: one the person or the OS paused on the stage stays paused.
    fn seen(&self, share: f32, cx: &mut Context<Self>) {
        let Some(reel) = &self.reel else { return };
        let (row, on) = (row(self.mode), &self.stage.on);
        let act = Act {
            tile: cx.entity_id(),
            reel: reel.entity_id(),
            drawn: Instant::now(),
        };
        let mine = on.get().is_some_and(|on| on.tile == act.tile);
        let free = row.takes || on.get().is_none_or(|on| on.drawn.elapsed() > GONE);
        let muted = self.muted;
        let playing = match (share >= row.show, mine) {
            (true, true) => return on.set(Some(act)),
            (true, false) if free => true,
            (false, true) => false,
            (_, false) => return,
        };
        on.set(playing.then_some(act));
        let player = reel.read(cx).player.clone();
        player.update_props(cx, |player| {
            player.playing = playing;
            player.muted = muted;
            player.seconds_between_time_updates = row.tick.as_secs_f64();
        });
        // This is prepaint, where a notify is lost (the window is mid-draw): the glyph follows in the next frame.
        cx.defer(move |cx| cx.notify(act.tile));
    }
}

/// The app state, through the window's root: the player is drawn deep inside posts that don't carry it.
fn app(window: &Window, cx: &App) -> Option<parallax::gpui::Entity<Paraphrase>> {
    let root = window.root::<Root>().flatten()?;
    let frame = root
        .read(cx)
        .view()
        .clone()
        .downcast::<crate::Frame>()
        .ok()?;
    Some(frame.read(cx).app.clone())
}

/// The BlurHash's DC term: the picture's average colour (woltapp/blurhash's encoding of it, 4 base-83 digits after
/// the size and maximum).
fn average_colour(hash: &str) -> Hsla {
    const DIGITS: &str =
        "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";
    let value = hash
        .get(2..6)
        .unwrap_or("0000")
        .chars()
        .fold(0u32, |n, c| n * 83 + DIGITS.find(c).unwrap_or(0) as u32);
    rgb(value).into()
}

fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl RenderOnce for Video {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (clip, mode) = (self.clip.clone(), self.mode);
        let tile = window.use_keyed_state(self.id.clone(), cx, move |window, cx| {
            Tile::new(&clip, mode, window, cx)
        });
        let muted = tile.read(cx).muted;
        let reel = tile.read(cx).reel.as_ref().map(|reel| reel.read(cx));
        let player = reel.map(|reel| reel.player.clone());
        let playing = player.as_ref().is_some_and(|player| player.props().playing);
        let at = reel.map_or(0., |reel| reel.at);
        let seconds = self.clip.seconds;
        let left = seconds.saturating_sub(at as u32);
        let chip = |child: AnyElement| {
            div()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(palette.scrim)
                .child(child)
        };
        let corner_label = match self.clip.live {
            true => div()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(palette.like)
                .child(
                    Text::caption("LIVE")
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                )
                .into_any_element(),
            false => chip(
                Text::caption(clock(left))
                    .text_color(palette.on_media)
                    .into_any_element(),
            )
            .into_any_element(),
        };
        let poster = img(self.clip.poster.image.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_loading({
                let fill = average_colour(POSTER_BLURHASH);
                move || div().size_full().bg(fill).into_any_element()
            });
        let picture = match player.clone() {
            Some(player) => {
                let id = (self.id.clone(), "picture");
                Inlay::new(id, iv::VideoView::new(player).fit(iv::VideoFit::Cover))
                    .size_full()
                    .background_color(rgb(0x000000))
                    .placeholder(poster)
                    .into_any_element()
            }
            None => poster.into_any_element(),
        };
        let glyph = (!playing).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(56.))
                        .rounded_full()
                        .bg(palette.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("play").size(px(26.)).color(palette.on_accent)),
                )
        });
        let post = self.clip.post;
        let (tapped, played) = (player.clone(), player.is_some());
        let seen = tile.clone();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .child(picture)
            // Over a native view this blocks the mouse, so GPUI gets the tap on every target (macOS and the web give
            // an uncovered view its own pointer); scrolling still reaches the feed.
            .child(
                div()
                    .id(self.id.clone())
                    .absolute()
                    .inset_0()
                    .block_mouse_except_scroll()
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        match mode {
                            Mode::Feed => {
                                if let Some(app) = app(window, cx) {
                                    nav::push(&app, Route::Media { post, index: 0 }, window, cx);
                                }
                            }
                            Mode::Viewer => {
                                if let Some(player) = &tapped {
                                    player.update_props(cx, |player| {
                                        player.playing = !player.playing
                                    });
                                    window.refresh();
                                }
                            }
                        }
                    })
                    .children(glyph)
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .bottom(px(10.))
                            .child(corner_label),
                    )
                    .children(player.map(|player| {
                        let tile = tile.clone();
                        div()
                            .id("mute")
                            .absolute()
                            .right(px(10.))
                            .bottom(px(10.))
                            .size(px(28.))
                            .rounded_full()
                            .bg(palette.scrim)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                icon(if muted { "volume-x" } else { "volume-2" })
                                    .size(px(16.))
                                    .color(palette.on_media),
                            )
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                player.update_props(cx, |player| player.muted = !muted);
                                tile.update(cx, |tile, cx| {
                                    tile.muted = !muted;
                                    cx.notify();
                                });
                            })
                    }))
                    .when(played && !self.clip.live, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .h(px(2.))
                                .bg(palette.scrim)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative((at / seconds.max(1) as f32).min(1.)))
                                        .bg(palette.accent),
                                ),
                        )
                    }),
            )
            // How much of the tile shows this frame (its clip by every scroll container and the window).
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let shown = bounds.intersect(&window.content_mask().bounds);
                        let area = |b: Bounds<Pixels>| {
                            (b.size.width.as_f32() * b.size.height.as_f32()).max(0.)
                        };
                        let share = area(shown) / area(bounds).max(1.);
                        seen.update(cx, |tile, cx| tile.seen(share, cx));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }
}
