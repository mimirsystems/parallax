// Written for Parallax from the elastic switch's template ([`crate::switch::elastic`]) and the owner's baseline. The
// buttons match the elastic button's sizes (height T, the owner's 14/52 radius and 22/52 padding, a 15 px label), are
// joined by a 2 px gap of the page rather than a divider (Avoid #6), round only the group's outer corners, and take
// their selected colour as a morph: a press moves the fill a fraction toward the other role, a choice settles it, and
// an action pulses (Encouraged #8). Keys follow the WAI-ARIA toolbar: arrows move the focus ring, which slides from
// button to button (a shared element), Space and Enter act.

//! The elastic button group: connected buttons that act, choose one, or toggle each. Its motion is a pure model
//! ([`GroupModel`]) advanced by an explicit clock, so a harness can replay recorded input at any time, and its
//! geometry is a pure function ([`group_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TextAlign, Toggled, Window, canvas, div, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::button::elastic::{ButtonBase, ButtonMetrics};
use crate::choice_kit::{
    ChoiceBase, ChoiceState, Motion, hitbox, logical, paint_corners, paint_ring_corners,
    paint_text, rows, shape, wire,
};
use crate::radio::elastic::MAX;
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, rect, spring_for,
};
use crate::switch::elastic::{Paints, mix};

/// Part names per button: (button, label). Extend with [`MAX`].
const NAMES: [[&str; 2]; MAX] = [
    ["button-0", "label-0"],
    ["button-1", "label-1"],
    ["button-2", "label-2"],
    ["button-3", "label-3"],
    ["button-4", "label-4"],
    ["button-5", "label-5"],
    ["button-6", "label-6"],
    ["button-7", "label-7"],
];

/// What pressing a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Every button is an action: it pulses and reports, it holds nothing.
    Action,
    /// One button is chosen (a radio group).
    Single,
    /// Each button toggles on its own.
    Multiple,
}

/// Sizes, logical px; every default derives from the [`ChoiceBase`] ([`GroupMetrics::derive`]), each field's formula
/// and reason is its row in [`geometry`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupMetrics {
    /// The base numbers these were derived from.
    pub base: ChoiceBase,
    /// The elastic button's metrics (derived from this base's grid unit and target): the group's height, radius,
    /// padding, font, label row, ring and icon slot are these fields, never a copy of the numbers.
    pub button: ButtonMetrics,
    /// Button height: T = 44, the touch target.
    pub height: f32,
    /// The group's outer corner radius: the elastic button's (12).
    pub radius: f32,
    /// The corner radius where two buttons join: 2u = 4.
    pub inner: f32,
    /// Side padding: the elastic button's (18).
    pub pad: f32,
    /// Gap between buttons: u = 2.
    pub gap: f32,
    /// Label font size: the elastic button's (15).
    pub font: f32,
    /// Label row height: the elastic button's (22).
    pub label_row: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between a button and the focus ring: 2u = 4.
    pub ring_gap: f32,
}

impl GroupMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let bm = ButtonMetrics::derive(ButtonBase {
            u: b.u,
            target: b.target,
            line: b.line,
            ..ButtonBase::DEFAULT
        });
        Self {
            base: b,
            button: bm,
            height: bm.height,
            radius: bm.radius,
            inner: 2. * b.u,
            pad: bm.pad,
            gap: b.u,
            font: bm.font,
            label_row: bm.label_row,
            ring_w: bm.ring_w,
            ring_gap: bm.ring_gap,
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ChoiceBase::DEFAULT);

    /// Where the ring reaches outside a button: gap + width.
    pub fn ring(&self) -> f32 {
        self.ring_gap + self.ring_w
    }
}

impl Default for GroupMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers, each derived from the metrics' base ([`GroupTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupTuning {
    /// A fill moving toward the stronger role: (ω², 2ζω).
    pub settle: (f32, f32),
    /// A fill moving back: 20% faster (Encouraged #1).
    pub settle_exit: (f32, f32),
    /// The ring sliding between buttons: (ω², 2ζω), the settle's.
    pub ring: (f32, f32),
    /// How far a press moves the fill toward the other role: 1/φ³.
    pub preview: f32,
    /// How far an action's pulse takes the fill: 1/φ².
    pub pulse: f32,
    /// Velocity kicked into the fill on an action, per second: peaks the pulse at `pulse`.
    pub pulse_kick: f32,
}

