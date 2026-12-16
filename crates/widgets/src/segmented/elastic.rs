// Written for Parallax from the elastic switch's template ([`crate::switch::elastic`]) and the owner's baseline
// (Encouraged #20, shared-element indicators): one indicator slides between the segments and stretches with speed up
// to 12% (#5), a press tugs it toward the pressed segment and widens it as the switch's knob, a choice squashes it a
// little, and each label's colour follows how much of it the indicator covers, so text and indicator never disagree
// for a frame. Keys: arrows step and wrap, Home and End jump (WAI-ARIA radio group).

//! The elastic segmented control: one choice among a few equal segments. Its motion is a pure model
//! ([`SegmentedModel`]) advanced by an explicit clock, so a harness can replay recorded input at any time, and its
//! geometry is a pure function ([`segmented_parts`]) of that model, in the device pixels it is drawn on.

use gpui::{
    App, Bounds, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, Window, canvas, div, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::choice_kit::{
    ChoiceBase, ChoiceState, Motion, hitbox, logical, paint_fill, paint_ring, paint_text, rows,
    shape, wire,
};
use crate::radio::elastic::MAX;
use crate::slider::elastic::{
    Clock, Measure as M, Part, Rule, Side, dev, elastic_font, even, even_const, kick_for, rect,
    spring_for,
};
use crate::switch::elastic::{Paints, mix};

/// Part names per segment: its label. Extend with [`MAX`].
const LABELS: [&str; MAX] = [
    "label-0", "label-1", "label-2", "label-3", "label-4", "label-5", "label-6", "label-7",
];

/// Sizes, logical px; every default derives from the [`ChoiceBase`] ([`SegmentedMetrics::derive`]), each field's
/// formula and reason is its row in [`geometry`]. The indicator's size is not a field: it is a segment less its
/// inset on every side, so the inset is equal everywhere for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedMetrics {
    /// The base numbers these were derived from.
    pub base: ChoiceBase,
    /// The container's height: T = 44, the touch target; every segment is a target.
    pub height: f32,
    /// One segment's width: even(T·φ) = 72.
    pub segment: f32,
    /// The indicator's inset from the container: 2u = 4.
    pub inset: f32,
    /// The container's corner radius: even(T/φ³) = 10.
    pub radius: f32,
    /// The indicator's width while pressed, a multiple of its rest width: 1 + u / rest width.
    pub press: f32,
    /// Focus ring width: u = 2.
    pub ring_w: f32,
    /// Gap between the container and the focus ring: 2u = 4.
    pub ring_gap: f32,
    /// Label font size: base font = 14.
    pub font: f32,
    /// Label row height: even(font·√2) = 20.
    pub label_row: f32,
}

impl SegmentedMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ChoiceBase) -> Self {
        let segment = even_const(b.target * b.phi);
        let inset = 2. * b.u;
        Self {
            base: b,
            height: b.target,
            segment,
            inset,
            radius: even_const(b.target / (b.phi * b.phi * b.phi)),
            press: 1. + b.u / (segment - 2. * inset),
            ring_w: b.u,
            ring_gap: 2. * b.u,
            font: b.font,
            label_row: even_const(b.font * b.line),
        }
    }

    /// The owner's design, derived from [`ChoiceBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ChoiceBase::DEFAULT);

    /// Where the ring reaches outside the container: gap + width.
    pub fn ring(&self) -> f32 {
        self.ring_gap + self.ring_w
    }

    /// The indicator's width at rest: a segment less its inset on both sides.
    pub fn indicator_w(&self) -> f32 {
        self.segment - 2. * self.inset
    }

    /// The indicator's height: the container less its inset on both sides.
    pub fn indicator_h(&self) -> f32 {
        self.height - 2. * self.inset
    }

    /// The indicator's corner radius: concentric with the container, radius − inset.
    pub fn indicator_r(&self) -> f32 {
        self.radius - self.inset
    }

    /// The control's box on the stage, logical px, for `n` segments: the container and the room for its ring.
    pub fn size(&self, n: usize) -> (f32, f32) {
        (
            n as f32 * self.segment + 2. * self.ring(),
            self.height + 2. * self.ring(),
        )
    }
}

