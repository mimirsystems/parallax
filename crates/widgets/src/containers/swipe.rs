// After Flutter's Dismissible / iOS swipe actions and the owner's touch rows (touch-*.ts: the row follows the finger,
// a release carries its speed), calmer: the actions are revealed by the row sliding off them, their labels settle a
// beat after the row (Overlap), and the row banded past either end (Encouraged #19).

//! The generic swipe actions: a row that follows the finger and reveals actions behind it.

use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::ActiveTheme as _;

/// The swipe row's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeMetrics {
    /// The base numbers.
    pub base: Base,
    /// The row's width, px (the app's).
    pub width: f32,
    /// The row's height: T = 44.
    pub row: f32,
    /// One action's width: even(T · φ) = 72.
    pub action_w: f32,
    /// The space between actions: u = 2.
    pub gap: f32,
    /// The corner radius: 4u = 8.
    pub radius: f32,
    /// Label font size: base font.
    pub font: f32,
    /// Capitals' height share of the font size.
    pub cap_ratio: f32,
    /// The stagger between actions' labels, of the reveal: 0.25.
    pub stagger: f32,
}

impl SwipeMetrics {
    /// Every size from `b`, for a row width.
    pub const fn derive(b: Base, width: f32) -> Self {
        Self {
            base: b,
            width,
            row: b.target,
            action_w: even_const(b.target * b.phi),
            gap: b.u,
            radius: 4. * b.u,
            font: b.font,
            cap_ratio: 0.7,
            stagger: 0.25,
        }
    }
    /// The owner's design: a 320 px row.
    pub const DESIGN: Self = Self::derive(Base::DEFAULT, 320.);
    /// How far the row slides to open `n` actions.
    pub fn reach(&self, n: usize) -> f32 {
        n as f32 * self.action_w + n.saturating_sub(1) as f32 * self.gap
    }
}

impl Default for SwipeMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The swipe row's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeTuning {
    /// The axis: settle, fling drag, band.
    pub axis: AxisTune,
    /// The labels' follow spring: a beat behind the row.
    pub reveal: (f32, f32),
}

impl SwipeTuning {
    /// The feel from `m`.
    pub fn derive(m: &SwipeMetrics) -> Self {
        Self {
            axis: AxisTune::of(&m.base),
            reveal: m.base.detail(),
        }
    }
}

impl Default for SwipeTuning {
    fn default() -> Self {
        Self::derive(&SwipeMetrics::DESIGN)
    }
}

/// The swipe row's defaults in the theme (`theme.parts.containers.swipe`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SwipeTokens {
    /// Sizes.
    pub metrics: SwipeMetrics,
    /// The feel.
    pub tuning: SwipeTuning,
}

/// The swipe row's geometry table.
pub fn geometry(m: &SwipeMetrics, t: &SwipeTuning) -> Vec<Rule> {
    let mut rows = vec![
        rule(
            "base",
            "u (grid unit)",
            m.base.u,
            "u = 2",
            "Pixel grid: an even unit.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "row",
            "row height",
            m.row,
            "T = 44",
            "Fitts: the row is the touch target.",
            When::Always,
            Measure::Height("row"),
        ),
        rule(
            "action",
            "action width",
            m.action_w,
            "even(T · φ) = 72",
            "Golden ratio over the target: wide enough for a label, a target across.",
            When::Always,
            Measure::Width("action-a"),
        ),
        rule(
            "action",
            "action height",
            m.row,
            "= row",
            "The actions are exactly as tall as the row they sit behind.",
            When::Always,
            Measure::Height("action-a"),
        ),
        rule(
            "action",
            "action gap",
            m.gap,
            "u = 2",
            "Space, not dividers (Avoid #6).",
            When::Always,
            Measure::Distance(("action-a", Side::Right), ("action-b", Side::Left)),
        ),
        rule(
            "action",
            "flush right",
            0.,
            "viewport_right − action_b_right = 0",
            "The actions end at the row's edge.",
            When::Always,
            Measure::Distance(("action-b", Side::Right), ("viewport", Side::Right)),
        ),
        rule(
            "actions",
            "actions hidden at rest",
            0.,
            "revealed_width = 0 at rest shut",
            "At rest nothing of the actions shows, not even an antialiased edge: they are not painted at offset 0 and are clipped to the strip the row has slid off.",
            When::RestAtMin,
            Measure::Width("revealed"),
        ),
        rule(
            "row",
            "row radius",
            m.radius,
            "4u = 8",
            "The list's row radius.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "settle ω², 2ζω",
            t.axis.settle.0,
            "ζ = 1, t = 0.3 s",
            "The row snaps open or shut by where its finger would stop, carrying the speed; no bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "close ω², 2ζω",
            t.axis.exit.0,
            "ζ = 1, t = 0.3 × 0.8 = 0.24 s",
            "Encouraged #1: exits about 20% faster. Closing retargets from the current position and velocity.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "label lag",
            t.reveal.0,
            "detail spring, 0.1 s",
            "Overlap: labels settle a beat after the row; later actions a quarter of the reveal later.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "stagger",
            m.stagger,
            "0.25 of the reveal",
            "Owner's staggers (30-120 ms) as a share of the travel.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            t.axis.band,
            "k = 2T = 88",
            "Encouraged #19: past either end the row follows the finger with a band.",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.push(ring_rule(&m.base));
    tolerate(rows)
}

/// The swipe row's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwipeIn {
    /// Open (true) or close the actions.
    Open(bool),
}

/// The swipe row's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeModel {
    /// The feel.
    pub tuning: SwipeTuning,
    /// The sizes.
    pub metrics: SwipeMetrics,
    /// The clock time reached.
    pub time: f64,
    /// Actions.
    pub n: usize,
    /// The row's x: 0 shut, −reach open.
    pub axis: Axis,
    /// 0 labels hidden, 1 shown, following the row a beat later.
    pub reveal: SpringState,
}