impl GroupTuning {
    /// The feel from `m`'s base.
    pub fn derive(m: &GroupMetrics) -> Self {
        let b = m.base;
        let settle = spring_for(b.settle_zeta, b.settle_time);
        let pulse = 1. / (b.phi * b.phi);
        Self {
            settle,
            settle_exit: spring_for(b.settle_zeta, b.settle_time * b.exit),
            ring: settle,
            preview: 1. / (b.phi * b.phi * b.phi),
            pulse,
            // A critically damped kick v0 from rest peaks at v0/(ω·e).
            pulse_kick: pulse * settle.0.sqrt() * std::f32::consts::E,
        }
    }

    /// The calmer feel: derived from [`GroupMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&GroupMetrics::DESIGN)
    }
}

impl Default for GroupTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic button group's defaults in the theme (`theme.parts.elastic_button_group`); an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticButtonGroupTokens {
    /// Sizes.
    pub metrics: GroupMetrics,
    /// The feel.
    pub tuning: GroupTuning,
}

/// The button group's geometry table (measured on buttons 0 and 1).
pub fn geometry(m: &GroupMetrics, t: &GroupTuning) -> Vec<Rule> {
    let b = &m.base;
    let mut table = matches_button(m, "button-0", Some("label-0"));
    table.extend(rows! {
        "base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the switch).", Spec, M::None;
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Every button is a full-height target.", Spec, M::None;
        "button", "inner radius", m.inner, "2u = 4", "Where buttons join the corners tighten (Material 3's connected group: 4 dp), so the group reads as one shape cut in pieces.", Spec, M::None;
        "button", "minimum width", m.height, "w ≥ T", "Fitts: a short label never makes a target narrower than 44.", Spec, M::None;
        "button", "gap", m.gap, "u = 2", "A strip of the page between buttons rather than a divider (owner's Avoid #6); one grid unit.", Always, M::Distance(("button-0", Side::Right), ("button-1", Side::Left));
        "label", "label centred on button", 0., "label_cy − button_cy = 0", "One centre line.", Always, M::Distance(("button-0", Side::CentreY), ("label-0", Side::CentreY));
        "ring", "focus ring offset", m.ring(), "button_top − ring_top = gap + width = 2u + u", "The switch's and the button's ring. Keyboard focus only (WCAG 2.4.7). The ring slides between buttons.", Always, M::Distance(("ring", Side::Top), ("button-0", Side::Top));
        "ring", "focus ring height", m.height + 2. * m.ring(), "T + 2·(gap + width)", "Concentric with the button.", Always, M::Height("ring");
        "ring", "focus ring slide", t.ring.0, "k = ω², the settle's", "Shared element: it travels from button to button, changing width with the button, and retargets mid-way (owner's #20).", Spec, M::None;
        "colour", "contrast", b.contrast, "off: secondary; on: primary; label: the higher of background/foreground on each", "WCAG 1.4.3 4.5:1 for the label on each fill, 1.4.11 3:1 between a fill and the page. Avoid #7: chosen by colour role, never opacity.", Spec, M::None;
        "motion", "morph, never teleport", 0., "each fill is a spring between the two roles", "Owner's baseline: a choice, a toggle and a press move the colour; an interruption retargets from the current value and velocity.", Spec, M::None;
        "motion", "settle ζ, time", b.settle_zeta, "ζ = 1, t = 0.3 s", "Encouraged #13: no bounce; Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "settle spring", t.settle.0, "k = ω², ω = 5.83/t", "From settle ζ and time.", Spec, M::None;
        "motion", "exit spring", t.settle_exit.0, "k = (5.83/(0.8·t))²", "Encouraged #1: exits about 20% faster than entrances.", Spec, M::None;
        "motion", "press preview", t.preview, "1/φ³ toward the other role", "The press answers before the release. The elastic button's 0.97 scale is skipped: a group's buttons share edges on whole pixels, a scaled one would open a gap.", Spec, M::None;
        "motion", "action pulse", t.pulse, "1/φ² peak, ζ = 1", "Encouraged #8: an action confirms with a pulse of the fill that returns on its own; no overshoot.", Spec, M::None;
    });
    table
}

