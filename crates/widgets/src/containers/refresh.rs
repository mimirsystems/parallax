// After Flutter's RefreshIndicator / CupertinoSliverRefreshControl (a pull past a trigger distance arms it, release
// holds the indicator while work runs, done retracts it) and the owner's spinner → tick morph, calmer: the indicator
// follows the pull, its spinner arc is the same skeleton of points as the tick it morphs into when the work is done.

//! The generic pull-to-refresh: an indicator that follows the pull, spins while work runs, and becomes a tick.

use crate::i18n::{Text, text};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::ActiveTheme as _;
use crate::icons::containers::spinner_tick;

/// The refresh control's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefreshMetrics {
    /// The base numbers.
    pub base: Base,
    /// The viewport's width, px (the app's).
    pub view_w: f32,
    /// The viewport's height, px (the app's).
    pub view_h: f32,
    /// The indicator disc's diameter: even(T / φ) = 28.
    pub d: f32,
    /// The pull that arms a refresh: even(T · φ) = 72.
    pub trigger: f32,
    /// Where the content rests while work runs: T = 44.
    pub hold: f32,
    /// The arc's inset in the disc: 3u = 6 (concentric).
    pub arc_inset: f32,
    /// The arc's stroke: u = 2.
    pub stroke: f32,
    /// Spin speed, turns per second: 1.
    pub spin: f32,
    /// How long the tick shows before retracting, s: 0.5.
    pub tick_hold: f32,
}

impl RefreshMetrics {
    /// Every size from `b`, for a viewport.
    pub const fn derive(b: Base, view_w: f32, view_h: f32) -> Self {
        Self {
            base: b,
            view_w,
            view_h,
            d: even_const(b.target / b.phi),
            trigger: even_const(b.target * b.phi),
            hold: b.target,
            arc_inset: 3. * b.u,
            stroke: b.u,
            spin: 1.,
            tick_hold: 0.5,
        }
    }
    /// The owner's design: a 320 × 240 viewport.
    pub const DESIGN: Self = Self::derive(Base::DEFAULT, 320., 240.);
}

impl Default for RefreshMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The refresh control's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefreshTuning {
    /// The axis: settle, fling drag, band.
    pub axis: AxisTune,
    /// The arc → tick morph spring.
    pub tick: (f32, f32),
}

impl RefreshTuning {
    /// The feel from `m`.
    pub fn derive(m: &RefreshMetrics) -> Self {
        let mut axis = AxisTune::of(&m.base);
        // A wider band than a scroll's (4T = 176): the trigger (72) is reached by a ~120 px pull, not an arm-length one.
        axis.band = 4. * m.base.target;
        Self {
            axis,
            tick: m.base.settle(),
        }
    }
}

impl Default for RefreshTuning {
    fn default() -> Self {
        Self::derive(&RefreshMetrics::DESIGN)
    }
}

/// The refresh control's defaults in the theme (`theme.parts.containers.refresh`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RefreshTokens {
    /// Sizes.
    pub metrics: RefreshMetrics,
    /// The feel.
    pub tuning: RefreshTuning,
}

/// The refresh control's geometry table.
pub fn geometry(m: &RefreshMetrics, t: &RefreshTuning) -> Vec<Rule> {
    let rows = vec![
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
            "indicator",
            "disc diameter",
            m.d,
            "even(T / φ) = 28",
            "Golden ratio under the target, as the switch's track; even for a whole-pixel centre.",
            When::Always,
            Measure::Width("indicator"),
        ),
        rule(
            "indicator",
            "disc height",
            m.d,
            "d",
            "A circle.",
            When::Always,
            Measure::Height("indicator"),
        ),
        rule(
            "indicator",
            "centred (x)",
            0.,
            "indicator_cx − viewport_cx = 0",
            "On the content's centre line.",
            When::Always,
            Measure::Distance(("viewport", Side::CentreX), ("indicator", Side::CentreX)),
        ),
        rule(
            "indicator",
            "size constant across phases",
            m.d,
            "d in every phase",
            "Owner's rule: a widget never changes size when its phase changes; the disc slides in at one size, and the arc → tick morph happens inside its fixed slot.",
            When::Always,
            Measure::Width("indicator"),
        ),
        rule(
            "indicator",
            "follows the pull",
            0.,
            "indicator_cy = pull − hold / 2",
            "The disc travels one-to-one with the pull, from hidden above the edge to the centre of the hold row (hold / 2) where it rests while work runs",
            When::Spec,
            Measure::None,
        ),
        rule(
            "indicator",
            "arc inset",
            m.arc_inset,
            "3u = 6",
            "Concentric: the arc's radius is the disc's less one inset.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "pull",
            "trigger",
            m.trigger,
            "even(T · φ) = 72",
            "Flutter's refresh trigger is 100 (iOS 60-ish); the golden ratio over the target. Well under the band's 176 asymptote so it is reached.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "pull",
            "hold",
            m.hold,
            "T = 44",
            "The content rests one target below the top while work runs: the indicator has a full target row.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "morph",
            0.,
            "arc points → tick points",
            "Owner's spinner → tick: one skeleton of points moves, nothing crossfades or jumps.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "retract ω², 2ζω",
            t.axis.exit.0,
            "ζ = 1, t = 0.3 × 0.8 = 0.24 s",
            "Encouraged #1: the retract is an exit, about 20% faster than the pull-in settle; it retargets from the current position and velocity.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "tick ω², 2ζω",
            t.tick.0,
            "ζ = 1, t = 0.3 s",
            "No bounce (Encouraged #13); Encouraged #8 (pulse to confirm) is the tick.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "tick hold",
            m.tick_hold,
            "0.5 s",
            "Long enough to read a tick (≈ 2 fixations); no further principle.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            t.axis.band,
            "k = 4T = 176",
            "Encouraged #19: the pull is the rubber band; wider than a scroll's so the 72 px trigger takes about a 120 px pull.",
            When::Spec,
            Measure::None,
        ),
    ];
    tolerate(rows)
}

