// Written for Parallax to the owner's baseline, reusing banner.rs's rules (a status strip announced politely, its
// colours from the status row). Changed: the strip grows from zero height with ease-out (the content below makes
// room, nothing overlaps), its icon and text settle 60 ms later (Overlap: body first, details a beat later), the
// exit is 20% faster and its details go first; the dismiss target is a 44 px square with a drawn cross.
// Dropped: banner.rs's action button and title/description split (one message line here).

//! The generic banner: a full-width status strip with an icon, one line of message and a dismiss button.

use crate::i18n::{Text, text};
use gpui::{
    App, Bounds, ContentMask, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, accesskit::Live as AriaLive, canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::feedback::{
    EXIT_RATIO, Eased, Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, cap_box,
    contrast, dev, even, even_const, fill_part, frame_of, ink_on, keep_moving, paint_cap,
    paint_named, rect, rule, shape, spring_for, steps, tol_half,
};
use crate::icons::feedback::status_icon;
use crate::theme_feedback::Status;

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerBase {
    /// The shared grid.
    pub grid: Grid,
    /// Message size, px (the owner's body 14).
    pub font: f32,
    /// Details' start lag on the way in, s (Overlap: 30–120 ms).
    pub detail_lag: f64,
    /// The press scale of the dismiss glyph (Encouraged #4).
    pub press_scale: f32,
}

impl BannerBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        font: 14.,
        detail_lag: 0.06,
        press_scale: 0.97,
    };
}

impl Default for BannerBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerMetrics {
    /// The base numbers.
    pub base: BannerBase,
    /// Strip height: T = 44, one line plus the dismiss target.
    pub height: f32,
    /// Message size: 14.
    pub font: f32,
    /// One text row: even(font·√2) = 20; also the icon's side.
    pub row: f32,
    /// Side padding and the gap from icon to text: (T − row) / 2 = 12.
    pub pad: f32,
    /// The strip's corner radius: 4u = 8.
    pub radius: f32,
    /// The cross's side: even(row / φ) = 12.
    pub glyph: f32,
    /// The cross's stroke: u = 2.
    pub stroke: f32,
    /// Focus ring: its inset from the strip's end and its width: 2u = 4 and u = 2.
    pub ring_inset: f32,
    /// Focus ring width.
    pub ring_w: f32,
}