impl Default for SegmentedMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel's numbers, each derived from the metrics and their base ([`SegmentedTuning::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedTuning {
    /// Most the indicator stretches with speed: base stretch max.
    pub stretch_max: f32,
    /// Speed (segments/s) per unit of stretch: ω/e / stretch max, so a one-segment step's peak gives the full stretch.
    pub stretch_speed: f32,
    /// The indicator's width while pressed, a multiple of its rest width.
    pub press: f32,
    /// How far a press tugs the indicator toward the pressed segment, a fraction of the distance: 1/φ³.
    pub tug: f32,
    /// The indicator's spring to its segment: (ω², 2ζω).
    pub settle: (f32, f32),
    /// The stretch spring: (ω², 2ζω) at ζ = 0.7, 200 ms.
    pub stretch_spring: (f32, f32),
    /// Velocity kicked into the stretch on every choice, per second: peaks the squash at 4%.
    pub release_squash: f32,
}

impl SegmentedTuning {
    /// The feel from `m` and its base.
    pub fn derive(m: &SegmentedMetrics) -> Self {
        let b = m.base;
        let settle = spring_for(b.settle_zeta, b.settle_time);
        let stretch_spring = spring_for(0.7, 0.2);
        Self {
            stretch_max: b.stretch_max,
            // A critically damped one-segment move peaks at ω/e segments/s.
            stretch_speed: settle.0.sqrt() / std::f32::consts::E / b.stretch_max,
            press: m.press,
            tug: 1. / (b.phi * b.phi * b.phi),
            settle,
            stretch_spring,
            release_squash: kick_for(0.04, 0.7, stretch_spring.0),
        }
    }

    /// The calmer feel: derived from [`SegmentedMetrics::DESIGN`].
    pub fn calm() -> Self {
        Self::derive(&SegmentedMetrics::DESIGN)
    }
}

impl Default for SegmentedTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The elastic segmented control's defaults in the theme (`theme.parts.elastic_segmented`); an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticSegmentedTokens {
    /// Sizes.
    pub metrics: SegmentedMetrics,
    /// The feel.
    pub tuning: SegmentedTuning,
}