/// The rows "matches Button: `<field>`": every size a button-bearing widget shares with the elastic button, read
/// from the button's own metrics (`m.button`). `height_of` and `label_of` name the parts measured against it.
pub fn matches_button(
    m: &GroupMetrics,
    height_of: &'static str,
    label_of: Option<&'static str>,
) -> Vec<Rule> {
    let b = &m.button;
    let mut rows = rows! {
        "button", "matches Button: height", b.height, "ButtonMetrics.height", "Passed by the owner: a lone button and this widget's buttons are one height.", Always, M::Height(height_of);
        "button", "matches Button: radius", b.radius, "ButtonMetrics.radius", "The button's corner radius on the outer corners.", Spec, M::None;
        "button", "matches Button: padding", b.pad, "ButtonMetrics.pad", "The button's side padding.", Spec, M::None;
        "button", "matches Button: font", b.font, "ButtonMetrics.font", "The button's label size.", Spec, M::None;
        "button", "matches Button: icon slot", b.icon, "ButtonMetrics.icon", "The button's icon box.", Spec, M::None;
        "button", "matches Button: icon stroke", b.stroke, "ButtonMetrics.stroke", "The button's icon stroke.", Spec, M::None;
        "button", "matches Button: ring width", b.ring_w, "ButtonMetrics.ring_w", "The button's focus ring width.", Spec, M::None;
        "button", "matches Button: ring gap", b.ring_gap, "ButtonMetrics.ring_gap", "The button's focus ring gap.", Spec, M::None;
    };
    if let Some(label) = label_of {
        rows.extend(rows! {
            "button", "matches Button: label row", b.label_row, "ButtonMetrics.label_row", "The button's label line box.", Always, M::Height(label);
        });
    }
    rows
}

/// What the group holds, emitted on every activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// Which buttons are on (bit i = button i): empty in [`Mode::Action`].
    pub mask: u8,
    /// How many times a button has been activated.
    pub activations: u32,
}

/// Whether the pointer is down, and on which button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this button.
    Held(usize),
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroupInput {
    /// A pointer went down on this button.
    Press(usize),
    /// It let go over this button: activates it when it is the one pressed.
    Release(usize),
    /// It let go outside every button.
    Cancel,
    /// Keys or the screen reader activate this button.
    Activate(usize),
    /// Keys move the focus ring to this button.
    Focus(usize),
}

/// The group's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupModel {
    /// The feel.
    pub tuning: GroupTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// How many buttons.
    pub n: usize,
    /// What a press does.
    pub mode: Mode,
    /// What it holds.
    pub chosen: Chosen,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// The button the keyboard is on.
    pub cursor: usize,
    /// Each button's fill, 0 off role to 1 on role.
    pub fill: [SpringState; MAX],
    /// The ring's position, in buttons from the first.
    pub ring: SpringState,
}

impl GroupModel {
    /// `n` buttons in `mode` at rest with `mask` on, at time `t`.
    pub fn new(n: usize, mode: Mode, mask: u8, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        let on = |i: usize| f32::from(u8::from(mask >> i & 1 == 1));
        Self {
            tuning: GroupTuning::calm(),
            time: t,
            n: n.clamp(1, MAX),
            mode,
            chosen: Chosen {
                mask,
                activations: 0,
            },
            hold: Hold::Free,
            cursor: 0,
            fill: std::array::from_fn(|i| at(on(i))),
            ring: at(0.),
        }
    }

    /// The app sets which buttons are on at time `t` (no activation): each fill moves from where it is. Not an
    /// input: a person changes the mask only by activating buttons.
    pub fn set_mask(&mut self, mask: u8, t: f64) {
        self.advance_to(t);
        self.chosen.mask = mask;
    }

    /// Whether button `i` is on.
    pub fn on(&self, i: usize) -> bool {
        self.chosen.mask >> i & 1 == 1
    }

    /// Button `i`'s fill target: its role, a press moving it `preview` toward the other.
    fn target(&self, i: usize) -> f32 {
        let base = f32::from(u8::from(self.on(i)));
        let held = f32::from(u8::from(self.hold == Hold::Held(i)));
        base + (1. - 2. * base) * held * self.tuning.preview
    }
}