impl SwipeModel {
    /// Shut, with `n` actions, at time `t`.
    pub fn new(m: SwipeMetrics, n: usize, t: f64) -> Self {
        Self {
            tuning: SwipeTuning::derive(&m),
            metrics: m,
            time: t,
            n,
            axis: Axis {
                exit_at: Some(0.),
                ..Axis::new(0., -m.reach(n), 0.)
            },
            reveal: SpringState { x: 0., v: 0. },
        }
    }

    /// How open the row is, 0 to 1.
    pub fn open(&self) -> f32 {
        (-self.axis.pos.x / self.metrics.reach(self.n).max(1.)).clamp(0., 1.)
    }
}

impl Motion for SwipeModel {
    type Own = SwipeIn;
    // The row follows the finger across.
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Horizontal);
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        self.axis.lo = -self.metrics.reach(self.n);
        self.axis.step(&t.axis, dt);
        let open = self.open();
        spring_step(&mut self.reveal, open, t.reveal.0, t.reveal.1, dt);
    }
    fn input(&mut self, input: Act<SwipeIn>) {
        let (tune, reach) = (self.tuning.axis, self.metrics.reach(self.n));
        match input {
            Act::Own(SwipeIn::Open(open)) => self.axis.rest = Some(if open { -reach } else { 0. }),
            Act::Ptr(Ptr::Down(x, _)) => self.axis.down(x),
            Act::Ptr(Ptr::Move(x, _)) => self.axis.moved(x),
            Act::Ptr(Ptr::Up) => {
                if matches!(self.axis.grip, Grip::Held { .. }) {
                    // Snaps open or shut by where the finger would stop: past half the reach is open.
                    let stop = self.axis.pos.x + self.axis.vel / tune.drag;
                    self.axis.up(&tune);
                    let rest = if stop < -reach / 2. { -reach } else { 0. };
                    self.axis.rest = Some(rest);
                    // A flick faster than the spring can absorb would cross the rest and bounce; clamp it.
                    let gap = rest - self.axis.pos.x;
                    let top = tune.settle.0.sqrt() * gap.abs();
                    if gap * self.axis.pos.v > 0. && self.axis.pos.v.abs() > top {
                        self.axis.pos.v = top * gap.signum();
                    }
                }
            }
            Act::Ptr(Ptr::Wheel(..) | Ptr::Leave) => {}
        }
    }
    fn moving(&self) -> bool {
        let rest = self.reveal.v == 0. && self.reveal.x == self.open();
        self.axis.moving() || !rest
    }
    fn held(&self) -> bool {
        matches!(self.axis.grip, Grip::Held { .. })
    }
    fn released(&mut self) {
        self.axis.grip = Grip::Free;
    }
    fn key(&self, key: &str) -> Option<SwipeIn> {
        match key {
            "left" => Some(SwipeIn::Open(true)),
            "right" | "escape" => Some(SwipeIn::Open(false)),
            _ => None,
        }
    }
}

/// The swipe row's parts, whole device pixels. `title_w` is the title's width.
pub fn swipe_parts(model: &SwipeModel, origin: (f32, f32), scale: f32, title_w: f32) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, h) = (dev(m.width * scale), even(m.row * scale));
    let (aw, gap) = (even(m.action_w * scale), dev(m.gap * scale));
    let rowx = x + dev(model.axis.pos.x * scale);
    let right = x + w;
    let b_x = right - aw;
    // The strip of actions the row has slid off: nothing of them exists beyond it, and at rest it is empty.
    let shown = (right - (rowx + w)).max(0.);
    let live = f32::from(u8::from(shown > 0.));

    let (cap, tw) = (even(m.font * m.cap_ratio * scale), even(title_w * scale));
    vec![
        Part {
            name: "viewport",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "row",
            bounds: rect(rowx, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "action-a",
            bounds: rect(b_x - gap - aw, y, aw, h),
            opacity: live * f32::from(u8::from(model.n > 1)),
        },
        Part {
            name: "action-b",
            bounds: rect(b_x, y, aw, h),
            opacity: live,
        },
        Part {
            name: "revealed",
            bounds: rect(right - shown, y, shown, h),
            opacity: 1.,
        },
        Part {
            name: "title",
            bounds: rect(
                rowx + dev(4. * m.base.u * 2. * scale),
                y + h / 2. - cap / 2.,
                tw,
                cap,
            ),
            opacity: 1.,
        },
    ]
}

