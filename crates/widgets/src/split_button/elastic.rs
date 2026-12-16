// Written for Parallax from the elastic button group ([`crate::button_group::elastic`]) and the owner's baseline: a
// main action joined to a menu button by the group's 2 px gap, the group's corner rule and press, the elastic button's
// sizes; the chevron lives in one fixed icon slot and turns half a turn about its centre when the menu opens (an icon
// morphing on one skeleton, the slot and the button never changing size); the menu button takes the on role while its
// menu is open. The menu itself is the app's (the overlay widgets); this widget holds whether it is open. Keys follow
// the WAI-ARIA menu button: arrows move the ring between the two buttons, Down opens, Escape closes, Space and Enter
// act on the focused one.

//! The elastic split button: a main action and its menu button. Its motion is a pure model ([`SplitModel`])
//! advanced by an explicit clock, so a harness can replay recorded input at any time, and its geometry is a pure
//! function ([`split_parts`]) of that model, in the device pixels it is drawn on.

use crate::i18n::{Text, text};
use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Window, canvas, div, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::button_group::elastic::{
    GroupMetrics, GroupTuning, corners, matches_button, ring_corners,
};
use crate::choice_kit::{
    ChoiceBase, ChoiceState, Motion, hitbox, logical, paint_corners, paint_icon,
    paint_ring_corners, paint_text, rows, shape, wire,
};
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, rect, spring_for,
};
use crate::switch::elastic::{Paints, mix};

/// The main action's index in the model's arrays.
pub const MAIN: usize = 0;
/// The menu button's index in the model's arrays.
pub const MENU: usize = 1;

/// Sizes, logical px: the button group's, plus the menu button's icon slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitMetrics {
    /// The group's sizes (height, radii, padding, gap, label, ring).
    pub group: GroupMetrics,
    /// The icon slot: the elastic button's (20).
    pub icon: f32,
    /// The chevron's stroke: the elastic button's (2).
    pub stroke: f32,
    /// The menu button's width: T = 44 (a square target).
    pub menu_w: f32,
}

impl SplitMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let group = GroupMetrics::derive(b);
        Self {
            group,
            icon: group.button.icon,
            stroke: group.button.stroke,
            menu_w: b.target,
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ChoiceBase::DEFAULT);
}

impl Default for SplitMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers: the group's, plus the chevron's turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitTuning {
    /// The group's fills, ring and pulse.
    pub group: GroupTuning,
    /// The chevron's half turn: (ω², 2ζω), the settle's.
    pub turn: (f32, f32),
}

impl SplitTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &SplitMetrics) -> Self {
        let b = m.group.base;
        Self {
            group: GroupTuning::derive(&m.group),
            turn: spring_for(b.settle_zeta, b.settle_time),
        }
    }

    /// The calmer feel: derived from [`SplitMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SplitMetrics::DESIGN)
    }
}

impl Default for SplitTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic split button's defaults in the theme (`theme.parts.elastic_split_button`); an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSplitTokens {
    /// Sizes.
    pub metrics: SplitMetrics,
    /// The feel.
    pub tuning: SplitTuning,
}