/// The segmented control's geometry table.
pub fn geometry(m: &SegmentedMetrics, t: &SegmentedTuning) -> Vec<Rule> {
    let b = &m.base;
    rows! {
        "base", "u (grid unit)", b.u, "u = 2", "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x (shared with the switch).", Spec, M::None;
        "base", "target", b.target, "T = 44", "Fitts / minimum touch target: Apple HIG 44 pt (WCAG 2.5.8 24 px minimum). Every segment is a full-height target.", Spec, M::None;
        "container", "container height", m.height, "h = T", "The container is the touch target (iOS draws 32 and pads the hit area; here what you see is what you press).", Always, M::Height("container");
        "container", "segment width", m.segment, "even(T·φ) = even(71.2)", "Golden ratio of the target; wide enough for a short word at 14 px. Equal widths: one indicator size, so it can slide with no resize (Hick: a few choices).", Spec, M::None;
        "container", "container radius", m.radius, "even(T/φ³) = even(10.4)", "A rounded rectangle, not a pill (owner's Avoid #1, #16: no squircle). Avoid #8: no border; the container is a solid role.", Spec, M::None;
        "container", "size constant across phases", m.segment, "label_1_cx − label_0_cx = segment, with the container's height", "The container never changes size with the choice or the press: the segments keep their pitch in every frame (owner's rule, the Button), measured with the container's height row above.", Always, M::Distance(("label-0", Side::CentreX), ("label-1", Side::CentreX));
        "indicator", "indicator height", m.indicator_h(), "h − 2·inset = 36", "Structural: equal inset above and below.", Always, M::Height("indicator");
        "indicator", "indicator radius", m.indicator_r(), "container_r − inset", "Concentric radii: the indicator's curve runs parallel to the container's.", Spec, M::None;
        "indicator", "inset above", m.inset, "indicator_top − container_top = inset", "Equal inset, every frame; 2u = 4 (the owner's 4–5 px padding).", Always, M::Distance(("container", Side::Top), ("indicator", Side::Top));
        "indicator", "inset below", m.inset, "container_bottom − indicator_bottom = inset", "Equal inset, every frame.", Always, M::Distance(("indicator", Side::Bottom), ("container", Side::Bottom));
        "indicator", "indicator centred on container", 0., "indicator_cy − container_cy = 0", "Shared centre line, every frame.", Always, M::Distance(("container", Side::CentreY), ("indicator", Side::CentreY));
        "indicator", "inset at the first end", m.inset, "indicator_left − container_left = inset", "The same inset as above and below, at rest on the first segment.", RestAtMin, M::Distance(("container", Side::Left), ("indicator", Side::Left));
        "indicator", "inset at the last end", m.inset, "container_right − indicator_right = inset", "Identical, at rest on the last segment.", RestAtMax, M::Distance(("indicator", Side::Right), ("container", Side::Right));
        "indicator", "indicator width", m.indicator_w(), "segment − 2·inset = 64", "Structural: it sits one inset inside its segment on both sides; at 12% stretch it still clears the container's end (64·0.06 = 3.8 < 4), and the drawing clamps it so it never leaves that inset.", Rest, M::Width("indicator");
        "label", "font size", m.font, "font = 14", "Owner's design (14 px). Avoid #4: no negative kerning; Avoid #18/#20: sentence case, no period.", Spec, M::None;
        "label", "label row", m.label_row, "even(font·√2)", "Inside the 1.3–1.5 UI line-height band, on an even pixel.", Always, M::Height("label-0");
        "label", "label centred on container", 0., "label_cy − container_cy = 0", "One centre line.", Always, M::Distance(("container", Side::CentreY), ("label-0", Side::CentreY));
        "label", "label colour", 0., "mix(unselected, selected, indicator coverage)", "The colour follows the indicator's overlap with the label, so text never sits on the wrong ground for a frame (WCAG 1.4.3 holds at rest on both grounds).", Spec, M::None;
        "ring", "focus ring offset", m.ring(), "container_left − ring_left = gap + width = 2u + u", "The switch's ring. Keyboard focus only (WCAG 2.4.7). The container sits one ring offset in so the ring never leaves the box.", Always, M::Distance(("ring", Side::Left), ("container", Side::Left));
        "ring", "focus ring radius", m.radius + m.ring(), "ring_r = container_r + gap + width", "Concentric radii.", Spec, M::None;
        "colour", "contrast", b.contrast, "container: first of secondary, input, ring, muted-fg with ≥ 3:1 on the surface; indicator: primary; text on each: the higher of background/foreground", "WCAG 1.4.11 non-text contrast 3:1 for the container, 1.4.3 4.5:1 for text. Avoid #7: selected by colour role, never opacity.", Spec, M::None;
        "motion", "morph, never teleport", 0., "the indicator's position, width and each label's colour follow springs", "Encouraged #20: a shared-element indicator slides and stretches between segments; an interruption retargets from the current position and velocity.", Spec, M::None;
        "motion", "settle ζ, time", b.settle_zeta, "ζ = 1, t = 0.3 s", "Encouraged #13: no bounce; Material medium 300 ms; the switch's.", Spec, M::None;
        "motion", "settle spring", t.settle.0, "k = ω², ω = 5.83/t", "From settle ζ and time.", Spec, M::None;
        "motion", "stretch max", t.stretch_max, "12%", "Encouraged #5, in width about the indicator's centre.", Spec, M::None;
        "motion", "stretch speed", t.stretch_speed, "ω/e / 12% (segments/s per unit)", "A critically damped one-segment move peaks at ω/e segments/s: that reaches the full 12%, a farther jump is clamped to it.", Spec, M::None;
        "motion", "squash", t.release_squash, "peak 4% on every choice", "The switch's squash: above the ~3% Weber fraction, felt not a wobble.", Spec, M::None;
        "motion", "press width", t.press, "1 + u / indicator width", "The switch's press made proportional: the indicator widens by one grid unit.", Spec, M::None;
        "motion", "press tug", t.tug, "1/φ³ of the distance", "A press on another segment draws the indicator that far toward it, so the press answers before the release; letting go on it completes the move from there, elsewhere draws it back.", Spec, M::None;
    }
}

/// Whether the pointer is down, and on which segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// No pointer.
    Free,
    /// A pointer is down on this segment.
    Held(usize),
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegmentedInput {
    /// A pointer went down on this segment.
    Press(usize),
    /// It let go over this segment: chooses it when it is the one pressed.
    Release(usize),
    /// It let go outside every segment.
    Cancel,
    /// Keys or the app choose this segment.
    Set(usize),
}