/// The generic swipe-actions element: a row titled `title` over two actions.
#[derive(IntoElement)]
pub struct ElasticSwipe {
    state: Entity<ContainerState<SwipeModel>>,
    title: SharedString,
    actions: [SharedString; 2],
    tuning: Option<SwipeTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticSwipe {
    /// A row over `state` with two actions.
    pub fn new(
        state: &Entity<ContainerState<SwipeModel>>,
        title: impl Into<SharedString>,
        actions: [SharedString; 2],
    ) -> Self {
        Self {
            state: state.clone(),
            title: title.into(),
            actions,
            tuning: None,
            on_parts: None,
        }
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: SwipeTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticSwipe {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.swipe;
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
        });
        let m = state.read(cx).model.metrics;
        let c = cx.theme().colors;
        let font = elastic_font(window, cx);
        let title = shape(
            window,
            &self.title,
            m.font,
            if state.read(cx).disabled {
                c.muted_foreground
            } else {
                c.foreground
            },
            &font,
        );
        let title_w = f32::from(title.width);
        let dis = state.read(cx).disabled;
        let actions = self.actions;
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let hook = self.on_parts;
        div()
            .id(("elastic-swipe", state.entity_id()))
            .track_focus(&focus)
            .role(Role::ListItem)
            .aria_label(self.title)
            .aria_disabled(dis)
            .relative()
            .w(px(m.width))
            .h(px(m.row))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let own = key_state.read(cx).model.key(event.keystroke.key.as_str());
                if let Some(own) = own {
                    key_state.update(cx, |s, cx| s.send(Act::Own(own), cx));
                    cx.stop_propagation();
                }
            })
            // Under the content: what the content holds competes for a finger drag first.
            .child(touch_layer(&state))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .overflow_hidden()
                    .child(canvas_surface(
                        &state,
                        hook,
                        move |model, bounds, s, window, cx| {
                            let parts = swipe_parts(
                                model,
                                (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                                s,
                                title_w,
                            );
                            // Action → (fill role, its index). Add a row to add an action.
                            let fills = [c.primary, c.danger];
                            let n = model.n.min(2);
                            for (k, name) in
                                ["action-a", "action-b"].into_iter().enumerate().skip(2 - n)
                            {
                                let b = parts
                                    .iter()
                                    .find(|p| p.name == name && p.opacity > 0.)
                                    .map(|p| p.bounds);
                                let Some(b) = b else { continue };
                                let fill = if dis { c.muted } else { fills[k] };
                                fill_part(window, &b, m.radius * s, s, fill);
                                // The label arrives a stagger after its neighbour.
                                let i = (k + n - 2) as f32;
                                let shown = ((model.reveal.x - m.stagger * (n as f32 - 1. - i))
                                    / (1. - m.stagger * (n as f32 - 1.)))
                                    .clamp(0., 1.);
                                let ink = mix(
                                    fill,
                                    if dis {
                                        c.muted_foreground
                                    } else {
                                        ink_on(&c, fill)
                                    },
                                    shown,
                                );
                                let line = shape(window, &actions[k], m.font, ink, &font);
                                paint_cap_centred(
                                    window,
                                    cx,
                                    &line,
                                    (
                                        (b.origin.x + b.size.width / 2.) / s,
                                        (b.origin.y + b.size.height / 2.) / s,
                                    ),
                                    m.font * m.cap_ratio,
                                    m.font * 1.25,
                                );
                            }
                            let row = parts[1].bounds;
                            fill_part(
                                window,
                                &row,
                                m.radius * s,
                                s,
                                if dis { c.muted } else { c.surface },
                            );
                            let t = parts[5].bounds;
                            paint_cap_centred(
                                window,
                                cx,
                                &title,
                                (
                                    (t.origin.x + t.size.width / 2.) / s,
                                    (t.origin.y + t.size.height / 2.) / s,
                                ),
                                m.font * m.cap_ratio,
                                m.font * 1.25,
                            );
                            parts
                        },
                    )),
            )
            .child(ring_overlay(
                &state,
                m.base,
                "viewport",
                m.radius,
                move |model, b, s| {
                    swipe_parts(model, (f32::from(b.origin.x), f32::from(b.origin.y)), s, 0.)
                },
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fast flick toward the closed edge does not cross it and bounce back.
    #[test]
    fn a_fast_flick_does_not_overshoot() {
        let mut model = SwipeModel::new(SwipeMetrics::default(), 1, 0.);
        let reach = model.metrics.reach(1);
        model.axis.down(0.);
        model.axis.pos = SpringState {
            x: -reach / 2.,
            v: 2000.,
        };
        model.axis.vel = 2000.;
        model.input(Act::Ptr(Ptr::Up));
        let mut max = model.axis.pos.x;
        for _ in 0..600 {
            model.step(1. / 60.);
            max = max.max(model.axis.pos.x);
        }
        assert!(max <= 1e-3, "crossed the closed edge by {max}");
    }
}