/// The split button's geometry table.
pub fn geometry(m: &SplitMetrics, t: &SplitTuning) -> Vec<Rule> {
    let g = &m.group;
    let b = &g.base;
    let mut table = matches_button(g, "main", Some("main-label"));
    table.extend(rows! {
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Both buttons are full-height targets.", Spec, M::None;
        "main", "label centred on main", 0., "label_cy − main_cy = 0", "One centre line.", Always, M::Distance(("main", Side::CentreY), ("main-label", Side::CentreY));
        "menu", "menu width", m.menu_w, "w = T", "A square target of the button's height.", Always, M::Width("menu");
        "menu", "menu height", g.height, "h = T", "As the main button.", Always, M::Height("menu");
        "menu", "gap to main", g.gap, "u = 2", "The button group's 2 px strip of the page, no divider (owner's Avoid #6).", Always, M::Distance(("main", Side::Right), ("menu", Side::Left));
        "icon", "icon slot", m.icon, "even(15 · 4/3) = 20", "The elastic button's icon box. One fixed slot: the chevron turns inside it, so neither the slot nor the button changes size with the menu's state.", Always, M::Width("chevron");
        "icon", "icon slot centre x", 0., "slot_cx − menu_cx = 0", "The slot's centre is constant across phases (owner's pattern, the Button).", Always, M::Distance(("menu", Side::CentreX), ("chevron", Side::CentreX));
        "icon", "icon slot centre y", 0., "slot_cy − menu_cy = 0", "As x.", Always, M::Distance(("menu", Side::CentreY), ("chevron", Side::CentreY));
        "icon", "chevron turn", t.turn.0, "parallax-icons chevron-down to chevron-up morph pair, k = ω²", "Morph on one skeleton: down becomes up as the menu opens, on the settle spring; an interruption retargets from the current value (owner's morph icons). The icon is drawn in the button's 20 px slot, stroke 2.", Spec, M::None;
        "ring", "focus ring offset", g.ring(), "button_top − ring_top = gap + width = 2u + u", "The switch's and the button's ring. Keyboard focus only (WCAG 2.4.7). It slides between the two buttons.", Always, M::Distance(("ring", Side::Top), ("main", Side::Top));
        "ring", "focus ring height", g.height + 2. * g.ring(), "T + 2·(gap + width)", "Concentric with the button.", Always, M::Height("ring");
        "colour", "contrast", b.contrast, "off: secondary; on: primary; label and chevron: the higher of background/foreground on each", "WCAG 1.4.3 4.5:1 for the label, 1.4.11 3:1 for the chevron and each fill against the page. Avoid #7: open by colour role, never opacity.", Spec, M::None;
        "motion", "morph, never teleport", 0., "fills, chevron and ring are springs", "Owner's baseline: opening the menu turns the chevron and moves the menu button's colour; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "settle spring", t.group.settle.0, "k = ω², ζ = 1, t = 0.3 s", "Encouraged #13 (no bounce); Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "press preview", t.group.preview, "1/φ³ toward the other role", "The button group's: the press answers before the release (no 0.97 scale: the buttons share edges on whole pixels).", Spec, M::None;
        "motion", "action pulse", t.group.pulse, "1/φ² peak, ζ = 1", "Encouraged #8: the main action confirms with a pulse of its fill.", Spec, M::None;
    });
    table
}

/// What the split button holds, emitted on every change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    /// Whether the menu is open (the app shows it).
    pub open: bool,
    /// How many times the main action has fired.
    pub activations: u32,
}

/// Whether the pointer is down, and on which button ([`MAIN`] or [`MENU`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this button.
    Held(usize),
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitInput {
    /// A pointer went down on this button.
    Press(usize),
    /// It let go over this button: activates it when it is the one pressed.
    Release(usize),
    /// It let go outside both.
    Cancel,
    /// Keys or the screen reader activate this button.
    Activate(usize),
    /// Keys move the ring to this button.
    Focus(usize),
    /// The app opens or closes the menu (it closed itself, or a key opened it).
    Open(bool),
}

/// The split button's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitModel {
    /// The feel.
    pub tuning: SplitTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// What it holds.
    pub value: Split,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// The button the keyboard is on.
    pub cursor: usize,
    /// Each button's fill, 0 off role to 1 on role.
    pub fill: [SpringState; 2],
    /// The chevron's turn, in half turns (0 down, 1 up).
    pub turn: SpringState,
    /// The ring's position, in buttons from the main one.
    pub ring: SpringState,
}

impl SplitModel {
    /// At rest, the menu closed or open, at time `t`.
    pub fn new(open: bool, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let o = f32::from(u8::from(open));
        Self {
            tuning: SplitTuning::calm(),
            time: t,
            value: Split {
                open,
                activations: 0,
            },
            hold: Hold::Free,
            cursor: MAIN,
            fill: [at(0.), at(o)],
            turn: at(o),
            ring: at(0.),
        }
    }

    /// Where button `i`'s fill is headed: the menu button takes the on role while open; a press moves a fill
    /// `preview` toward the other role.
    fn target(&self, i: usize) -> f32 {
        let base = f32::from(u8::from(i == MENU && self.value.open));
        let held = f32::from(u8::from(self.hold == Hold::Held(i)));
        base + (1. - 2. * base) * held * self.tuning.group.preview
    }
}

impl Motion for SplitModel {
    type Input = SplitInput;
    type Value = Split;
    type Tuning = SplitTuning;

