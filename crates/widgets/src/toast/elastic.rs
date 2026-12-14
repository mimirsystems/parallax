// Dismiss rules ported from flutter/flutter packages/flutter/lib/src/widgets/dismissible.dart @ 3.50.1
// (`_kDismissThreshold` 0.4 of the width, `_kMinFlingVelocity` 700 px/s). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE. The rubber band is the owner's touch physics
// (parallax_motion::touch_physics::band). Written for Parallax to the owner's baseline, reusing toast.rs's rules (a
// status polite or assertive, an inverse card). Changed: it rises from the edge with ease-out and leaves 20% faster;
// a swipe follows the finger, resists with a rubber band against the way out, and either flings out or springs home.
// Dropped: toast.rs's stack, actions, auto-dismiss timers and placement (the app owns them; this is the card).

//! The generic toast: an inverse card with a status icon and one line of message. It rises from the edge, can be
//! swiped away, and keeps one size in every phase ([`ToastModel`]).

use gpui::{
    App, Bounds, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, TouchDragKind, Window,
    accesskit::Live as AriaLive, canvas, div, px,
};
use parallax_motion::touch_physics::{SpringState, band, spring_step};

use crate::ActiveTheme as _;
use crate::feedback::{
    EXIT_RATIO, Eased, Grid, Live, Measure, Motion, Part, Rule, STEP, Side, Timed, When, cap_box,
    contrast, dev, even, even_const, fill_part, frame_of, ink_on, keep_moving, mix, on_surface,
    paint_cap, paint_named, rect, rule, shape, spring_for, tol_half,
};
use crate::icons::feedback::status_icon;
use crate::theme_feedback::Status;
use crate::{TouchPointer, on_touch_pointer};

/// The base numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastBase {
    /// The shared grid.
    pub grid: Grid,
    /// Message size, px (the owner's body 14).
    pub font: f32,
    /// A swipe past this share of the width dismisses (Flutter `_kDismissThreshold`).
    pub dismiss_at: f32,
    /// A release faster than this dismisses, px/s (Flutter `_kMinFlingVelocity`).
    pub fling: f32,
}

impl ToastBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        font: 14.,
        dismiss_at: 0.4,
        fling: 700.,
    };
}

impl Default for ToastBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastMetrics {
    /// The base numbers.
    pub base: ToastBase,
    /// Card width: 344 (Material's snackbar minimum).
    pub width: f32,
    /// Card height: T + 2u = 48 (Material's one-line snackbar).
    pub height: f32,
    /// One text row, also the icon's side: even(font · √2) = 20.
    pub row: f32,
    /// Inset on the icon's top, bottom and start, and the icon-to-text gap: (height − row) / 2 = 14.
    pub inset: f32,
    /// The corner radius: 4u = 8.
    pub radius: f32,
    /// The icon's stroke: u = 2.
    pub stroke: f32,
    /// The distance to the edge it rises from: 8u = 16.
    pub margin: f32,
    /// The rubber band's reach against the way out: T = 44.
    pub band: f32,
    /// Focus ring: gap and width, 2u and u.
    pub ring_gap: f32,
    /// Focus ring width.
    pub ring_w: f32,
}

