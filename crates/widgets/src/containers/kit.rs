// Ported from the owner's design: touch-physics.ts (band, bandClamp, springStep) and touch-*.ts (a finger the content
// follows, a release that carries the finger's speed). Changed ("calmer", owner, 2026-12-04): critically damped
// settles, no bounce on everyday UI; every size derived from [`Base`]; a fixed-step clock for sub-frame replay.

//! The shared kit of the container widgets: their base numbers, one deterministic motion driver ([`Motion`]), one
//! finger-following axis ([`Axis`]: follow, rubber band, fling, snap), the state entity every element shares, and
//! the paint helpers. A container widget adds its metrics, its geometry table, its model and its parts.

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollEvent, TouchDragKind, Window, point, px, size,
};
pub use parallax_motion::touch_physics::{SpringState, band_clamp, spring_step};

use crate::ActiveTheme as _;
pub use crate::slider::elastic::{
    Clock, Measure, Part, Rule, STEP, Side, Timed, When, elastic_font, kick_for, measure,
    spring_for,
};
pub(crate) use crate::slider::elastic::{dev, even, even_const, rect, rule};
use crate::{TouchHold, TouchPointer, on_touch_pointer};

/// The base numbers every container widget derives from: change one and every size and timing hanging off it follows.
/// The structural rules (whole pixels, even sizes, concentric radii) hold for any values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x (shared with the slider and switch).
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Body font size, px (the owner's 14 px).
    pub font: f32,
    /// A settle's damping ratio (1: no bounce, the owner's Encouraged #13).
    pub zeta: f32,
    /// A settle's time, s (Material medium 300 ms, the owner's .3 s fades).
    pub settle_time: f32,
    /// A detail's lag behind its body, s (Overlap: the owner's 70-120 ms staggers).
    pub lag: f32,
    /// A fling's per-second velocity decay: ln(1/0.135) ≈ 2 (UIScrollView's normal deceleration, 0.998 per ms).
    pub fling_drag: f32,
    /// A rubber band's asymptote, px: 2T (two targets: far enough to read as stretch, short enough to stay put).
    pub band: f32,
    /// Least UI contrast (WCAG 1.4.11).
    pub contrast: f32,
}

impl Base {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        zeta: 1.,
        settle_time: 0.3,
        lag: 0.1,
        fling_drag: 2.,
        band: 88.,
        contrast: 3.,
    };

    /// The settle spring (ω², 2ζω).
    pub fn settle(&self) -> (f32, f32) {
        spring_for(self.zeta, self.settle_time)
    }

    /// The exit spring: the settle spring with its time × 0.8 (Encouraged #1), as the slider's `fade_out`.
    pub fn exit(&self) -> (f32, f32) {
        spring_for(self.zeta, self.settle_time * 0.8)
    }

    /// The lagging detail's spring: critically damped, settling a beat after the body.
    pub fn detail(&self) -> (f32, f32) {
        spring_for(1., self.lag * 5.83 / 2.)
    }
}

impl Default for Base {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A pointer input in the widget's local logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ptr {
    /// Went down at.
    Down(f32, f32),
    /// Moved to (held, or hovering).
    Move(f32, f32),
    /// Let go.
    Up,
    /// Wheel or trackpad delta, px (content-direction: positive scrolls toward the start).
    Wheel(f32, f32),
    /// Left the widget.
    Leave,
}

/// One input to a container model: a pointer's, or the widget's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act<I> {
    /// Pointer.
    Ptr(Ptr),
    /// The widget's own (keys, the app).
    Own(I),
}

/// A container widget's motion: springs advanced in fixed steps up to a clock time. Clone it to replay from a point.
pub trait Motion: Clone + 'static {
    /// The widget's own inputs.
    type Own: Copy + std::fmt::Debug + PartialEq + 'static;
    /// The finger drag the widget competes for, along the axis it follows (none: a finger's pan scrolls what holds
    /// it). A widget that follows the finger sets it and puts a [`touch_layer`] under its content.
    const TOUCH_DRAG: Option<TouchDragKind> = None;
    /// The clock time reached, s.
    fn time(&self) -> f64;
    /// Sets the clock time.
    fn set_time(&mut self, t: f64);
    /// One fixed step of `dt` s.
    fn step(&mut self, dt: f32);
    /// Applies an input (the model has been advanced to its time).
    fn input(&mut self, input: Act<Self::Own>);
    /// Whether anything still moves.
    fn moving(&self) -> bool;
    /// Whether a pointer holds the widget.
    fn held(&self) -> bool;
    /// Lets go of any pointer hold (a recording's replay keeps the live model free).
    fn released(&mut self) {}
    /// The key's own input, if the widget uses it (arrows, space, enter...).
    fn key(&self, _key: &str) -> Option<Self::Own> {
        None
    }

    /// Steps up to `t` (whole steps; the rest waits for the next call).
    fn advance_to(&mut self, t: f64) {
        while self.time() + STEP <= t + 1e-9 {
            self.step(STEP as f32);
            let next = self.time() + STEP;
            self.set_time(next);
        }
    }

    /// Advances to `timed.t`, then applies its input.
    fn apply(&mut self, timed: Timed<Act<Self::Own>>) {
        self.advance_to(timed.t);
        self.input(timed.input);
    }
}