impl Motion for GroupModel {
    type Input = GroupInput;
    type Value = Chosen;
    type Tuning = GroupTuning;
    const LET_GO: Option<GroupInput> = Some(GroupInput::Cancel);

    fn value(&self) -> Chosen {
        self.chosen
    }

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        for i in 0..self.n {
            let to = self.target(i);
            let k = if to > self.fill[i].x {
                t.settle
            } else {
                t.settle_exit
            };
            spring_step(&mut self.fill[i], to, k.0, k.1, dt);
        }
        spring_step(&mut self.ring, self.cursor as f32, t.ring.0, t.ring.1, dt);
    }

    fn apply_now(&mut self, input: GroupInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        let activate = |m: &mut Self, i: usize| {
            m.cursor = i;
            match m.mode {
                Mode::Action => m.fill[i].v += m.tuning.pulse_kick,
                Mode::Single => m.chosen.mask = 1 << i,
                Mode::Multiple => m.chosen.mask ^= 1 << i,
            }
            m.chosen.activations += 1;
        };
        match (self.hold, input) {
            (Hold::Free, GroupInput::Press(i)) if i < self.n => {
                self.hold = Hold::Held(i);
                self.cursor = i;
            }
            (Hold::Held(held), GroupInput::Release(i)) => {
                self.hold = Hold::Free;
                if held == i {
                    activate(self, i);
                }
            }
            (Hold::Held(_), GroupInput::Cancel) => self.hold = Hold::Free,
            (_, GroupInput::Activate(i)) if i < self.n => {
                self.hold = Hold::Free;
                activate(self, i);
            }
            (_, GroupInput::Focus(i)) if i < self.n => self.cursor = i,
            (Hold::Free, GroupInput::Press(_) | GroupInput::Release(_) | GroupInput::Cancel)
            | (Hold::Held(_), GroupInput::Press(_))
            | (_, GroupInput::Activate(_) | GroupInput::Focus(_)) => {}
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(0..self.n).all(|i| rest(&self.fill[i], self.target(i)))
            || !rest(&self.ring, self.cursor as f32)
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: GroupTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<GroupInput> {
        // Key → move the focus ring (wrapping, WAI-ARIA toolbar) or act on the focused button.
        // `n` is a pub field: 0 must not divide (radio's model guards the same way).
        let step =
            |by: isize| (self.cursor as isize + by).rem_euclid(self.n.max(1) as isize) as usize;
        match key {
            "right" | "down" => Some(GroupInput::Focus(step(1))),
            "left" | "up" => Some(GroupInput::Focus(step(-1))),
            "home" => Some(GroupInput::Focus(0)),
            "end" => Some(GroupInput::Focus(self.n.saturating_sub(1))),
            "space" | "enter" => Some(GroupInput::Activate(self.cursor)),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        None
    }
}

/// What [`group_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The group's box top-left, logical px; the buttons are centred in it.
    pub origin: Point<Pixels>,
    /// The box's width, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Each label's width in logical px, one per button.
    pub label_widths: &'a [f32],
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: GroupMetrics,
}

/// Each button's (left, width), device px, centred in the frame: a label plus its padding, at least T, even.
pub fn layout(model: &GroupModel, frame: &Frame) -> Vec<(f32, f32)> {
    let (s, m) = (frame.scale, frame.metrics);
    let (pad, gap, floor) = (dev(m.pad * s), dev(m.gap * s), even(m.height * s));
    let widths: Vec<f32> = (0..model.n)
        .map(|i| {
            let label = dev(frame.label_widths.get(i).copied().unwrap_or(0.) * s);
            even(label + 2. * pad).max(floor)
        })
        .collect();
    let total = widths.iter().sum::<f32>() + gap * (model.n as f32 - 1.);
    let mut left = dev(f32::from(frame.origin.x) * s) + dev((frame.width * s - total) / 2.);
    widths
        .into_iter()
        .map(|w| {
            let at = (left, w);
            left += w + gap;
            at
        })
        .collect()
}

/// The group's parts, in drawing order, device px. Heights are even about one whole-pixel centre line and every edge
/// is whole, so GPUI's edge snapping draws exactly these rectangles.
pub fn group_parts(model: &GroupModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let cy = dev(f32::from(frame.origin.y) * s) + dev(m.height * s / 2.) + dev(m.ring() * s);
    let (bh, row) = (even(m.height * s), even(m.label_row * s));
    let ring = dev(m.ring() * s);
    let boxes = layout(model, frame);
    // The ring: between two buttons' boxes by the fraction its position has travelled.
    let at = model.ring.x.clamp(0., (model.n - 1) as f32);
    let (i, k) = (at.floor() as usize, at.fract());
    let (a, b) = (boxes[i], boxes[(i + 1).min(model.n - 1)]);
    let (rl, rr) = (
        dev(a.0 + (b.0 - a.0) * k),
        dev(a.0 + a.1 + (b.0 + b.1 - a.0 - a.1) * k),
    );
    let mut parts = Vec::new();
    for (i, (left, w)) in boxes.iter().enumerate() {
        let lw = dev(frame.label_widths.get(i).copied().unwrap_or(0.) * s);
        parts.push(Part {
            name: NAMES[i][0],
            bounds: rect(*left, cy - bh / 2., *w, bh),
            opacity: 1.,
        });
        parts.push(Part {
            name: NAMES[i][1],
            bounds: rect(dev(left + (w - lw) / 2.), cy - row / 2., lw, row),
            opacity: f32::from(u8::from(lw > 0.)),
        });
    }
    parts.push(Part {
        name: "ring",
        bounds: rect(
            rl - ring,
            cy - bh / 2. - ring,
            rr - rl + 2. * ring,
            bh + 2. * ring,
        ),
        opacity: f32::from(u8::from(frame.ring)),
    });
    parts
}

/// A button's corner radii `[tl, tr, br, bl]` by its place in the group: outer on the group's ends, inner between.
pub fn corners(i: usize, n: usize, m: &GroupMetrics) -> [f32; 4] {
    let (start, end) = (
        if i == 0 { m.radius } else { m.inner },
        if i + 1 == n { m.radius } else { m.inner },
    );
    [start, end, end, start]
}

/// The focus ring's corner radii at ring position `at` (buttons from the first): each button's corners plus the ring's
/// reach, blended between two buttons as it slides, so the ring is concentric with the shape it is on.
pub fn ring_corners(at: f32, n: usize, m: &GroupMetrics) -> [f32; 4] {
    let at = at.clamp(0., (n - 1) as f32);
    let (i, k) = (at.floor() as usize, at.fract());
    let (a, b) = (corners(i, n, m), corners((i + 1).min(n - 1), n, m));
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k + m.ring())
}

