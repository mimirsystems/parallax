// After the owner's .ur-card surface (a raised panel, no border) and Flutter's card.dart elevation, calmer: depth
// comes from the shadow and the surface role only (the owner's Avoid #8), and a press sinks the card by easing its
// shadow out and its fill to the next role, never by a border or an opacity.

//! The generic card: a raised surface whose corner radius is concentric with its content's.

use crate::i18n::{Text, text};
use gpui::{
    AnyElement, App, BoxShadow, Entity, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::{
    ActiveTheme as _,
    surface::{Child, SurfaceTier},
};

/// The card's sizes: every field derives from [`Base`] ([`CardMetrics::derive`]); its row in [`geometry`] says how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardMetrics {
    /// The base numbers.
    pub base: Base,
    /// The inset between the card's edge and its content: 8u = 16.
    pub pad: f32,
    /// The content's corner radius: 4u = 8.
    pub inner_r: f32,
}

impl CardMetrics {
    /// Every size from `b`.
    pub const fn derive(b: Base) -> Self {
        Self {
            base: b,
            pad: 8. * b.u,
            inner_r: 4. * b.u,
        }
    }

    /// The owner's design, derived from [`Base::DEFAULT`].
    pub const DESIGN: Self = Self::derive(Base::DEFAULT);

    /// The card's corner radius: inner + inset (concentric, structural).
    pub fn radius(&self) -> f32 {
        self.inner_r + self.pad
    }

    /// Its least width while filling: the inset on both sides and one target (T) of content.
    pub fn min_width(&self) -> f32 {
        2. * self.pad + self.base.target
    }
}

impl Default for CardMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The card's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardTuning {
    /// The press spring (ω², 2ζω): ζ = 1, settles in 0.2 s.
    pub press: (f32, f32),
    /// How much of the shadow a full press takes away: 0.5 (one elevation level: the shadow tightens, it does not go).
    pub sink: f32,
    /// How far a full press moves the fill toward the darker role: 0.5 (slightly, never a flash).
    pub darken: f32,
}

impl CardTuning {
    /// The feel from `m`.
    pub fn derive(m: &CardMetrics) -> Self {
        Self {
            press: spring_for(m.base.zeta, m.base.settle_time * 2. / 3.),
            sink: 0.5,
            darken: 0.5,
        }
    }
}

impl Default for CardTuning {
    fn default() -> Self {
        Self::derive(&CardMetrics::DESIGN)
    }
}

/// The card's defaults in the theme (`theme.parts.containers.card`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CardTokens {
    /// Sizes.
    pub metrics: CardMetrics,
    /// The feel.
    pub tuning: CardTuning,
}