impl BannerMetrics {
    /// Every size from `b`.
    pub const fn derive(b: BannerBase) -> Self {
        let row = even_const(b.font * b.grid.line);
        Self {
            base: b,
            height: b.grid.target,
            font: b.font,
            row,
            pad: (b.grid.target - row) / 2.,
            radius: 4. * b.grid.u,
            glyph: even_const(row / b.grid.phi),
            stroke: b.grid.u,
            ring_inset: 2. * b.grid.u,
            ring_w: b.grid.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(BannerBase::DEFAULT);
}

impl Default for BannerMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerTuning {
    /// Growing, s: Material medium, ease-out.
    pub enter: f64,
    /// Shrinking, s: 20% faster.
    pub exit: f64,
    /// Details' lag on the way in, s.
    pub detail_lag: f64,
    /// The press spring: (ω², 2ζω).
    pub press: (f32, f32),
}

impl BannerTuning {
    /// The feel from `m`.
    pub fn derive(m: &BannerMetrics) -> Self {
        let enter = f64::from(m.base.grid.medium);
        Self {
            enter,
            exit: enter * EXIT_RATIO,
            detail_lag: m.base.detail_lag,
            press: spring_for(1., 0.2),
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&BannerMetrics::DESIGN)
    }
}

impl Default for BannerTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_banner`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticBannerTokens {
    /// Sizes.
    pub metrics: BannerMetrics,
    /// The feel.
    pub tuning: BannerTuning,
}

/// The geometry table.
pub fn geometry(m: &BannerMetrics, t: &BannerTuning) -> Vec<Rule> {
    let g = &m.base.grid;
    tol_half(vec![
        rule(
            "base",
            "u (grid unit)",
            g.u,
            "u = 2",
            "Pixel grid: an even unit puts half of any multiple on a whole pixel at 1x.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "banner",
            "height",
            m.height,
            "h = T = 44",
            "Fitts: the strip is as tall as the touch target its dismiss button needs; one text line fits with a 12 px inset.",
            When::RestAtMax,
            Measure::Height("banner"),
        ),
        rule(
            "banner",
            "radius",
            m.radius,
            "r = 4u = 8",
            "Material's small corner is 4, iOS grouped rows 10: 8 on the grid. Not a pill (Avoid #1); no border (Avoid #8).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "icon",
            "icon side",
            m.row,
            "even(14 · √2) = 20",
            "One text row: the icon is as tall as the line it sits on.",
            When::RestAtMax,
            Measure::Width("icon"),
        ),
        rule(
            "icon",
            "icon inset",
            m.pad,
            "(T − row) / 2 = 12",
            "Centred on the strip's height; the same 12 px is the side padding.",
            When::RestAtMax,
            Measure::Distance(("banner", Side::Left), ("icon", Side::Left)),
        ),
        rule(
            "banner",
            "size constant across phases",
            m.height,
            "w, h identical once shown, whatever the status or message",
            "Owner's rule: a widget never changes size with its state. Status changes crossfade colour and icon inside the fixed slot (no move); only showing and hiding grow the strip, from what is on screen.",
            When::RestAtMax,
            Measure::Height("banner"),
        ),
        rule(
            "icon",
            "icon slot centre constant",
            0.,
            "icon_cy − slot_cy = 0 in every frame",
            "Both status icons are drawn in the one 20 px slot, centred on the strip's full-height line, so the icon does not move while the strip grows or the status changes. The slot is the strip's final box (measured in every frame).",
            When::Always,
            Measure::Distance(("slot", Side::CentreY), ("icon", Side::CentreY)),
        ),
        rule(
            "icon",
            "icon centred",
            0.,
            "icon_cy − banner_cy = 0",
            "One centre line for the strip.",
            When::RestAtMax,
            Measure::Distance(("banner", Side::CentreY), ("icon", Side::CentreY)),
        ),
        rule(
            "text",
            "gap",
            m.pad,
            "gap = pad = 12",
            "One rhythm: the icon-to-text gap equals the side padding.",
            When::RestAtMax,
            Measure::Distance(("icon", Side::Right), ("text", Side::Left)),
        ),
        rule(
            "text",
            "text row",
            m.row,
            "even(font · √2) = 20",
            "The line box the text is shaped in (inside the 1.3–1.5 band, an even pixel); the measured part below is its cap box.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "text",
            "cap centred",
            0.,
            "cap_cy − slot_cy = 0 (±0.5)",
            "Optical centring on the cap height, not the line box (as the Button): the baseline lands on a whole pixel half a cap below the centre line, so within half a pixel.",
            When::Always,
            Measure::Distance(("slot", Side::CentreY), ("text", Side::CentreY)),
        ),
        rule(
            "dismiss",
            "dismiss target",
            g.target,
            "T = 44",
            "Fitts; HIG 44 pt, Material 48 dp, WCAG 2.5.8. A full-height square at the end.",
            When::RestAtMax,
            Measure::Width("dismiss"),
        ),
        rule(
            "dismiss",
            "dismiss at the end",
            0.,
            "banner_right − dismiss_right = 0",
            "Flush with the end edge: the target reaches the corner.",
            When::RestAtMax,
            Measure::Distance(("dismiss", Side::Right), ("banner", Side::Right)),
        ),
        rule(
            "glyph",
            "cross",
            m.glyph,
            "even(row / φ) = even(12.4)",
            "Golden ratio under the icon; even so it centres on a whole pixel.",
            When::RestAtMax,
            Measure::Width("glyph"),
        ),
        rule(
            "glyph",
            "cross centred",
            0.,
            "glyph_c − dismiss_c = 0",
            "Centred in its target, both ways.",
            When::RestAtMax,
            Measure::Distance(("dismiss", Side::CentreX), ("glyph", Side::CentreX)),
        ),
        rule(
            "glyph",
            "cross centred down",
            0.,
            "glyph_cy − dismiss_cy = 0",
            "As across.",
            When::RestAtMax,
            Measure::Distance(("dismiss", Side::CentreY), ("glyph", Side::CentreY)),
        ),
        rule(
            "glyph",
            "stroke",
            m.stroke,
            "u = 2",
            "The icon set's one stroke weight.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "ring",
            "focus ring",
            m.ring_w,
            "width u, inset 2u; radius = r − inset",
            "Keyboard focus only (WCAG 2.4.7). Concentric with the strip's corner.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "enter",
            t.enter as f32,
            "0.3 s, ease-out",
            "Owner's Encouraged #1; Material medium duration. The strip grows from zero height, pushing content, not covering it.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "exit",
            t.exit as f32,
            "0.8 × enter = 0.24 s",
            "Exits about 20% faster (Encouraged #1); its details leave in half that time, first.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "detail lag",
            t.detail_lag as f32,
            "60 ms",
            "Overlap: the body moves first, the icon and text settle a beat later (30–120 ms staggers).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "press",
            m.base.press_scale,
            "scale 0.97",
            "Owner's Encouraged #4: the cross shrinks on press, a critically damped spring (200 ms).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "interrupt",
            0.,
            "retargets from the value on screen",
            "A hide during the grow reverses from the current height: nothing jumps.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            g.text_contrast,
            "fill: status row; ink: its foreground, else the higher of background/foreground",
            "WCAG 1.4.3 text 4.5:1; solid roles (Avoid #7). Disabled uses muted roles.",
            When::Spec,
            Measure::None,
        ),
    ])
}

/// Whether `rule` holds now: the strip fully shown and still.
pub fn applies(rule: &Rule, model: &BannerModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && !model.shown,
        When::RestAtMax => rest && model.shown,
        When::Shown | When::Spec => false,
    }
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BannerInput {
    /// Show or hide.
    Show(bool),
    /// The dismiss target is pressed or let go.
    Press(bool),
    /// The status changes: colour and icon crossfade in place; the strip keeps its size.
    Status(Status),
}

/// The banner's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct BannerModel {
    /// The feel.
    pub tuning: BannerTuning,
    /// The clock time reached.
    pub time: f64,
    /// Whether it is (becoming) shown.
    pub shown: bool,
    /// The strip's height as a fraction of full.
    pub body: Eased,
    /// The icon and text's presence.
    pub detail: Eased,
    /// Whether the dismiss target is held.
    pub pressed: bool,
    /// The cross's press: 0 at rest, 1 pressed.
    pub press: SpringState,
    /// The status shown, and the one it is leaving.
    pub kind: Status,
    /// The status before the last change.
    pub was: Status,
    /// 0 the previous status, 1 the current one.
    pub swap: Eased,
}

impl BannerModel {
    /// At rest shown or hidden, at time `t`.
    pub fn new(shown: bool, t: f64) -> Self {
        let v = f32::from(u8::from(shown));
        Self {
            tuning: BannerTuning::calm(),
            time: t,
            shown,
            body: Eased::rest(v),
            detail: Eased::rest(v),
            pressed: false,
            press: SpringState { x: 0., v: 0. },
            kind: Status::Info,
            was: Status::Info,
            swap: Eased::rest(1.),
        }
    }
}

impl Motion for BannerModel {
    type Input = BannerInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        let (to, (k, c)) = (f32::from(u8::from(self.pressed)), self.tuning.press);
        let (mut time, mut press) = (self.time, self.press);
        steps(&mut time, t, |dt| {
            spring_step(&mut press, to, k, c, dt);
        });
        (self.time, self.press) = (time, press);
    }

    fn apply(&mut self, timed: Timed<BannerInput>) {
        self.advance_to(timed.t);
        let (t, tuning) = (self.time, self.tuning);
        match timed.input {
            BannerInput::Show(shown) if shown != self.shown => {
                self.shown = shown;
                match shown {
                    true => {
                        self.body.retarget(t, 1., tuning.enter);
                        self.detail.retarget(t, 1., tuning.enter);
                        // Details wait a beat: they start later than the body.
                        self.detail.delay_until(t + tuning.detail_lag);
                    }
                    false => {
                        self.body.retarget(t, 0., tuning.exit);
                        self.detail.retarget(t, 0., tuning.exit / 2.);
                    }
                }
            }
            BannerInput::Show(_) => {}
            BannerInput::Press(pressed) => self.pressed = pressed,
            BannerInput::Status(kind) if kind != self.kind => {
                // From what is on screen: a change mid-swap starts again from the colour now shown.
                self.was = if self.swap.at(t) < 0.5 {
                    self.was
                } else {
                    self.kind
                };
                self.kind = kind;
                self.swap = Eased {
                    from: 0.,
                    v: 0.,
                    to: 1.,
                    t0: t,
                    dur: tuning.enter,
                };
            }
            BannerInput::Status(_) => {}
        }
    }

    fn moving(&self) -> bool {
        let to = f32::from(u8::from(self.pressed));
        !(self.body.done(self.time)
            && self.detail.done(self.time)
            && self.swap.done(self.time)
            && self.press.v == 0.
            && self.press.x == to)
    }
}

/// What [`banner_parts`] needs.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The strip's top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The strip's width, logical px.
    pub width: f32,
    /// The message's width, logical px.
    pub text_width: f32,
    /// The font's cap height at the message size, logical px.
    pub cap: f32,
    /// Whether the focus ring shows.
    pub ring: bool,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: BannerMetrics,
}

/// The parts, device px. The strip's height is the body's fraction of full; the content keeps its place, revealed as
/// the strip grows; each detail part's opacity is the detail's presence (0 hides it from the rules).
pub fn banner_parts(model: &BannerModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let t = model.time;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let (w, full) = (dev(frame.width * s), even(m.height * s));
    let h = dev(model.body.frac(t) * full);
    let (row, pad, target) = (even(m.row * s), dev(m.pad * s), even(m.height * s));
    let detail = model.detail.frac(t);
    let cy = oy + full / 2.;
    let (cap_top, cap_h) = cap_box(cy, frame.cap, s);
    let glyph = even(m.glyph * s);
    let inset = dev(m.ring_inset * s);
    vec![
        Part {
            name: "banner",
            bounds: rect(ox, oy, w, h),
            opacity: f32::from(u8::from(h > 0.)),
        },
        Part {
            name: "icon",
            bounds: rect(ox + pad, cy - row / 2., row, row),
            opacity: detail,
        },
        Part {
            name: "slot",
            bounds: rect(ox, oy, w, full),
            opacity: f32::from(u8::from(h > 0.)),
        },
        Part {
            name: "text",
            bounds: rect(
                ox + pad + row + pad,
                cap_top,
                dev(frame.text_width * s),
                cap_h,
            ),
            opacity: detail,
        },
        Part {
            name: "dismiss",
            bounds: rect(ox + w - target, oy, target, target),
            opacity: f32::from(u8::from(h > 0.)),
        },
        Part {
            name: "glyph",
            bounds: rect(
                ox + w - target / 2. - glyph / 2.,
                cy - glyph / 2.,
                glyph,
                glyph,
            ),
            opacity: detail,
        },
        Part {
            name: "ring",
            bounds: rect(
                ox + w - target + inset,
                oy + inset,
                target - 2. * inset,
                target - 2. * inset,
            ),
            opacity: if frame.ring && h > 0. { 1. } else { 0. },
        },
    ]
}

/// The strip's colours and icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The strip.
    pub fill: Hsla,
    /// The icon, text and cross.
    pub ink: Hsla,
}

impl Paints {
    /// From the theme's status row, enabled or disabled.
    pub fn of(cx: &App, status: Status, disabled: bool, min_text: f32) -> Self {
        let c = cx.theme().colors;
        let row = cx.theme().feedback.status.of(status);
        match disabled {
            false => Self {
                fill: row.fill,
                ink: if contrast(row.foreground, row.fill) >= min_text {
                    row.foreground
                } else {
                    ink_on(cx, row.fill)
                },
            },
            true => Self {
                fill: c.muted,
                ink: c.muted_foreground,
            },
        }
    }
}

impl Paints {
    /// The colours of `model`'s status, crossfaded from the previous one at `t`.
    pub fn of_model(cx: &App, model: &BannerModel, disabled: bool, min_text: f32) -> Self {
        let (a, b) = (
            Self::of(cx, model.was, disabled, min_text),
            Self::of(cx, model.kind, disabled, min_text),
        );
        let k = model.swap.frac(model.time);
        Self {
            fill: crate::feedback::mix(a.fill, b.fill, k),
            ink: crate::feedback::mix(a.ink, b.ink, k),
        }
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic banner element.
#[derive(IntoElement)]
pub struct ElasticBanner {
    state: Entity<Live<BannerModel>>,
    sizing: crate::Width,
    max_w: Option<f32>,
    message: SharedString,
    metrics: Option<BannerMetrics>,
    tuning: Option<BannerTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticBanner {
    /// A banner `width` px wide over `state`.
    pub fn new(state: &Entity<Live<BannerModel>>, width: f32) -> Self {
        Self {
            state: state.clone(),
            sizing: crate::Width::Fixed(width),
            max_w: None,
            message: "Your changes were saved".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// The message (one line, sentence case, no period: Avoid #18 and #20).
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = message.into();
        self
    }

    /// How it takes its width, over the width it was made with: `Width::Fill` fills its column
    /// (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.sizing = width;
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.max_w = Some(max);
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: BannerMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: BannerTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticBanner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_banner;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let (now, now_model) = state.update(cx, |s, _| {
            s.model.tuning = tuning;
            let now = s.clock.now();
            s.model.advance_to(now);
            (now, s.model.clone())
        });
        let (message, on_parts) = (self.message.clone(), self.on_parts);
        let id = state.entity_id();
        let focus: FocusHandle = window
            .use_keyed_state(("elastic-banner-focus", id), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let disabled = state.read(cx).disabled;
        let height = px(now_model.body.frac(now) * metrics.height);
        let (press_state, hide_state, key_state) = (state.clone(), state.clone(), state.clone());
        let ring_focus = focus.clone();
        let root = div()
            .id(("elastic-banner", id))
            .role(Role::Status)
            .aria_live(AriaLive::Polite)
            .aria_label(self.message.clone())
            .aria_hidden(!now_model.shown && now_model.body.done(now))
            .relative();
        // Its least width while filling: the side paddings and one target (T) of message.
        let min = 2. * metrics.pad + metrics.height;
        self.sizing
            .apply(root, min, min, self.max_w)
            .h(height)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let paints =
                            Paints::of_model(cx, &model, disabled, metrics.base.grid.text_contrast);
                        let line = shape(window, cx, &message, metrics.font, paints.ink);
                        let frame = Frame {
                            origin: bounds.origin,
                            width: f32::from(bounds.size.width),
                            text_width: f32::from(line.width),
                            cap: crate::feedback::cap_height(window, cx, metrics.font),
                            ring: ring_focus.is_focused(window) && window.last_input_was_keyboard(),
                            scale: s,
                            metrics,
                        };
                        let parts = banner_parts(&model, &frame);
                        let get = |name: &str| {
                            parts
                                .iter()
                                .find(|p| p.name == name)
                                .map(|p| (p.bounds, p.opacity))
                        };
                        let Some((strip, _)) = get("banner").filter(|(_, o)| *o > 0.) else {
                            if let Some(hook) = &on_parts {
                                hook(&parts, window, cx);
                            }
                            return;
                        };
                        fill_part(window, &strip, s, dev(metrics.radius * s), paints.fill);
                        let mask = ContentMask {
                            bounds: Bounds::new(
                                point(px(strip.origin.x / s), px(strip.origin.y / s)),
                                size(px(strip.size.width / s), px(strip.size.height / s)),
                            ),
                        };
                        window.with_content_mask(Some(mask), |window| {
                            let ink = |alpha: f32| {
                                let mut c = paints.ink;
                                c.a *= alpha;
                                c
                            };
                            if let Some((b, a)) = get("icon").filter(|(_, o)| *o > 0.) {
                                // Both icons share the one slot and crossfade in it.
                                let k = model.swap.frac(model.time);
                                if k < 1. {
                                    paint_named(
                                        window,
                                        cx,
                                        status_icon(model.was),
                                        &b,
                                        s,
                                        ink(a * (1. - k)),
                                    );
                                }
                                paint_named(window, cx, status_icon(model.kind), &b, s, ink(a * k));
                            }
                            if let Some((b, a)) = get("text").filter(|(_, o)| *o > 0.) {
                                let line = shape(window, cx, &message, metrics.font, ink(a));
                                paint_cap(window, cx, &line, &b, s);
                            }
                            if let Some((b, a)) = get("glyph").filter(|(_, o)| *o > 0.) {
                                // The cross shrinks about its centre while pressed.
                                let k = 1.
                                    - (1. - metrics.base.press_scale) * model.press.x.clamp(0., 1.);
                                let side = b.size.width * k;
                                let at = Bounds::new(
                                    point(
                                        b.origin.x + (b.size.width - side) / 2.,
                                        b.origin.y + (b.size.height - side) / 2.,
                                    ),
                                    size(side, side),
                                );
                                paint_named(window, cx, "x", &at, s, ink(a));
                            }
                            if let Some((b, _)) = get("ring").filter(|(_, o)| *o > 0.) {
                                let r = dev((metrics.radius - metrics.ring_inset).max(0.) * s);
                                window.paint_quad(gpui::quad(
                                    crate::feedback::logical(&b, s),
                                    gpui::Corners::all(px(r / s)),
                                    gpui::transparent_black(),
                                    gpui::Edges::all(px(dev(metrics.ring_w * s) / s)),
                                    paints.ink,
                                    gpui::BorderStyle::Solid,
                                ));
                            }
                        });
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .size_full(),
            )
            .child(
                // The dismiss target as a real button: focus, keys, click and the accessibility node.
                div()
                    .id(("elastic-banner-dismiss", id))
                    .track_focus(&focus)
                    .role(Role::Button)
                    .aria_label(text(Text::Dismiss))
                    .aria_disabled(disabled)
                    .absolute()
                    .top_0()
                    .right_0()
                    .size(px(metrics.height))
                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                        press_state.update(cx, |s, cx| s.input(BannerInput::Press(true), cx));
                    })
                    .on_click(move |_, _, cx| {
                        hide_state.update(cx, |s, cx| {
                            s.input(BannerInput::Press(false), cx);
                            s.input(BannerInput::Show(false), cx);
                        });
                    })
                    .on_key_down(move |event, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter" | "escape") {
                            key_state.update(cx, |s, cx| s.input(BannerInput::Show(false), cx));
                            cx.stop_propagation();
                        }
                    }),
            )
    }
}