/// Where a refresh is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Nothing pulled.
    Idle,
    /// A finger pulls, short of the trigger.
    Pulling,
    /// A finger pulls past the trigger: letting go refreshes.
    Armed,
    /// Work runs; the indicator holds.
    Refreshing,
    /// Work finished: the tick shows for `since` seconds.
    Done {
        /// Seconds since it finished.
        since: f32,
    },
}

/// The refresh control's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RefreshIn {
    /// The work finished.
    Finish,
    /// Start refreshing without a pull.
    Start,
}

/// The refresh control's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct RefreshModel {
    /// The feel.
    pub tuning: RefreshTuning,
    /// The sizes.
    pub metrics: RefreshMetrics,
    /// The clock time reached.
    pub time: f64,
    /// Where it is.
    pub phase: Phase,
    /// The content's offset below the top (the pull), px.
    pub axis: Axis,
    /// 0 arc, 1 tick.
    pub tick: SpringState,
    /// The spinner's turns.
    pub spin: f32,
}

impl RefreshModel {
    /// Idle, at time `t`.
    pub fn new(m: RefreshMetrics, t: f64) -> Self {
        // The content cannot scroll: its only room is the pull past the top.
        Self {
            tuning: RefreshTuning::derive(&m),
            metrics: m,
            time: t,
            phase: Phase::Idle,
            axis: Axis {
                exit_at: Some(0.),
                ..Axis::new(0., 0., 0.)
            },
            tick: SpringState { x: 0., v: 0. },
            spin: 0.,
        }
    }

    /// The pull, px.
    pub fn pull(&self) -> f32 {
        self.axis.pos.x.max(0.)
    }
}

impl Motion for RefreshModel {
    type Own = RefreshIn;
    // The indicator follows the pull down.
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Vertical);
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let (m, tune) = (self.metrics, self.tuning);
        self.axis.step(&tune.axis, dt);
        let held = matches!(self.axis.grip, Grip::Held { .. });
        // (phase, held, pull) → phase: the transitions of a pull, in one place.
        self.phase = match self.phase {
            Phase::Idle | Phase::Pulling | Phase::Armed if held => match self.pull() {
                p if p >= m.trigger => Phase::Armed,
                p if p > 0. => Phase::Pulling,
                _ => Phase::Idle,
            },
            Phase::Pulling | Phase::Armed if !held => {
                if self.phase == Phase::Armed {
                    self.axis.rest = Some(m.hold);
                    Phase::Refreshing
                } else {
                    Phase::Idle
                }
            }
            Phase::Done { since } => {
                if since + dt >= m.tick_hold {
                    self.axis.rest = Some(0.);
                    Phase::Idle
                } else {
                    Phase::Done { since: since + dt }
                }
            }
            phase => phase,
        };
        if self.phase == Phase::Idle && !held && self.axis.pos.x == 0. {
            self.axis.rest = None;
        }
        if self.phase == Phase::Refreshing {
            self.spin += m.spin * dt;
        }
        let tick = f32::from(u8::from(matches!(self.phase, Phase::Done { .. })));
        spring_step(&mut self.tick, tick, tune.tick.0, tune.tick.1, dt);
    }
    fn input(&mut self, input: Act<RefreshIn>) {
        let tune = self.tuning.axis;
        match input {
            Act::Own(RefreshIn::Finish) => {
                if self.phase == Phase::Refreshing {
                    self.phase = Phase::Done { since: 0. };
                }
            }
            Act::Own(RefreshIn::Start) => {
                if self.phase == Phase::Idle {
                    self.phase = Phase::Refreshing;
                    self.axis.rest = Some(self.metrics.hold);
                }
            }
            Act::Ptr(Ptr::Down(_, y)) => self.axis.down(y),
            Act::Ptr(Ptr::Move(_, y)) => self.axis.moved(y),
            Act::Ptr(Ptr::Up) => {
                self.axis.up(&tune);
                if self.phase == Phase::Refreshing {
                    self.axis.rest = Some(self.metrics.hold);
                }
            }
            Act::Ptr(Ptr::Wheel(..) | Ptr::Leave) => {}
        }
    }
    fn moving(&self) -> bool {
        self.axis.moving()
            || !matches!(self.phase, Phase::Idle)
            || !(self.tick.v == 0. && self.tick.x == 0.)
    }
    fn held(&self) -> bool {
        matches!(self.axis.grip, Grip::Held { .. })
    }
    fn released(&mut self) {
        self.axis.grip = Grip::Free;
    }
}