/// Who holds an [`Axis`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// Nobody: it flings, snaps or springs home.
    Free,
    /// A finger: the content is `from_pos + (raw − from_raw)`, so it follows from where it was.
    Held {
        /// Position when the finger went down, px.
        from_pos: f32,
        /// Where the finger went down, px.
        from_raw: f32,
        /// Where the finger is, px.
        raw: f32,
    },
}

/// The feel of an [`Axis`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisTune {
    /// The settle spring (ω², 2ζω).
    pub settle: (f32, f32),
    /// Fling velocity decay, per second.
    pub drag: f32,
    /// Rubber band asymptote, px.
    pub band: f32,
    /// The exit spring: settle time × 0.8 (the owner's Encouraged #1: exits about 20% faster).
    pub exit: (f32, f32),
}

impl AxisTune {
    /// From the base.
    pub fn of(b: &Base) -> Self {
        Self {
            settle: b.settle(),
            drag: b.fling_drag,
            band: b.band,
            exit: b.exit(),
        }
    }
}

/// One finger-driven axis: a position in [lo, hi] (hi usually 0) that follows a finger with a rubber band past
/// its ends, flings with the finger's speed, springs back from overscroll, and optionally snaps to pages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// Position and velocity, px.
    pub pos: SpringState,
    /// The low end, px.
    pub lo: f32,
    /// The high end, px.
    pub hi: f32,
    /// The finger.
    pub grip: Grip,
    /// Filtered speed, px/s.
    pub vel: f32,
    /// Page size to snap to (0: free).
    pub page: f32,
    /// Where it comes to rest after a release (set on release, or by the owner: refresh holds the pull).
    pub rest: Option<f32>,
    /// The position that counts as closed (a swipe shut, a refresh retracted): going there takes the exit spring.
    pub exit_at: Option<f32>,
}

impl Axis {
    /// At rest at `at` in [lo, hi].
    pub fn new(at: f32, lo: f32, hi: f32) -> Self {
        Self {
            pos: SpringState { x: at, v: 0. },
            lo,
            hi,
            grip: Grip::Free,
            vel: 0.,
            page: 0.,
            rest: None,
            exit_at: None,
        }
    }

    /// A finger went down at `raw`.
    pub fn down(&mut self, raw: f32) {
        // Catching a fling stops it: a tap that follows must not put the old speed back on release.
        self.pos.v = 0.;
        self.vel = 0.;
        self.grip = Grip::Held {
            from_pos: self.pos.x,
            from_raw: raw,
            raw,
        };
        self.rest = None;
    }

    /// The finger moved to `raw`.
    pub fn moved(&mut self, raw: f32) {
        if let Grip::Held {
            from_pos, from_raw, ..
        } = self.grip
        {
            self.grip = Grip::Held {
                from_pos,
                from_raw,
                raw,
            };
        }
    }

    /// The finger let go: it carries its speed; with pages it snaps to the nearer one by where it would stop.
    pub fn up(&mut self, tune: &AxisTune) {
        if matches!(self.grip, Grip::Held { .. }) {
            self.grip = Grip::Free;
            self.pos.v = self.vel;
            self.rest = (self.page > 0.).then(|| self.snap(tune));
        }
    }

    /// A wheel tick: a kick that travels exactly `d` px, so it retargets from where the content is.
    pub fn wheel(&mut self, d: f32, tune: &AxisTune) {
        self.pos.v += d * tune.drag;
        self.rest = (self.page > 0.).then(|| self.snap(tune));
    }

    /// The page the content would stop nearest to.
    fn snap(&self, tune: &AxisTune) -> f32 {
        let stop = self.pos.x + self.pos.v / tune.drag;
        ((stop / self.page).round() * self.page).clamp(self.lo, self.hi)
    }