    fn value(&self) -> Split {
        self.value
    }

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        for i in [MAIN, MENU] {
            let to = self.target(i);
            let k = if to > self.fill[i].x {
                t.group.settle
            } else {
                t.group.settle_exit
            };
            spring_step(&mut self.fill[i], to, k.0, k.1, dt);
        }
        let turn = f32::from(u8::from(self.value.open));
        spring_step(&mut self.turn, turn, t.turn.0, t.turn.1, dt);
        spring_step(
            &mut self.ring,
            self.cursor as f32,
            t.group.ring.0,
            t.group.ring.1,
            dt,
        );
    }

    fn apply_now(&mut self, input: SplitInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        let activate = |m: &mut Self, i: usize| {
            m.cursor = i;
            match i {
                MAIN => {
                    m.fill[MAIN].v += m.tuning.group.pulse_kick;
                    m.value.activations += 1;
                }
                _ => m.value.open = !m.value.open,
            }
        };
        match (self.hold, input) {
            (Hold::Free, SplitInput::Press(i)) if i <= MENU => {
                self.hold = Hold::Held(i);
                self.cursor = i;
            }
            (Hold::Held(held), SplitInput::Release(i)) => {
                self.hold = Hold::Free;
                if held == i {
                    activate(self, i);
                }
            }
            (Hold::Held(_), SplitInput::Cancel) => self.hold = Hold::Free,
            (_, SplitInput::Activate(i)) if i <= MENU => {
                self.hold = Hold::Free;
                activate(self, i);
            }
            (_, SplitInput::Focus(i)) if i <= MENU => self.cursor = i,
            (_, SplitInput::Open(open)) => self.value.open = open,
            (Hold::Free, SplitInput::Press(_) | SplitInput::Release(_) | SplitInput::Cancel)
            | (Hold::Held(_), SplitInput::Press(_))
            | (_, SplitInput::Activate(_) | SplitInput::Focus(_)) => {}
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        self.hold != Hold::Free
            || !(rest(&self.fill[MAIN], self.target(MAIN))
                && rest(&self.fill[MENU], self.target(MENU))
                && rest(&self.turn, f32::from(u8::from(self.value.open)))
                && rest(&self.ring, self.cursor as f32))
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: SplitTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<SplitInput> {
        // Key → move the ring, open or close the menu, or act on the focused button (WAI-ARIA menu button).
        match (key, self.value.open) {
            ("right" | "left", _) => Some(SplitInput::Focus(1 - self.cursor)),
            ("down", false) => Some(SplitInput::Open(true)),
            ("escape", true) => Some(SplitInput::Open(false)),
            ("space" | "enter", _) => Some(SplitInput::Activate(self.cursor)),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        Some(self.value.open)
    }
}

/// What [`split_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The box's top-left, logical px; the buttons are centred in it.
    pub origin: Point<Pixels>,
    /// The box's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// The main label's width in logical px.
    pub label_width: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: SplitMetrics,
}

/// The split button's parts, in drawing order, device px: every size even about one whole-pixel centre line and
/// every edge whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn split_parts(model: &SplitModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let (m, g) = (frame.metrics, frame.metrics.group);
    let cy = dev(f32::from(frame.origin.y) * s) + dev(g.height * s / 2.) + dev(g.ring() * s);
    let (bh, row, ring) = (even(g.height * s), even(g.label_row * s), dev(g.ring() * s));
    let (lw, gap, icon) = (dev(frame.label_width * s), dev(g.gap * s), even(m.icon * s));
    let main_w = even(lw + 2. * dev(g.pad * s)).max(even(g.height * s));
    let menu_w = even(m.menu_w * s);
    let left =
        dev(f32::from(frame.origin.x) * s) + dev((frame.width * s - main_w - gap - menu_w) / 2.);
    let menu_left = left + main_w + gap;
    // The ring: between the two buttons' boxes by the fraction its position has travelled.
    let k = model.ring.x.clamp(0., 1.);
    let (rl, rr) = (
        dev(left + (menu_left - left) * k),
        dev(left + main_w + (menu_left + menu_w - left - main_w) * k),
    );
    vec![
        Part {
            name: "main",
            bounds: rect(left, cy - bh / 2., main_w, bh),
            opacity: 1.,
        },
        Part {
            name: "main-label",
            bounds: rect(dev(left + (main_w - lw) / 2.), cy - row / 2., lw, row),
            opacity: f32::from(u8::from(lw > 0.)),
        },
        Part {
            name: "menu",
            bounds: rect(menu_left, cy - bh / 2., menu_w, bh),
            opacity: 1.,
        },
        Part {
            name: "chevron",
            bounds: rect(menu_left + (menu_w - icon) / 2., cy - icon / 2., icon, icon),
            opacity: 1.,
        },
        Part {
            name: "ring",
            bounds: rect(
                rl - ring,
                cy - bh / 2. - ring,
                rr - rl + 2. * ring,
                bh + 2. * ring,
            ),
            opacity: f32::from(u8::from(frame.ring)),
        },
    ]
}