impl ToastMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ToastBase) -> Self {
        let g = b.grid;
        let row = even_const(b.font * g.line);
        let height = g.target + 2. * g.u;
        Self {
            base: b,
            width: 344.,
            height,
            row,
            inset: (height - row) / 2.,
            radius: 4. * g.u,
            stroke: g.u,
            margin: 8. * g.u,
            band: g.target,
            ring_gap: 2. * g.u,
            ring_w: g.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(ToastBase::DEFAULT);

    /// How far the card travels to leave: its height and the margin to the edge.
    pub fn slide(&self) -> f32 {
        self.height + self.margin
    }
}

impl Default for ToastMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastTuning {
    /// Rising, s: Material medium, ease-out.
    pub enter: f64,
    /// Leaving, s: 20% faster.
    pub exit: f64,
    /// The spring home after a short swipe: (ω², 2ζω).
    pub home: (f32, f32),
    /// Pointer travel before the finger owns the card, px: u.
    pub slop: f32,
}

impl ToastTuning {
    /// The feel from `m`.
    pub fn derive(m: &ToastMetrics) -> Self {
        let enter = f64::from(m.base.grid.medium);
        Self {
            enter,
            exit: enter * EXIT_RATIO,
            home: spring_for(1., m.base.grid.medium),
            slop: m.base.grid.u,
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&ToastMetrics::DESIGN)
    }
}

impl Default for ToastTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_toast`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticToastTokens {
    /// Sizes.
    pub metrics: ToastMetrics,
    /// The feel.
    pub tuning: ToastTuning,
}

/// The geometry table.
pub fn geometry(m: &ToastMetrics, t: &ToastTuning) -> Vec<Rule> {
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
            "toast",
            "width",
            m.width,
            "344",
            "Material's snackbar minimum width; the card is this wide in every phase.",
            When::Always,
            Measure::Width("toast"),
        ),
        rule(
            "toast",
            "height",
            m.height,
            "T + 2u = 48",
            "Material's one-line snackbar is 48; one grid step over the touch target. Constant in every frame: the owner's rule that a widget never changes size with its state.",
            When::Always,
            Measure::Height("toast"),
        ),
        rule(
            "toast",
            "size constant across phases",
            m.height,
            "w, h identical rising, resting, swiped, leaving, whatever the status",
            "Status and message change inside the fixed card; the card only moves.",
            When::Always,
            Measure::Height("toast"),
        ),
        rule(
            "toast",
            "radius",
            m.radius,
            "r = 4u = 8",
            "As the banner. Not a pill (Avoid #1); no border (Avoid #8); no shadow: the inverse fill is the edge.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "icon",
            "icon side",
            m.row,
            "even(14 · √2) = 20",
            "One text row.",
            When::Always,
            Measure::Width("icon"),
        ),
        rule(
            "icon",
            "icon inset at the start",
            m.inset,
            "(h − row) / 2 = 14",
            "Equal to the inset above and below it: the icon sits in a square slot.",
            When::Always,
            Measure::Distance(("toast", Side::Left), ("icon", Side::Left)),
        ),
        rule(
            "icon",
            "icon inset above",
            m.inset,
            "(h − row) / 2",
            "Equal inset on the top.",
            When::Always,
            Measure::Distance(("toast", Side::Top), ("icon", Side::Top)),
        ),
        rule(
            "icon",
            "icon inset below",
            m.inset,
            "(h − row) / 2",
            "Equal inset below.",
            When::Always,
            Measure::Distance(("icon", Side::Bottom), ("toast", Side::Bottom)),
        ),
        rule(
            "icon",
            "icon slot centre constant",
            0.,
            "icon_cy − toast_cy = 0",
            "The status icons share one slot and crossfade in it.",
            When::Always,
            Measure::Distance(("toast", Side::CentreY), ("icon", Side::CentreY)),
        ),
        rule(
            "text",
            "gap",
            m.inset,
            "gap = inset = 14",
            "One rhythm: the icon-to-text gap equals the inset.",
            When::Always,
            Measure::Distance(("icon", Side::Right), ("text", Side::Left)),
        ),
        rule(
            "text",
            "cap centred",
            0.,
            "cap_cy − toast_cy = 0 (±0.5)",
            "Optical centring on the cap height, not the line box (as the Button): the baseline lands on a whole pixel half a cap below the centre line.",
            When::Always,
            Measure::Distance(("toast", Side::CentreY), ("text", Side::CentreY)),
        ),
        rule(
            "ring",
            "focus ring",
            m.ring_gap + m.ring_w,
            "toast_left − ring_left = 2u + u",
            "Keyboard focus only (WCAG 2.4.7); Escape dismisses, the single-key alternative to the swipe (WCAG 2.5.1).",
            When::Always,
            Measure::Distance(("ring", Side::Left), ("toast", Side::Left)),
        ),
        rule(
            "motion",
            "enter",
            t.enter as f32,
            "0.3 s, ease-out, from the edge",
            "Owner's Encouraged #1: Material medium duration; it travels height + margin (64) from below.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "exit",
            t.exit as f32,
            "0.8 × enter = 0.24 s",
            "Exits about 20% faster (Encouraged #1), also after a fling.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "dismiss at",
            m.base.dismiss_at,
            "0.4 of the width",
            "Flutter Dismissible's _kDismissThreshold.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "fling",
            m.base.fling,
            "700 px/s",
            "Flutter Dismissible's _kMinFlingVelocity: a quick flick dismisses before the threshold.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            m.band,
            "band(d, k = T = 44)",
            "Owner's Encouraged #19: dragging against the way out stretches with resistance, asymptote one touch target. Toward the way out the card follows the finger freely.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "home spring",
            t.home.0,
            "ζ = 1, t = 0.3 s",
            "A short swipe springs home with the release speed kept, no bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "drag slop",
            t.slop,
            "u = 2 px",
            "Flutter kPrecisePointerPanSlop 2.0; below it the release is a tap.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "contrast",
            g.text_contrast,
            "fill: foreground; ink: background (else the higher of the two); icon: status fill with ≥ 3:1 on the card, else ink",
            "WCAG 1.4.3 text 4.5:1, 1.4.11 icon 3:1; solid roles (Avoid #7).",
            When::Spec,
            Measure::None,
        ),
    ])
}

/// Whether `rule` holds now: the card is drawn.
pub fn applies(rule: &Rule, model: &ToastModel) -> bool {
    match rule.when {
        When::Always => model.visible(),
        When::Rest | When::RestAtMin | When::RestAtMax | When::Shown | When::Spec => false,
    }
}

/// Who moves the card sideways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// At rest or springing home.
    Rest,
    /// A pointer holds it: it follows `from + raw − press`, banded against the way out.
    Held {
        /// Where the pointer went down, px.
        press: f32,
        /// Where it is now, px.
        raw: f32,
        /// The card's offset when it went down, px.
        from: f32,
    },
    /// Flung out: the offset eases to the far side.
    Fling(Eased),
    /// Gone.
    Gone,
}

/// One input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToastInput {
    /// Rise from the edge.
    Show,
    /// Leave downward (the app's timer).
    Hide,
    /// A pointer went down at `raw` px.
    Press(f32),
    /// The held pointer moved to `raw` px.
    Move(f32),
    /// The pointer let go.
    Release,
    /// The status changes: colour and icon crossfade in place.
    Status(Status),
    /// The card's width, px.
    Width(f32),
}

/// The toast's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct ToastModel {
    /// The feel.
    pub tuning: ToastTuning,
    /// The card's reach for the band and the threshold, px.
    pub metrics: ToastMetrics,
    /// The clock time reached.
    pub time: f64,
    /// The card's width, px.
    pub width: f32,
    /// Who moves it sideways.
    pub phase: Phase,
    /// The sideways offset, px (right is the way out).
    pub x: SpringState,
    /// 0 below the edge, 1 risen.
    pub rise: Eased,
    /// Filtered sideways speed while held, px/s.
    pub velocity: f32,
    /// The status shown.
    pub kind: Status,
    /// The status before the last change.
    pub was: Status,
    /// 0 the previous status, 1 the current.
    pub swap: Eased,
}

impl ToastModel {
    /// Risen and at rest (`shown`) or below the edge, at time `t`.
    pub fn new(shown: bool, t: f64) -> Self {
        Self {
            tuning: ToastTuning::calm(),
            metrics: ToastMetrics::DESIGN,
            time: t,
            width: ToastMetrics::DESIGN.width,
            phase: if shown { Phase::Rest } else { Phase::Gone },
            x: SpringState { x: 0., v: 0. },
            rise: Eased::rest(f32::from(u8::from(shown))),
            velocity: 0.,
            kind: Status::Neutral,
            was: Status::Neutral,
            swap: Eased::rest(1.),
        }
    }

    /// Whether the card is on screen at all.
    pub fn visible(&self) -> bool {
        !matches!(self.phase, Phase::Gone) && self.rise.at(self.time) > 0.
    }

    fn step(&mut self) {
        let dt = STEP as f32;
        let (k, c) = self.tuning.home;
        match self.phase {
            Phase::Rest => {
                spring_step(&mut self.x, 0., k, c, dt);
                self.velocity = 0.;
            }
            Phase::Held { press, raw, from } => {
                let d = from + raw - press;
                // Toward the way out the card follows the finger; against it, a rubber band.
                let to = if d >= 0. {
                    d
                } else {
                    band(d, self.metrics.band)
                };
                let inst = (to - self.x.x) / dt;
                let keep = 0.6f32.powf(dt * 60.);
                self.velocity = self.velocity * keep + inst * (1. - keep);
                self.x = SpringState { x: to, v: 0. };
            }
            Phase::Fling(e) => {
                self.x = SpringState {
                    x: e.at(self.time + STEP),
                    v: 0.,
                };
                if e.done(self.time + STEP) {
                    self.phase = Phase::Gone;
                }
            }
            Phase::Gone => {}
        }
    }
}

impl Motion for ToastModel {
    type Input = ToastInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        while self.time + STEP <= t + 1e-9 {
            self.step();
            self.time += STEP;
        }
    }

    fn apply(&mut self, timed: Timed<ToastInput>) {
        self.advance_to(timed.t);
        let (t, tuning) = (self.time, self.tuning);
        // (phase, input) → next phase. Every input retargets from what is on screen.
        match (self.phase, timed.input) {
            (Phase::Gone, ToastInput::Show) | (Phase::Rest, ToastInput::Show) => {
                self.phase = Phase::Rest;
                self.x = SpringState { x: 0., v: 0. };
                self.rise.retarget(t, 1., tuning.enter);
            }
            (Phase::Held { .. } | Phase::Fling(_), ToastInput::Show) => {}
            (_, ToastInput::Hide) => {
                if matches!(self.phase, Phase::Held { .. }) {
                    self.phase = Phase::Rest;
                }
                self.rise.retarget(t, 0., tuning.exit);
            }
            (Phase::Rest, ToastInput::Press(raw)) => {
                self.phase = Phase::Held {
                    press: raw,
                    raw,
                    from: self.x.x,
                };
                self.velocity = 0.;
            }
            (Phase::Held { press, from, .. }, ToastInput::Move(raw)) => {
                self.phase = Phase::Held { press, raw, from };
            }
            (Phase::Held { .. }, ToastInput::Release) => {
                let past = self.x.x / self.width >= self.metrics.base.dismiss_at;
                if past || self.velocity > self.metrics.base.fling {
                    let to = self.width + self.metrics.margin;
                    self.phase = Phase::Fling(Eased {
                        from: self.x.x,
                        // The finger's speed is carried into the way out.
                        v: self.velocity,
                        to,
                        t0: t,
                        dur: tuning.exit,
                    });
                } else {
                    self.phase = Phase::Rest;
                    self.x.v = self.velocity;
                }
            }
            (_, ToastInput::Status(kind)) if kind != self.kind => {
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
            (_, ToastInput::Width(w)) => self.width = w,
            (
                Phase::Rest | Phase::Gone | Phase::Fling(_) | Phase::Held { .. },
                ToastInput::Press(_)
                | ToastInput::Move(_)
                | ToastInput::Release
                | ToastInput::Status(_),
            ) => {}
        }
    }

    fn moving(&self) -> bool {
        let t = self.time;
        let settled = match self.phase {
            Phase::Rest => self.x.v == 0. && self.x.x == 0.,
            Phase::Gone => true,
            Phase::Held { .. } | Phase::Fling(_) => false,
        };
        !(settled && self.rise.done(t) && self.swap.done(t))
    }
}

/// What [`toast_parts`] needs.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The card's resting top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The message's width, logical px.
    pub text_width: f32,
    /// The font's cap height at the message size, logical px.
    pub cap: f32,
    /// Whether the focus ring shows.
    pub ring: bool,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ToastMetrics,
}

/// The parts, device px. The card keeps its size: only its position (rise and swipe) changes.
pub fn toast_parts(model: &ToastModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    let (w, h) = (dev(m.width * s), even(m.height * s));
    let shown = f32::from(u8::from(model.visible()));
    let left = ox + dev(model.x.x * s);
    let top = oy + dev((1. - model.rise.frac(model.time)) * m.slide() * s);
    let (row, inset) = (even(m.row * s), dev(m.inset * s));
    let ring = dev((m.ring_gap + m.ring_w) * s);
    let (cap_top, cap_h) = cap_box(top + h / 2., frame.cap, s);
    vec![
        Part {
            name: "ring",
            bounds: rect(left - ring, top - ring, w + 2. * ring, h + 2. * ring),
            opacity: if frame.ring { shown } else { 0. },
        },
        Part {
            name: "toast",
            bounds: rect(left, top, w, h),
            opacity: shown,
        },
        Part {
            name: "icon",
            bounds: rect(left + inset, top + inset, row, row),
            opacity: shown,
        },
        Part {
            name: "text",
            bounds: rect(
                left + inset + row + inset,
                cap_top,
                dev(frame.text_width * s),
                cap_h,
            ),
            opacity: shown,
        },
    ]
}

/// The card's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The card.
    pub fill: Hsla,
    /// The text.
    pub ink: Hsla,
    /// The icon.
    pub icon: Hsla,
}

impl Paints {
    /// From the theme for `status`, enabled or disabled.
    pub fn of(cx: &App, status: Status, disabled: bool, m: &ToastMetrics) -> Self {
        let c = cx.theme().colors;
        if disabled {
            return Self {
                fill: c.muted,
                ink: c.muted_foreground,
                icon: c.muted_foreground,
            };
        }
        let fill = c.foreground;
        let ink = if contrast(c.background, fill) >= m.base.grid.text_contrast {
            c.background
        } else {
            ink_on(cx, fill)
        };
        let accent = cx.theme().feedback.status.of(status).fill;
        Self {
            fill,
            ink,
            icon: on_surface(accent, fill, m.base.grid.contrast),
        }
    }

    /// The colours at the model's status swap.
    pub fn of_model(
        cx: &App,
        model: &ToastModel,
        disabled: bool,
        m: &ToastMetrics,
    ) -> (Self, Self, f32) {
        (
            Self::of(cx, model.was, disabled, m),
            Self::of(cx, model.kind, disabled, m),
            model.swap.frac(model.time),
        )
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic toast element: the card at its resting place; it draws itself offset by its motion.
#[derive(IntoElement)]
pub struct ElasticToast {
    state: Entity<Live<ToastModel>>,
    message: SharedString,
    metrics: Option<ToastMetrics>,
    tuning: Option<ToastTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticToast {
    /// A toast over `state`.
    pub fn new(state: &Entity<Live<ToastModel>>) -> Self {
        Self {
            state: state.clone(),
            message: "Message sent".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// The message (one line, sentence case, no period).
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = message.into();
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ToastMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ToastTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Debug hook: every drawn part each paint.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticToast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_toast;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            s.model.tuning = tuning;
            s.model.metrics = metrics;
            if s.model.width != metrics.width {
                s.model.width = metrics.width;
            }
        });
        let message = self.message.clone();
        let on_parts = self.on_parts;
        let id = state.entity_id();
        let focus: FocusHandle = window
            .use_keyed_state(("elastic-toast-focus", id), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let (key_state, ring_focus, track) = (state.clone(), focus.clone(), focus.clone());
        let live = state.read(cx).model.kind;
        div()
            .id(("elastic-toast", id))
            .track_focus(&track)
            .role(if matches!(live, Status::Danger | Status::Warning) {
                Role::Alert
            } else {
                Role::Status
            })
            .aria_live(if matches!(live, Status::Danger | Status::Warning) {
                AriaLive::Assertive
            } else {
                AriaLive::Polite
            })
            .aria_label(self.message.clone())
            .w(px(metrics.width))
            .h(px(metrics.height))
            .on_key_down(move |event, _, cx| {
                if matches!(
                    event.keystroke.key.as_str(),
                    "escape" | "delete" | "backspace"
                ) {
                    key_state.update(cx, |s, cx| s.input(ToastInput::Hide, cx));
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let (was, now, k) = Paints::of_model(cx, &model, disabled, &metrics);
                        let line = shape(window, cx, &message, metrics.base.font, now.ink);
                        let frame = Frame {
                            origin: bounds.origin,
                            text_width: f32::from(line.width),
                            cap: crate::feedback::cap_height(window, cx, metrics.base.font),
                            ring: ring_focus.is_focused(window) && window.last_input_was_keyboard(),
                            scale: s,
                            metrics,
                        };
                        let parts = toast_parts(&model, &frame);
                        let get = |name: &str| {
                            parts
                                .iter()
                                .find(|p| p.name == name && p.opacity > 0.)
                                .map(|p| p.bounds)
                        };
                        if let Some(card) = get("toast") {
                            fill_part(
                                window,
                                &card,
                                s,
                                dev(metrics.radius * s),
                                mix(was.fill, now.fill, k),
                            );
                            if let Some(b) = get("icon") {
                                // Both status icons share the one slot and crossfade in it.
                                let tone = |c: Hsla, a: f32| Hsla { a: c.a * a, ..c };
                                if k < 1. {
                                    paint_named(
                                        window,
                                        cx,
                                        status_icon(model.was),
                                        &b,
                                        s,
                                        tone(was.icon, 1. - k),
                                    );
                                }
                                paint_named(
                                    window,
                                    cx,
                                    status_icon(model.kind),
                                    &b,
                                    s,
                                    tone(now.icon, k),
                                );
                            }
                            if let Some(b) = get("text") {
                                let line = shape(
                                    window,
                                    cx,
                                    &message,
                                    metrics.base.font,
                                    mix(was.ink, now.ink, k),
                                );
                                paint_cap(window, cx, &line, &b, s);
                            }
                            if let Some(b) = get("ring") {
                                let r =
                                    dev((metrics.radius + metrics.ring_gap + metrics.ring_w) * s);
                                window.paint_quad(gpui::quad(
                                    crate::feedback::logical(&b, s),
                                    gpui::Corners::all(px(r / s)),
                                    gpui::transparent_black(),
                                    gpui::Edges::all(px(dev(metrics.ring_w * s) / s)),
                                    cx.theme().colors.ring,
                                    gpui::BorderStyle::Solid,
                                ));
                            }
                            // Swipe: a press on the card starts it; the moves (while held) and the release come here.
                            let logical = crate::feedback::logical(&card, s);
                            let press = state.clone();
                            let press_focus = focus.clone();
                            window.on_mouse_event(
                                move |event: &MouseDownEvent, phase, window, cx| {
                                    if phase.bubble()
                                        && event.button == MouseButton::Left
                                        && logical.contains(&event.position)
                                    {
                                        press.update(cx, |s, cx| {
                                            if s.touch.press(window) {
                                                window.focus(&press_focus, cx);
                                                s.input(
                                                    ToastInput::Press(f32::from(event.position.x)),
                                                    cx,
                                                )
                                            }
                                        });
                                    }
                                },
                            );
                            if matches!(model.phase, Phase::Held { .. }) {
                                let moves = state.clone();
                                window.on_mouse_event(
                                    move |event: &MouseMoveEvent, phase, window, cx| {
                                        if phase.bubble() {
                                            moves.update(cx, |s, cx| {
                                                if s.touch.is_own(window) {
                                                    s.input(
                                                        ToastInput::Move(f32::from(
                                                            event.position.x,
                                                        )),
                                                        cx,
                                                    )
                                                }
                                            });
                                        }
                                    },
                                );
                            }
                            // Every frame: a touch tap's up comes in the same frame as its down.
                            let up = state.clone();
                            window.on_mouse_event(
                                move |event: &MouseUpEvent, phase, window, cx| {
                                    if phase.bubble() && event.button == MouseButton::Left {
                                        up.update(cx, |s, cx| {
                                            if s.touch.release(window)
                                                && matches!(s.model.phase, Phase::Held { .. })
                                            {
                                                s.input(ToastInput::Release, cx)
                                            }
                                        });
                                    }
                                },
                            );
                            // Touch: a won finger drag feeds the mouse's press, moves and release.
                            let focus = focus.clone();
                            let x = |p: Point<gpui::Pixels>| f32::from(p.x);
                            on_touch_pointer(
                                window,
                                &state,
                                TouchDragKind::Horizontal,
                                |s| &mut s.touch,
                                move |_, event, _| logical.contains(&event.start_position),
                                move |s, pointer, window, cx| match pointer {
                                    TouchPointer::Down(at) => {
                                        window.focus(&focus, cx);
                                        s.input(ToastInput::Press(x(at)), cx)
                                    }
                                    TouchPointer::Move(at) => s.input(ToastInput::Move(x(at)), cx),
                                    TouchPointer::Up => s.input(ToastInput::Release, cx),
                                },
                            );
                        }
                        if let Some(hook) = &on_parts {
                            hook(&parts, window, cx);
                        }
                        keep_moving(&model, state.read(cx).clock, window);
                    },
                )
                .size_full(),
            )
    }
}