/// The control's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedModel {
    /// The feel.
    pub tuning: SegmentedTuning,
    /// The clock time the model has reached, seconds.
    pub time: f64,
    /// How many segments.
    pub n: usize,
    /// The chosen segment.
    pub value: usize,
    /// Whether a pointer is down.
    pub hold: Hold,
    /// The indicator's position, in segments from the first.
    pub x: SpringState,
    /// The indicator's width stretch (1 = at rest).
    pub stretch: SpringState,
}

impl SegmentedModel {
    /// `n` segments at rest on `value`, at time `t`.
    pub fn new(n: usize, value: usize, t: f64) -> Self {
        let n = n.clamp(1, MAX);
        let value = value.min(n - 1);
        Self {
            tuning: SegmentedTuning::calm(),
            time: t,
            n,
            value,
            hold: Hold::Free,
            x: SpringState {
                x: value as f32,
                v: 0.,
            },
            stretch: SpringState { x: 1., v: 0. },
        }
    }

    /// Where the indicator is headed, in segments: the chosen one, tugged toward a pressed other.
    fn target(&self) -> f32 {
        let at = self.value as f32;
        match self.hold {
            Hold::Free => at,
            Hold::Held(i) => at + (i as f32 - at) * self.tuning.tug,
        }
    }

    /// Where the stretch is headed: the speed's stretch, or the press width, whichever is wider.
    fn stretch_target(&self) -> f32 {
        let t = &self.tuning;
        let speed = 1. + (self.x.v.abs() / t.stretch_speed).min(t.stretch_max);
        match self.hold {
            Hold::Free => speed,
            Hold::Held(_) => speed.max(t.press),
        }
    }
}

impl Motion for SegmentedModel {
    type Input = SegmentedInput;
    type Value = usize;
    type Tuning = SegmentedTuning;
    const LET_GO: Option<SegmentedInput> = Some(SegmentedInput::Cancel);

    fn value(&self) -> usize {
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
        let to = self.target();
        spring_step(&mut self.x, to, t.settle.0, t.settle.1, dt);
        let target = self.stretch_target();
        spring_step(
            &mut self.stretch,
            target,
            t.stretch_spring.0,
            t.stretch_spring.1,
            dt,
        );
    }

    fn apply_now(&mut self, input: SegmentedInput) {
        // (hold, input) → next. Every input retargets the springs from where they are: nothing jumps.
        let was = self.value;
        match (self.hold, input) {
            (Hold::Free, SegmentedInput::Press(i)) if i < self.n => self.hold = Hold::Held(i),
            (Hold::Held(held), SegmentedInput::Release(i)) => {
                self.hold = Hold::Free;
                if held == i {
                    self.value = i;
                }
            }
            (Hold::Held(_), SegmentedInput::Cancel) => self.hold = Hold::Free,
            (_, SegmentedInput::Set(i)) if i < self.n => {
                self.value = i;
                self.hold = Hold::Free;
            }
            (
                Hold::Free,
                SegmentedInput::Press(_) | SegmentedInput::Release(_) | SegmentedInput::Cancel,
            )
            | (Hold::Held(_), SegmentedInput::Press(_))
            | (_, SegmentedInput::Set(_)) => {}
        }
        if self.value != was {
            self.stretch.v -= self.tuning.release_squash;
        }
    }

    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        !(rest(&self.x, self.target()) && rest(&self.stretch, 1.))
    }

    fn held(&self) -> bool {
        self.hold != Hold::Free
    }

    fn released(mut self) -> Self {
        self.hold = Hold::Free;
        self
    }

    fn set_tuning(&mut self, tuning: SegmentedTuning) {
        self.tuning = tuning;
    }

    fn key(&self, key: &str) -> Option<SegmentedInput> {
        // Key → step through the segments, wrapping (WAI-ARIA radio group); Home and End jump.
        // `n` is a pub field: 0 must not divide (radio's model guards the same way).
        let step =
            |by: isize| (self.value as isize + by).rem_euclid(self.n.max(1) as isize) as usize;
        match key {
            "right" | "down" => Some(SegmentedInput::Set(step(1))),
            "left" | "up" => Some(SegmentedInput::Set(step(-1))),
            "home" => Some(SegmentedInput::Set(0)),
            "end" => Some(SegmentedInput::Set(self.n.saturating_sub(1))),
            _ => None,
        }
    }

    fn end(&self) -> Option<bool> {
        match self.value {
            0 => Some(false),
            v if v + 1 == self.n => Some(true),
            _ => None,
        }
    }
}