    /// Whether the axis moves: held, or not at rest.
    pub fn moving(&self) -> bool {
        match self.grip {
            Grip::Held { .. } => true,
            Grip::Free => {
                let home = self
                    .rest
                    .map_or((self.lo..=self.hi).contains(&self.pos.x), |r| {
                        self.pos.x == r
                    });
                !(self.pos.v == 0. && home && self.vel == 0.)
            }
        }
    }

    /// One fixed step: follow the finger, or fling, or spring to where it rests.
    pub fn step(&mut self, tune: &AxisTune, dt: f32) {
        let before = self.pos.x;
        match self.grip {
            Grip::Held {
                from_pos,
                from_raw,
                raw,
            } => {
                self.pos = SpringState {
                    x: band_clamp(from_pos + raw - from_raw, self.lo, self.hi, tune.band),
                    v: 0.,
                };
            }
            Grip::Free => {
                let outside = self.pos.x < self.lo || self.pos.x > self.hi;
                let target = self
                    .rest
                    .or_else(|| outside.then(|| self.pos.x.clamp(self.lo, self.hi)));
                match target {
                    Some(t) => {
                        let (k, c) = if self.exit_at == Some(t) {
                            tune.exit
                        } else {
                            tune.settle
                        };
                        spring_step(&mut self.pos, t, k, c, dt);
                    }
                    None => {
                        self.pos.v *= (-tune.drag * dt).exp();
                        self.pos.x += self.pos.v * dt;
                        if self.pos.v.abs() < 0.5 {
                            self.pos.v = 0.;
                        }
                    }
                }
            }
        }
        // The owner's velocity filter: vel = vel·0.6 + inst·0.4 per 60 Hz frame, for any step.
        let inst = (self.pos.x - before) / dt;
        let keep = 0.6f32.powf(dt * 60.);
        self.vel = self.vel * keep + inst * (1. - keep);
        if self.vel.abs() < 0.5 && self.grip == Grip::Free {
            self.vel = 0.;
        }
    }
}

/// The state every container element shares: the model, its clock, a journal, focus and disabled.
pub struct ContainerState<M: Motion> {
    /// The motion.
    pub model: M,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<Act<M::Own>>>>,
    /// Disabled: no input.
    pub disabled: bool,
    /// Keyboard focus.
    pub focus: FocusHandle,
    /// A finger's drag, which the model takes as the pointer's down, moves and up.
    touch: TouchHold,
}

impl<M: Motion> ContainerState<M> {
    /// Around `model`, on the live clock.
    pub fn new(mut model: M, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        model.set_time(clock.now());
        Self {
            model,
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            touch: TouchHold::IDLE,
        }
    }

    /// Applies `input` now: records it and advances the model.
    pub fn send(&mut self, input: Act<M::Own>, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        self.model.apply(timed);
        cx.notify();
    }
}

/// What a widget's drawing returns: its parts in device px (for the harness's checks).
pub type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// Everything a canvas-drawn container needs: advances the model to the clock, draws, binds the pointer and
/// keys, requests frames while it moves. `draw` returns the drawn parts.
pub fn canvas_surface<M: Motion>(
    state: &Entity<ContainerState<M>>,
    on_parts: Option<PartsHook>,
    draw: impl Fn(&M, Bounds<Pixels>, f32, &mut Window, &mut App) -> Vec<Part> + 'static,
) -> impl gpui::IntoElement {
    use gpui::Styled as _;
    let state = state.clone();
    gpui::canvas(
        move |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            state.update(cx, |s, _| {
                let now = s.clock.now();
                s.model.advance_to(now);
            });
            let model = state.read(cx).model.clone();
            let parts = draw(&model, bounds, window.scale_factor(), window, cx);
            if let Some(hook) = &on_parts {
                hook(&parts, window, cx);
            }
            if model.moving() && matches!(state.read(cx).clock, Clock::Live(_)) {
                window.request_animation_frame();
            }
            bind_pointer(window, &state, hitbox, bounds, model.held());
        },
    )
    .size_full()
}