/// The split button's state entity.
pub type SplitState = ChoiceState<SplitModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic split button element: the main action and the menu button, centred in the box it is given.
#[derive(IntoElement)]
pub struct ElasticSplitButton {
    state: Entity<SplitState>,
    label: SharedString,
    width: f32,
    metrics: Option<SplitMetrics>,
    tuning: Option<SplitTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSplitButton {
    /// A split button over `state`, in a 300 px box.
    pub fn new(state: &Entity<SplitState>, label: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            label: label.into(),
            width: 300.,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_split_button.metrics`).
    pub fn metrics(mut self, metrics: SplitMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SplitTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The box's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_split_button;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let g = metrics.group;
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (open, disabled, focus) = {
            let s = state.read(cx);
            (s.value().open, s.disabled, s.focus.clone())
        };
        let paints = Paints::of(cx, disabled, g.base.contrast);
        let font = elastic_font(window, cx);
        let (label, width, on_parts) = (self.label.clone(), self.width, self.on_parts);
        let height = g.height + 2. * g.ring();
        let paint_state = state.clone();
        let key_state = state.clone();
        // The screen reader's nodes sit under the canvas, so they never take its pointer.
        let half = width / 2.;
        let node = |i: usize| {
            div()
                .id(("elastic-split-node", i))
                .absolute()
                .top(px(g.ring()))
                .left(px(half * i as f32))
                .w(px(half))
                .h(px(g.height))
                .role(Role::Button)
        };
        div()
            .id(("elastic-split-button", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Group)
            .aria_disabled(disabled)
            .relative()
            .w(px(width))
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx)) {
                    cx.stop_propagation();
                }
            })
            .child(node(MAIN).aria_label(label.clone()))
            .child(
                node(MENU)
                    .aria_label(text(Text::MoreActions))
                    .aria_expanded(open)
                    .aria_has_popup(gpui::accesskit::HasPopup::Menu),
            )
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let line_width =
                            f32::from(shape(window, &label, g.font, paints.label, &font).width);
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            label_width: line_width,
                            ring: focus.is_focused(window) && window.last_input_was_keyboard(),
                            metrics,
                        };
                        let parts = split_parts(&model, &frame);
                        let fill = |i: usize| model.fill[i].x.clamp(0., 1.);
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "ring" => paint_ring_corners(
                                    window,
                                    &part.bounds,
                                    s,
                                    ring_corners(model.ring.x, 2, &g),
                                    g.ring_w,
                                    paints.ring,
                                ),
                                "main" => paint_corners(
                                    window,
                                    &part.bounds,
                                    s,
                                    corners(0, 2, &g),
                                    mix(paints.track.0, paints.track.1, fill(MAIN)),
                                ),
                                "menu" => paint_corners(
                                    window,
                                    &part.bounds,
                                    s,
                                    corners(1, 2, &g),
                                    mix(paints.track.0, paints.track.1, fill(MENU)),
                                ),
                                "main-label" => {
                                    let colour = mix(paints.knob.0, paints.knob.1, fill(MAIN));
                                    let line = shape(window, &label, g.font, colour, &font);
                                    paint_text(&line, &b, TextAlign::Left, window, cx);
                                }
                                "chevron" => {
                                    let colour = mix(paints.knob.0, paints.knob.1, fill(MENU));
                                    let turn = model.turn.x.clamp(0., 1.);
                                    let drawn = parallax_icons::MORPHS
                                        .iter()
                                        .find_map(|p| {
                                            p.at_named("chevron-down", "chevron-up", turn)
                                        })
                                        .and_then(Result::ok);
                                    if let Some(paths) = drawn {
                                        paint_icon(
                                            window,
                                            &paths,
                                            b,
                                            metrics.icon,
                                            metrics.stroke,
                                            colour,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        // Hit spans of the two buttons in the canvas's own logical px.
                        let span = |name: &str| {
                            parts.iter().find(|p| p.name == name).map_or((0., 0.), |p| {
                                let x = p.bounds.origin.x / s - f32::from(bounds.origin.x);
                                (x, x + p.bounds.size.width / s)
                            })
                        };
                        let spans = [span("main"), span("menu")];
                        let band = (g.ring(), g.ring() + g.height);
                        let button_at = move |p: Point<f32>| {
                            (p.y >= band.0 && p.y <= band.1)
                                .then(|| spans.iter().position(|(a, b)| p.x >= *a && p.x <= *b))
                                .flatten()
                        };
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            move |p| button_at(p).map(SplitInput::Press),
                            |_| None,
                            move |p| {
                                Some(button_at(p).map_or(SplitInput::Cancel, SplitInput::Release))
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<SplitModel> {
    /// A split button state with the menu `open` or closed, on the live clock.
    pub fn split_button(open: bool, cx: &mut Context<Self>) -> Self {
        Self::new(|t| SplitModel::new(open, t), cx)
    }
}