/// What [`segmented_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The control's top-left, logical px (the ring's room included).
    pub origin: Point<Pixels>,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Each label's width in logical px, one per segment.
    pub label_widths: &'a [f32],
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Sizes.
    pub metrics: SegmentedMetrics,
}

/// The control's parts, in drawing order, device px. The container and indicator heights are even about one
/// whole-pixel centre and every horizontal edge is whole, so GPUI's edge snapping draws exactly these rectangles and
/// the inset is the same whole number of device pixels on every side.
pub fn segmented_parts(model: &SegmentedModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let ox = dev(f32::from(frame.origin.x) * s);
    let oy = dev(f32::from(frame.origin.y) * s);
    let ring = dev(m.ring() * s);
    let (sd, ch) = (even(m.segment * s), even(m.height * s));
    let inset = dev(m.inset * s);
    let (left, cy) = (ox + ring, oy + ring + ch / 2.);
    let width = sd * model.n as f32;
    let (ih, row) = (ch - 2. * inset, even(m.label_row * s));
    // The indicator: centred on its position, stretched about the centre, never inside the container's inset.
    let rest = sd - 2. * inset;
    let centre = left + inset + rest / 2. + model.x.x * sd;
    let half = rest * model.stretch.x / 2.;
    let (il, ir) = (
        dev(centre - half).max(left + inset),
        dev(centre + half).min(left + width - inset),
    );
    let mut parts = vec![
        Part {
            name: "ring",
            bounds: rect(
                left - ring,
                cy - ch / 2. - ring,
                width + 2. * ring,
                ch + 2. * ring,
            ),
            opacity: f32::from(u8::from(frame.ring)),
        },
        Part {
            name: "container",
            bounds: rect(left, cy - ch / 2., width, ch),
            opacity: 1.,
        },
        Part {
            name: "indicator",
            bounds: rect(il, cy - ih / 2., ir - il, ih),
            opacity: 1.,
        },
    ];
    for (i, &name) in LABELS.iter().enumerate().take(model.n) {
        let lw = dev(frame.label_widths.get(i).copied().unwrap_or(0.) * s);
        parts.push(Part {
            name,
            bounds: rect(
                dev(left + i as f32 * sd + (sd - lw) / 2.),
                cy - row / 2.,
                lw,
                row,
            ),
            opacity: 1.,
        });
    }
    parts
}

/// How much of the segment `seg` spans the indicator covers, 0 to 1 against the indicator's width at rest: the
/// label's colour mix, so text and indicator agree in every frame.
pub fn cover(indicator: &Bounds<f32>, seg: (f32, f32), rest_w: f32) -> f32 {
    let (a, b) = (
        indicator.origin.x,
        indicator.origin.x + indicator.size.width,
    );
    (((b.min(seg.1) - a.max(seg.0)).max(0.)) / rest_w).clamp(0., 1.)
}

/// The control's state entity.
pub type SegmentedState = ChoiceState<SegmentedModel>;