/// The group's state entity.
pub type GroupState = ChoiceState<GroupModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic button group element: connected buttons in a row, centred in the box it is given.
#[derive(IntoElement)]
pub struct ElasticButtonGroup {
    state: Entity<GroupState>,
    labels: Vec<SharedString>,
    width: f32,
    metrics: Option<GroupMetrics>,
    tuning: Option<GroupTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticButtonGroup {
    /// A group over `state`, one label per button the state holds, in a 300 px box.
    pub fn new(state: &Entity<GroupState>, labels: Vec<SharedString>) -> Self {
        Self {
            state: state.clone(),
            labels,
            width: 300.,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_button_group.metrics`).
    pub fn metrics(mut self, metrics: GroupMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: GroupTuning) -> Self {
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

impl RenderOnce for ElasticButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_button_group;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (n, mode, chosen, disabled, focus) = {
            let s = state.read(cx);
            (
                s.model.n,
                s.model.mode,
                s.value(),
                s.disabled,
                s.focus.clone(),
            )
        };
        let paints = Paints::of(cx, disabled, metrics.base.contrast);
        let font = elastic_font(window, cx);
        let (labels, width, on_parts) = (self.labels.clone(), self.width, self.on_parts);
        let height = metrics.height + 2. * metrics.ring();
        let paint_state = state.clone();
        let key_state = state.clone();
        // The screen reader's nodes (WAI-ARIA toolbar, or radio group when one is chosen) sit under the canvas, so
        // they never take its pointer. They span the box's row; the harness measures the real buttons.
        let (group_role, item_role) = match mode {
            Mode::Single => (Role::RadioGroup, Role::RadioButton),
            Mode::Action | Mode::Multiple => (Role::Toolbar, Role::Button),
        };
        let nodes = (0..n).map(|i| {
            let node = div()
                .id(("elastic-button-group-node", i))
                .absolute()
                .top(px(metrics.ring()))
                .left(px(width / n as f32 * i as f32))
                .w(px(width / n as f32))
                .h(px(metrics.height))
                .role(item_role)
                .aria_label(labels.get(i).cloned().unwrap_or_default());
            match mode {
                Mode::Action => node,
                Mode::Single => node
                    .aria_selected(chosen.mask >> i & 1 == 1)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(n),
                Mode::Multiple => node.aria_toggled(if chosen.mask >> i & 1 == 1 {
                    Toggled::True
                } else {
                    Toggled::False
                }),
            }
        });
        div()
            .id(("elastic-button-group", state.entity_id()))
            .track_focus(&focus)
            .role(group_role)
            .aria_disabled(disabled)
            .relative()
            .w(px(width))
            // A fixed box: siblings never squeeze it under what it paints.
            .flex_none()
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if key_state.update(cx, |s, cx| s.key(&event.keystroke.key, cx)) {
                    cx.stop_propagation();
                }
            })
            .children(nodes)
            .child(
                canvas(
                    move |bounds, window, _| hitbox(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let widths: Vec<f32> = labels
                            .iter()
                            .map(|l| {
                                f32::from(shape(window, l, metrics.font, paints.label, &font).width)
                            })
                            .collect();
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            label_widths: &widths,
                            ring: focus.is_focused(window) && window.last_input_was_keyboard(),
                            metrics,
                        };
                        let parts = group_parts(&model, &frame);
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            let at = NAMES.iter().position(|names| names.contains(&part.name));
                            // Part → how it is drawn: buttons and labels by index, the ring.
                            match (part.name, at) {
                                ("ring", _) => paint_ring_corners(
                                    window,
                                    &part.bounds,
                                    s,
                                    ring_corners(model.ring.x, n, &metrics),
                                    metrics.ring_w,
                                    paints.ring,
                                ),
                                (name, Some(i)) if name == NAMES[i][0] => paint_corners(
                                    window,
                                    &part.bounds,
                                    s,
                                    corners(i, n, &metrics),
                                    mix(
                                        paints.track.0,
                                        paints.track.1,
                                        model.fill[i].x.clamp(0., 1.),
                                    ),
                                ),
                                (_, Some(i)) => {
                                    let line = shape(
                                        window,
                                        &labels.get(i).cloned().unwrap_or_default(),
                                        metrics.font,
                                        mix(
                                            paints.knob.0,
                                            paints.knob.1,
                                            model.fill[i].x.clamp(0., 1.),
                                        ),
                                        &font,
                                    );
                                    paint_text(&line, &b, TextAlign::Left, window, cx);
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
                        // Hit boxes in the canvas's own logical px, from the parts just drawn.
                        let spans: Vec<(f32, f32)> = (0..n)
                            .filter_map(|i| parts.iter().find(|p| p.name == NAMES[i][0]))
                            .map(|p| {
                                let x = p.bounds.origin.x / s - f32::from(bounds.origin.x);
                                (x, x + p.bounds.size.width / s)
                            })
                            .collect();
                        let band = (metrics.ring(), metrics.ring() + metrics.height);
                        let spans_down = spans.clone();
                        let button_at = move |spans: &[(f32, f32)], p: Point<f32>| {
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
                            move |p| button_at(&spans_down, p).map(GroupInput::Press),
                            |_| None,
                            move |p| {
                                Some(
                                    button_at(&spans, p)
                                        .map_or(GroupInput::Cancel, GroupInput::Release),
                                )
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<GroupModel> {
    /// A button group state of `n` buttons in `mode`, with `mask` on, on the live clock.
    pub fn button_group(n: usize, mode: Mode, mask: u8, cx: &mut Context<Self>) -> Self {
        Self::new(|t| GroupModel::new(n, mode, mask, t), cx)
    }
}