/// The layer a container that follows a finger ([`Motion::TOUCH_DRAG`]) puts under its content, as its first child:
/// it competes for the finger drag and feeds a won one to the model as the mouse's down, moves and up, in the
/// widget's local px. Under the content, so what the content holds (a slider in a scroll view) hears the drag first:
/// of two drags of one kind the inner one wins, and drags of other kinds win along their own axis.
pub fn touch_layer<M: Motion>(state: &Entity<ContainerState<M>>) -> impl gpui::IntoElement {
    use gpui::Styled as _;
    let state = state.clone();
    gpui::canvas(
        move |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let Some(kind) = M::TOUCH_DRAG else {
                return;
            };
            let local = move |p: gpui::Point<Pixels>| {
                (
                    f32::from(p.x - bounds.origin.x),
                    f32::from(p.y - bounds.origin.y),
                )
            };
            on_touch_pointer(
                window,
                &state,
                kind,
                |s| &mut s.touch,
                move |s, _, window| hitbox.is_hovered(window) && !s.disabled,
                move |s, pointer, window, cx| match pointer {
                    TouchPointer::Down(at) => {
                        window.focus(&s.focus, cx);
                        let (x, y) = local(at);
                        s.send(Act::Ptr(Ptr::Down(x, y)), cx);
                    }
                    TouchPointer::Move(at) => {
                        let (x, y) = local(at);
                        s.send(Act::Ptr(Ptr::Move(x, y)), cx);
                    }
                    TouchPointer::Up => s.send(Act::Ptr(Ptr::Up), cx),
                },
            );
        },
    )
    .absolute()
    .size_full()
}

/// Sends the pointer to the state in the widget's local px: down and wheel over the hitbox, moves and up while held,
/// hover moves otherwise (the up is listened for every frame, the model's hold decides).
pub fn bind_pointer<M: Motion>(
    window: &mut Window,
    state: &Entity<ContainerState<M>>,
    hitbox: gpui::Hitbox,
    bounds: Bounds<Pixels>,
    held: bool,
) {
    let local = move |p: gpui::Point<Pixels>| {
        (
            f32::from(p.x - bounds.origin.x),
            f32::from(p.y - bounds.origin.y),
        )
    };
    let s = state.clone();
    let hb = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left && hb.is_hovered(window) {
            s.update(cx, |s, cx| {
                if s.touch.press(window) {
                    window.focus(&s.focus, cx);
                    let (x, y) = local(event.position);
                    s.send(Act::Ptr(Ptr::Down(x, y)), cx);
                }
            });
        }
    });
    let s = state.clone();
    let hb = hitbox.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if !phase.bubble() {
            return;
        }
        let (x, y) = local(event.position);
        let act = match held || hb.is_hovered(window) {
            true => Ptr::Move(x, y),
            false => Ptr::Leave,
        };
        s.update(cx, |s, cx| {
            if s.touch.is_free(window) {
                s.send(Act::Ptr(act), cx);
            }
        });
    });
    // Every frame: a touch tap's up comes in the same frame as its down.
    let s = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left {
            s.update(cx, |s, cx| {
                if s.touch.release(window) && s.model.held() {
                    s.send(Act::Ptr(Ptr::Up), cx)
                }
            });
        }
    });
    let s = state.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase.bubble() && hitbox.is_hovered(window) {
            let d = event.delta.pixel_delta(px(16.));
            s.update(cx, |s, cx| {
                if s.touch.is_free(window) {
                    s.send(Act::Ptr(Ptr::Wheel(f32::from(d.x), f32::from(d.y))), cx)
                }
            });
        }
    });
}

/// Device-px bounds as logical bounds.
pub fn logical(b: &Bounds<f32>, s: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(px(b.origin.x / s), px(b.origin.y / s)),
        size(px(b.size.width / s), px(b.size.height / s)),
    )
}

/// A filled rounded part, radius in device px.
pub fn fill_part(window: &mut Window, b: &Bounds<f32>, radius: f32, s: f32, color: Hsla) {
    window.paint_quad(
        gpui::fill(logical(b, s), color).corner_radii(gpui::Corners::all(px(radius
            .min(b.size.width.min(b.size.height) / 2.)
            / s))),
    );
}

/// `a` to `b` by `t`, in sRGB: the colour morphs, never snaps.
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    crate::switch::elastic::mix(a, b, t)
}

/// A part named `name`'s bounds, in device px.
pub fn part_of<'a>(parts: &'a [Part], name: &str) -> Option<&'a Bounds<f32>> {
    parts.iter().find(|p| p.name == name).map(|p| &p.bounds)
}

/// The theme's colour roles a container draws with.
pub fn roles(cx: &App) -> crate::theme_tokens::ColorTokens {
    cx.theme().colors
}

/// Whether `rule` holds now: `rest` is whether nothing moves.
pub fn applies(rule: &Rule, rest: bool) -> bool {
    match rule.when {
        When::Always => true,
        When::Rest | When::RestAtMin | When::RestAtMax => rest,
        When::Shown | When::Spec => false,
    }
}

/// Shapes `text` at `size` px in `color` and the elastic font.
pub fn shape(
    window: &mut Window,
    text: &gpui::SharedString,
    size: f32,
    color: Hsla,
    font: &gpui::Font,
) -> gpui::ShapedLine {
    let run = gpui::TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(size), &[run], None)
}