/// The card's geometry table. Add a row per new dimension; the harness shows, compares and measures them.
pub fn geometry(m: &CardMetrics, t: &CardTuning) -> Vec<Rule> {
    let mut rows = vec![
        rule(
            "base",
            "u (grid unit)",
            m.base.u,
            "u = 2",
            "Pixel grid: an even unit keeps half of any multiple on a whole pixel.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "inset",
            m.pad,
            "pad = 8u",
            "Apple HIG and Material both inset content 16 px from a card's edge; a multiple of the grid unit.",
            When::Always,
            Measure::Distance(("card", Side::Left), ("inner", Side::Left)),
        ),
        rule(
            "card",
            "inset (right)",
            m.pad,
            "card_right − inner_right = pad",
            "Equal inset on every side.",
            When::Always,
            Measure::Distance(("inner", Side::Right), ("card", Side::Right)),
        ),
        rule(
            "card",
            "inset (top)",
            m.pad,
            "inner_top − card_top = pad",
            "Equal inset on every side.",
            When::Always,
            Measure::Distance(("card", Side::Top), ("inner", Side::Top)),
        ),
        rule(
            "card",
            "inset (bottom)",
            m.pad,
            "card_bottom − inner_bottom = pad",
            "Equal inset on every side.",
            When::Always,
            Measure::Distance(("inner", Side::Bottom), ("card", Side::Bottom)),
        ),
        rule(
            "inner",
            "content radius",
            m.inner_r,
            "inner_r = 4u",
            "The radius of what the card holds (media, a well): a half-target-ish 8 px, the common small radius.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "card radius",
            m.radius(),
            "card_r = inner_r + pad",
            "Concentric radii: the card's curve runs parallel to its content's (outer = inner + inset). Owner's Avoid #16: a plain arc, no squircle.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "card",
            "border",
            0.,
            "none",
            "Owner's Avoid #8: depth is the shadow and the surface role, never a border.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "press ω², 2ζω",
            t.press.0,
            "ζ = 1, t = 0.2 s",
            "Owner's Encouraged #13: no bounce. The 0.97 press feel done through depth, as there is no transform: the elevation drops a level and the fill darkens slightly. No border, no glow, no outline on press.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "sink",
            t.sink,
            "shadow × (1 − sink · press)",
            "One elevation level: the shadow tightens (blur and offset × 0.5, colour × 0.5) and is still there. Morph, not teleport.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "darken",
            t.darken,
            "mix(surface, darker role, 0.5 · press)",
            "A solid role mix (Avoid #7: no opacity), the darkest of background, muted and secondary; slight.",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.push(ring_rule(&m.base));
    tolerate(rows)
}

/// The card's motion: only a press, as a spring.
#[derive(Clone, Debug, PartialEq)]
pub struct CardModel {
    /// The feel.
    pub tuning: CardTuning,
    /// The clock time reached.
    pub time: f64,
    /// A pointer is down.
    pub down: bool,
    /// Seconds a key press still holds the card down (0: none).
    pub key_hold: f32,
    /// 0 raised, 1 pressed.
    pub press: SpringState,
}

impl CardModel {
    /// Raised, at time `t`.
    pub fn new(t: f64) -> Self {
        Self {
            tuning: CardTuning::default(),
            time: t,
            down: false,
            key_hold: 0.,
            press: SpringState { x: 0., v: 0. },
        }
    }
}

impl Motion for CardModel {
    type Own = bool;
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        // A key press holds the card down for a beat, then lets go, as a tap would.
        if self.key_hold > 0. {
            self.key_hold -= dt;
            if self.key_hold <= 0. {
                self.down = false;
            }
        }
        let (k, c) = self.tuning.press;
        spring_step(&mut self.press, f32::from(u8::from(self.down)), k, c, dt);
    }
    fn input(&mut self, input: Act<bool>) {
        match input {
            Act::Own(true) => {
                self.down = true;
                self.key_hold = 0.12;
            }
            Act::Ptr(Ptr::Down(..)) => {
                self.down = true;
                self.key_hold = 0.;
            }
            Act::Ptr(Ptr::Up | Ptr::Leave) | Act::Own(false) => self.down = false,
            Act::Ptr(Ptr::Move(..) | Ptr::Wheel(..)) => {}
        }
    }
    fn moving(&self) -> bool {
        self.key_hold > 0.
            || !(self.press.v == 0. && self.press.x == f32::from(u8::from(self.down)))
    }
    fn held(&self) -> bool {
        self.down
    }
    fn released(&mut self) {
        self.down = false;
        self.key_hold = 0.;
    }
    fn key(&self, key: &str) -> Option<bool> {
        matches!(key, "enter" | "space").then_some(true)
    }
}

/// The card's parts from its drawn bounds (logical px) at `scale`: whole device pixels.
pub fn card_parts(bounds: gpui::Bounds<gpui::Pixels>, scale: f32, m: &CardMetrics) -> Vec<Part> {
    let (x, y) = (
        dev(f32::from(bounds.origin.x) * scale),
        dev(f32::from(bounds.origin.y) * scale),
    );
    let (w, h) = (
        dev(f32::from(bounds.size.width) * scale),
        dev(f32::from(bounds.size.height) * scale),
    );
    let pad = dev(m.pad * scale);
    vec![
        Part {
            name: "card",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "inner",
            bounds: rect(x + pad, y + pad, w - 2. * pad, h - 2. * pad),
            opacity: 1.,
        },
    ]
}

/// The elevation: the theme's small shadow, eased out by a press.
fn shadow_of(cx: &App, press: f32, sink: f32) -> Vec<BoxShadow> {
    let k = 1. - sink * press;
    cx.theme()
        .shadow
        .sm
        .iter()
        .map(|s| BoxShadow {
            color: gpui::hsla(s.color.h, s.color.s, s.color.l, s.color.a * k),
            blur_radius: s.blur_radius * k,
            offset: gpui::point(s.offset.x * k, s.offset.y * k),
            ..*s
        })
        .collect()
}

/// The generic card element: children inside a raised surface. Press shows when `pressable`.
#[derive(IntoElement)]
pub struct ElasticCard {
    state: Entity<ContainerState<CardModel>>,
    width: crate::Width,
    max_w: Option<f32>,
    label: SharedString,
    pressable: bool,
    metrics: Option<CardMetrics>,
    tuning: Option<CardTuning>,
    on_parts: Option<PartsHook>,
    children: Vec<Child>,
    tier: SurfaceTier,
}

impl ElasticCard {
    /// A card over `state`, filling its column (the owner's design at 320 px in a 320 px column).
    pub fn new(state: &Entity<ContainerState<CardModel>>) -> Self {
        Self {
            state: state.clone(),
            width: crate::Width::Fill,
            max_w: None,
            label: text(Text::Card).into(),
            pressable: false,
            metrics: None,
            tuning: None,
            on_parts: None,
            children: Vec::new(),
            tier: SurfaceTier::Ground,
        }
    }
    /// The tier the card sits on; it paints the next one up, and controls inside take `tier.up()`
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }
    /// Content built when the card renders, given the tier inside it (`tier.up()`): hand it to the controls.
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(SurfaceTier, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.children.push(Child::on_tier(content));
        self
    }
    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, m: CardMetrics) -> Self {
        self.metrics = Some(m);
        self
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: CardTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// The width, logical px: fixed, over filling the column.
    pub fn width(mut self, w: f32) -> Self {
        self.width = crate::Width::Fixed(w);
        self
    }
    /// How it takes its width, over filling the column.
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.width = width;
        self
    }
    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }
    /// The accessible label.
    pub fn label(mut self, l: impl Into<SharedString>) -> Self {
        self.label = l.into();
        self
    }
    /// Whether a press shows.
    pub fn pressable(mut self, p: bool) -> Self {
        self.pressable = p;
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl ParentElement for ElasticCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements.into_iter().map(Child::Built));
    }
}