/// The refresh control's parts, whole device pixels. The indicator's size is its drawn disc (0 when nothing pulled).
pub fn refresh_parts(model: &RefreshModel, origin: (f32, f32), scale: f32) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, h) = (dev(m.view_w * scale), dev(m.view_h * scale));
    let pull = dev(model.pull() * scale);
    // The disc never changes size (owner's rule): it slides in from above the edge, one-to-one with the pull.
    let d = even(m.d * scale);
    let cy = y + dev((model.pull() - m.hold / 2.) * scale);
    let seen = f32::from(u8::from(cy + d / 2. > y));
    vec![
        Part {
            name: "viewport",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "content",
            bounds: rect(x, y + pull, w, h),
            opacity: 1.,
        },
        Part {
            name: "indicator",
            bounds: rect(x + (w - d) / 2., cy - d / 2., d, d),
            opacity: seen,
        },
    ]
}

/// The generic pull-to-refresh element: children are the content.
#[derive(IntoElement)]
pub struct ElasticRefresh {
    state: Entity<ContainerState<RefreshModel>>,
    label: SharedString,
    tuning: Option<RefreshTuning>,
    on_parts: Option<PartsHook>,
    children: Vec<AnyElement>,
}

impl ElasticRefresh {
    /// A refresh control over `state`.
    pub fn new(state: &Entity<ContainerState<RefreshModel>>) -> Self {
        Self {
            state: state.clone(),
            label: text(Text::Refresh).into(),
            tuning: None,
            on_parts: None,
            children: Vec::new(),
        }
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: RefreshTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl ParentElement for ElasticRefresh {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ElasticRefresh {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.refresh;
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
        });
        let model = state.read(cx).model.clone();
        let m = model.metrics;
        let c = cx.theme().colors;
        let dis = state.read(cx).disabled;
        let hook = self.on_parts;
        div()
            .id(("elastic-refresh", state.entity_id()))
            .role(Role::Group)
            .aria_disabled(dis)
            .aria_label(self.label)
            .relative()
            .overflow_hidden()
            .w(px(m.view_w))
            .h(px(m.view_h))
            // Under the content: what the content holds competes for a finger drag first.
            .child(touch_layer(&state))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(dev(model.pull())))
                    .w(px(m.view_w))
                    .h(px(m.view_h))
                    .children(self.children),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(canvas_surface(
                        &state,
                        hook,
                        move |model, bounds, s, window, _| {
                            let parts = refresh_parts(
                                model,
                                (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                                s,
                            );
                            let ind = parts[2].bounds;
                            if parts[2].opacity > 0. {
                                // One fixed slot: the disc and the arc keep their size in every phase; the arc morphs to the tick inside.
                                let (cx, cy) = (
                                    ind.origin.x + ind.size.width / 2.,
                                    ind.origin.y + ind.size.height / 2.,
                                );
                                fill_part(
                                    window,
                                    &ind,
                                    ind.size.width / 2.,
                                    s,
                                    if dis { c.muted } else { c.secondary },
                                );
                                let r = m.d / 2. - m.arc_inset;
                                // The arc turns with the pull until work runs, then spins; the tick is the same points.
                                let start = if model.phase == Phase::Refreshing
                                    || matches!(model.phase, Phase::Done { .. })
                                {
                                    model.spin
                                } else {
                                    model.pull() / m.trigger * 0.5
                                };
                                let pts = spinner_tick::<12>(
                                    cx / s,
                                    cy / s,
                                    r,
                                    start,
                                    model.tick.x.clamp(0., 1.),
                                );
                                stroke_polyline(
                                    window,
                                    &pts,
                                    m.stroke,
                                    if dis { c.muted_foreground } else { c.primary },
                                );
                            }
                            parts
                        },
                    )),
            )
    }
}