/// Paints `line` with its cap-height centred on (`cx_`, `cy`) logical px: the baseline sits half a cap height below
/// the centre, the optical centre of capitals and digits (not the line box's).
pub fn paint_cap_centred(
    window: &mut Window,
    app: &mut App,
    line: &gpui::ShapedLine,
    centre: (f32, f32),
    cap: f32,
    line_height: f32,
) {
    let (asc, desc) = (f32::from(line.ascent), f32::from(line.descent));
    let top = centre.1 + cap / 2. - line_height / 2. - (asc - desc) / 2.;
    let left = centre.0 - f32::from(line.width) / 2.;
    if let Err(error) = line.paint(
        point(px(left), px(top)),
        px(line_height),
        gpui::TextAlign::Left,
        None,
        window,
        app,
    ) {
        log::warn!("container text: {error}");
    }
}

pub use crate::surface::{contrast, ink_on};

/// Strokes the polyline `pts` (round-ish: the path builder's joins) `width` px wide in `color`.
pub fn stroke_polyline(window: &mut Window, pts: &[gpui::Point<Pixels>], width: f32, color: Hsla) {
    let mut path = gpui::PathBuilder::stroke(px(width));
    let Some((first, rest)) = pts.split_first() else {
        return;
    };
    path.move_to(*first);
    for p in rest {
        path.line_to(*p);
    }
    match path.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => log::warn!("container icon: {error}"),
    }
}

/// A tuning row for the harness: name, read, write, step.
pub type Row<M> = (&'static str, fn(&M) -> f32, fn(&mut M, f32), f32);

/// The tolerance of a measured row: 0.5 px (the slider's convention: whole-pixel rows and text centring).
pub const TOL: f32 = 0.5;

/// Gives every measured row the 0.5 px tolerance; timings and ratios (not measured) keep theirs.
pub fn tolerate(rows: Vec<Rule>) -> Vec<Rule> {
    rows.into_iter()
        .map(|r| {
            if r.measure == Measure::None {
                r
            } else {
                r.tol(TOL)
            }
        })
        .collect()
}

/// The focus ring's row for a table: offset 2u + width u (the switch's ring), keyboard focus only.
pub fn ring_rule(b: &Base) -> Rule {
    rule(
        "ring",
        "focus ring",
        3. * b.u,
        "offset = 2u gap + u width, radius = shape + 3u",
        "WCAG 2.4.7 focus visible, keyboard focus only; the owner's outline 2 px at offset 4 px, concentric with the shape (the switch's ring).",
        When::Spec,
        Measure::None,
    )
}

/// Paints the focus ring around `target` (device px) when `state` has keyboard focus: gap 2u, width u, its radius
/// the shape's plus both.
pub fn paint_ring<M: Motion>(
    window: &mut Window,
    cx: &App,
    state: &Entity<ContainerState<M>>,
    target: &Bounds<f32>,
    radius: f32,
    base: &Base,
) {
    if !(state.read(cx).focus.is_focused(window) && window.last_input_was_keyboard()) {
        return;
    }
    let s = window.scale_factor();
    let (gap, w) = (dev(2. * base.u * s), dev(base.u * s));
    let off = gap + w;
    let b = rect(
        target.origin.x - off,
        target.origin.y - off,
        target.size.width + 2. * off,
        target.size.height + 2. * off,
    );
    let r = (radius * s + off).min(b.size.width.min(b.size.height) / 2.);
    window.paint_quad(gpui::quad(
        logical(&b, s),
        gpui::Corners::all(px(r / s)),
        gpui::transparent_black(),
        gpui::Edges::all(px(w / s)),
        cx.theme().colors.ring,
        gpui::BorderStyle::Solid,
    ));
}

/// An overlay (outside any clip) that draws the focus ring around the part `name` of `parts(model, bounds, scale)`.
pub fn ring_overlay<M: Motion>(
    state: &Entity<ContainerState<M>>,
    base: Base,
    name: &'static str,
    radius: f32,
    parts: impl Fn(&M, Bounds<Pixels>, f32) -> Vec<Part> + 'static,
) -> impl gpui::IntoElement {
    use gpui::{ParentElement as _, Styled as _};
    let state = state.clone();
    gpui::div().absolute().top_0().left_0().size_full().child(
        gpui::canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let model = state.read(cx).model.clone();
                let all = parts(&model, bounds, window.scale_factor());
                if let Some(b) = part_of(&all, name) {
                    paint_ring(window, cx, &state, b, radius, &base);
                }
            },
        )
        .size_full(),
    )
}