impl RenderOnce for ElasticCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let inner = self.tier.up();
        let children: Vec<AnyElement> = self
            .children
            .into_iter()
            .map(|child| child.build(inner, window, cx))
            .collect();
        let tokens = cx.theme().parts.containers.card;
        let m = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let dis = state.read(cx).disabled;
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            if !self.pressable || dis {
                s.model.down = false;
            }
        });
        let press = state.read(cx).model.press.x;
        // The card's ground is the tier above the one it sits on.
        let c = cx.theme().colors_on(inner);
        let shadow = if dis {
            Vec::new()
        } else {
            shadow_of(cx, press, tuning.sink)
        };
        let probe_state = state.clone();
        let hook = self.on_parts;
        let focus = state.read(cx).focus.clone();
        let pressable = self.pressable;
        // The fill sinks toward the darkest of the page roles, by a solid role mix (never opacity, never a glow).
        let sunk = [c.background, c.muted, c.secondary]
            .into_iter()
            .fold(c.surface, |a, b| if b.l < a.l { b } else { a });
        let surface = if dis {
            c.muted
        } else {
            mix(c.surface, sunk, press * tuning.darken)
        };
        let base = m.base;
        let card_r = m.radius();
        let ring_state = state.clone();
        let key_state = state.clone();
        let d = div()
            .id(("elastic-card", state.entity_id()))
            .role(if self.pressable {
                Role::Button
            } else {
                Role::Group
            })
            .aria_disabled(dis)
            .aria_label(self.label)
            .relative();
        // Hugging (by choice): its least width; content wider than that overflows as in any fixed box.
        let d = self
            .width
            .apply(d, m.min_width(), m.min_width(), self.max_w)
            .p(px(m.pad))
            .rounded(px(m.radius()))
            .on_key_down(move |event: &gpui::KeyDownEvent, _, cx| {
                let own = key_state.read(cx).model.key(event.keystroke.key.as_str());
                if let Some(own) = own {
                    key_state.update(cx, |s, cx| s.send(Act::Own(own), cx));
                    cx.stop_propagation();
                }
            })
            .bg(surface)
            .shadow(shadow)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(canvas_surface(
                        &probe_state,
                        hook,
                        move |_, bounds, scale, _, _| card_parts(bounds, scale, &m),
                    )),
            )
            .children(children)
            .child(ring_overlay(
                &ring_state,
                base,
                "card",
                card_r,
                move |_, b, s| card_parts(b, s, &m),
            ));
        // Only a pressable card takes focus.
        if pressable { d.track_focus(&focus) } else { d }
    }
}