/// The parts hook: called each paint with the drawn parts (debug harnesses).
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The elastic segmented control element: equal segments in one container; each segment chooses on release.
#[derive(IntoElement)]
pub struct ElasticSegmented {
    state: Entity<SegmentedState>,
    labels: Vec<SharedString>,
    metrics: Option<SegmentedMetrics>,
    tuning: Option<SegmentedTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSegmented {
    /// A control over `state`, with one label per segment the state holds.
    pub fn new(state: &Entity<SegmentedState>, labels: Vec<SharedString>) -> Self {
        Self {
            state: state.clone(),
            labels,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's (`theme.parts.elastic_segmented.metrics`).
    pub fn metrics(mut self, metrics: SegmentedMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SegmentedTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSegmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_segmented;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, cx| s.prepare(tuning, cx));
        let (n, value, disabled, focus) = {
            let s = state.read(cx);
            (s.model.n, s.value(), s.disabled, s.focus.clone())
        };
        let colours = cx.theme().colors;
        let paints = Paints::of(cx, disabled, metrics.base.contrast);
        // Container: the off role; indicator: the on role; text on each: the foreground and the on role's contrast.
        let (ground, chosen) = (paints.track.0, paints.track.1);
        let (text_off, text_on) = match disabled {
            true => (colours.muted_foreground, colours.muted_foreground),
            false => (paints.label, paints.knob.1),
        };
        let font = elastic_font(window, cx);
        let (labels, on_parts) = (self.labels.clone(), self.on_parts);
        let (width, height) = metrics.size(n);
        let paint_state = state.clone();
        let key_state = state.clone();
        // The screen reader's nodes sit under the canvas, so they never take its pointer.
        let nodes = (0..n).map(|i| {
            div()
                .id(("elastic-segmented-node", i))
                .absolute()
                .top(px(metrics.ring()))
                .left(px(metrics.ring() + i as f32 * metrics.segment))
                .w(px(metrics.segment))
                .h(px(metrics.height))
                .role(Role::RadioButton)
                .aria_label(labels.get(i).cloned().unwrap_or_default())
                .aria_selected(value == i)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(n)
        });
        div()
            .id(("elastic-segmented", state.entity_id()))
            .track_focus(&focus)
            .role(Role::RadioGroup)
            .aria_disabled(disabled)
            .relative()
            .w(px(width))
            // It hugs its segments: siblings never squeeze its box under what it paints.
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
                                f32::from(shape(window, l, metrics.font, text_off, &font).width)
                            })
                            .collect();
                        let model = paint_state.read(cx).model.clone();
                        let frame = Frame {
                            origin: bounds.origin,
                            scale: s,
                            label_widths: &widths,
                            ring: focus.is_focused(window) && window.last_input_was_keyboard(),
                            metrics,
                        };
                        let parts = segmented_parts(&model, &frame);
                        let find =
                            |name: &str| parts.iter().find(|p| p.name == name).map(|p| p.bounds);
                        let (indicator, container) = (find("indicator"), find("container"));
                        let (rest_w, sd) = (metrics.indicator_w() * s, even(metrics.segment * s));
                        for part in parts.iter().filter(|p| p.opacity > 0.) {
                            let b = logical(&part.bounds, s);
                            // Part → how it is drawn. A new part adds a row.
                            match part.name {
                                "ring" => paint_ring(
                                    window,
                                    &part.bounds,
                                    s,
                                    metrics.radius + metrics.ring(),
                                    metrics.ring_w,
                                    paints.ring,
                                ),
                                "container" => {
                                    paint_fill(window, &part.bounds, s, metrics.radius, ground);
                                }
                                "indicator" => {
                                    paint_fill(
                                        window,
                                        &part.bounds,
                                        s,
                                        metrics.indicator_r(),
                                        chosen,
                                    );
                                }
                                name => {
                                    if let (Some(i), Some(ind), Some(c)) = (
                                        LABELS.iter().position(|l| *l == name),
                                        indicator,
                                        container,
                                    ) {
                                        // Off text, or on text by how much of its segment the indicator covers.
                                        let from = c.origin.x + i as f32 * sd;
                                        let k = cover(&ind, (from, from + sd), rest_w);
                                        let line = shape(
                                            window,
                                            &labels.get(i).cloned().unwrap_or_default(),
                                            metrics.font,
                                            mix(text_off, text_on, k),
                                            &font,
                                        );
                                        paint_text(&line, &b, TextAlign::Left, window, cx);
                                    }
                                }
                            }
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let seg_at = move |p: Point<f32>| {
                            let (x, y) = (p.x - metrics.ring(), p.y - metrics.ring());
                            let i = (x / metrics.segment).floor();
                            (x >= 0.
                                && y >= 0.
                                && y <= metrics.height
                                && i >= 0.
                                && (i as usize) < n)
                                .then_some(i as usize)
                        };
                        wire(
                            window,
                            hitbox,
                            bounds,
                            &paint_state,
                            cx,
                            move |p| seg_at(p).map(SegmentedInput::Press),
                            |_| None,
                            move |p| {
                                Some(
                                    seg_at(p)
                                        .map_or(SegmentedInput::Cancel, SegmentedInput::Release),
                                )
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

impl ChoiceState<SegmentedModel> {
    /// A segmented control state of `n` segments on `value`, on the live clock.
    pub fn segmented(n: usize, value: usize, cx: &mut Context<Self>) -> Self {
        Self::new(|t| SegmentedModel::new(n, value, t), cx)
    }
}
