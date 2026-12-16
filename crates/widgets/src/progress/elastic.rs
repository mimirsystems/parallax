// Written for Parallax from the owner's baseline (the owner's design has no progress widget): the value is a
// critically damped spring, so a new reading glides from where the fill is and an interrupted glide keeps its speed;
// the ring starts at the top and runs clockwise as Flutter's `CircularProgressIndicator` (`_startAngle`).

//! The generic progress indicator: a bar or a ring showing a fraction. The shown value glides to each new reading
//! and never jumps ([`ProgressModel`]).

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas,
    div, point, px,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::feedback::{
    Grid, Live, Measure, Motion, Part, Rule, Side, Timed, When, dev, even, even_const, fill_part,
    frame_of, keep_moving, polyline, rect, rule, spring_for, steps, tol_half,
};

/// The base numbers; every default in [`ProgressMetrics`] and [`ProgressTuning`] derives from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressBase {
    /// The shared grid.
    pub grid: Grid,
    /// The glide's damping ratio (1: no bounce, Encouraged #13).
    pub glide_zeta: f32,
}

impl ProgressBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        grid: Grid::DEFAULT,
        glide_zeta: 1.,
    };
}

impl Default for ProgressBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Sizes, logical px, derived from [`ProgressBase`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressMetrics {
    /// The base numbers these were derived from.
    pub base: ProgressBase,
    /// The bar's thickness and the ring's stroke: 2u = 4.
    pub thickness: f32,
    /// The ring's square: even(T) = 44.
    pub ring: f32,
}

impl ProgressMetrics {
    /// Every size from `b`.
    pub const fn derive(b: ProgressBase) -> Self {
        Self {
            base: b,
            thickness: 2. * b.grid.u,
            ring: even_const(b.grid.target),
        }
    }

    /// The owner's design, derived from [`ProgressBase::DEFAULT`].
    pub const DESIGN: Self = Self::derive(ProgressBase::DEFAULT);

    /// The ring's arc radius: (ring − thickness) / 2.
    pub fn radius(&self) -> f32 {
        (self.ring - self.thickness) / 2.
    }
}

impl Default for ProgressMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressTuning {
    /// The glide spring: (ω², 2ζω) from ζ and the medium duration.
    pub glide: (f32, f32),
}

impl ProgressTuning {
    /// The feel from `m`.
    pub fn derive(m: &ProgressMetrics) -> Self {
        Self {
            glide: spring_for(m.base.glide_zeta, m.base.grid.medium),
        }
    }

    /// The calmer feel.
    pub fn calm() -> Self {
        Self::derive(&ProgressMetrics::DESIGN)
    }
}

impl Default for ProgressTuning {
    fn default() -> Self {
        Self::calm()
    }
}

/// The theme's defaults (`theme.parts.elastic_progress`); instance over theme over derived.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ElasticProgressTokens {
    /// Sizes.
    pub metrics: ProgressMetrics,
    /// The feel.
    pub tuning: ProgressTuning,
}

/// A bar or a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A horizontal capsule track and fill.
    Bar,
    /// A circular track and arc from the top, clockwise.
    Ring,
}

/// The geometry table for `shape`.
pub fn geometry(shape: Shape, m: &ProgressMetrics, t: &ProgressTuning) -> Vec<Rule> {
    let g = &m.base.grid;
    let mut rows = vec![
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
            "base",
            "thickness",
            m.thickness,
            "2u = 4",
            "Material and iOS bars are 4 pt; the ring's stroke is the same line weight: one weight across the widgets.",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.extend(match shape {
        Shape::Bar => vec![
            rule("track", "track height", m.thickness, "h = 2u", "As the base row; even, so it centres on a whole pixel.", When::Always, Measure::Height("track")),
            rule("track", "track radius", m.thickness / 2., "r = h / 2", "A real capsule: a track is the thing a fill slides in (owner's Avoid #1 allows it). Avoid #8: no border.", When::Always, Measure::Radius("track")),
            rule("fill", "fill height", m.thickness, "fill_h = track_h", "Flush: no inset, so no gap can open at any value (concentric with the track).", When::Always, Measure::Height("fill")),
            rule("fill", "fill at the start", 0., "fill_left − track_left = 0", "The fill grows from the start edge.", When::Always, Measure::Distance(("track", Side::Left), ("fill", Side::Left))),
            rule("fill", "fill centred", 0., "fill_cy − track_cy = 0", "One centre line.", When::Always, Measure::Distance(("track", Side::CentreY), ("fill", Side::CentreY))),
            rule("fill", "fill radius", m.thickness / 2., "r = min(w, h) / 2", "Capsule while wider than tall, a narrowing capsule below that, so growing from 0 never pops.", When::Rest, Measure::Radius("fill")),
        ],
        Shape::Ring => vec![
            rule("ring", "ring square", m.ring, "even(T) = 44", "The touch-target square (Fitts), even so the centre is a whole pixel.", When::Always, Measure::Width("ring")),
            rule("ring", "ring square height", m.ring, "h = w", "A square.", When::Always, Measure::Height("ring")),
            rule("ring", "arc radius", m.radius(), "r = (ring − thickness) / 2", "The stroke's outer edge meets the square: concentric with it.", When::Spec, Measure::None),
            rule("ring", "start", -90., "−90°, clockwise", "From the top, as Flutter's CircularProgressIndicator (_startAngle) and iOS.", When::Spec, Measure::None),
        ],
    });
    rows.extend([
        rule("motion", "glide ζ", m.base.glide_zeta, "ζ = 1", "Owner's Encouraged #13 and \"never jump\": the shown value is a spring; no bounce.", When::Spec, Measure::None),
        rule("motion", "glide time", g.medium, "t = 0.3 s; ω = 5.83/t", "Material medium duration 300 ms. A reading that arrives mid-glide retargets with the speed kept.", When::Spec, Measure::None),
        rule("motion", "glide spring", t.glide.0, "k = ω²", "From ζ and time.", When::Spec, Measure::None),
        rule("motion", "glide damping", t.glide.1, "c = 2ζω", "From ζ and time.", When::Spec, Measure::None),
        rule("colour", "contrast", g.contrast, "track: first of secondary, input, ring, muted-fg with ≥ 3:1 on the surface; fill: primary", "WCAG 1.4.11 non-text contrast 3:1. Solid roles (Avoid #7); disabled uses muted roles.", When::Spec, Measure::None),
        rule("motion", "indeterminate", 0., "none", "Not built: this widget shows a known fraction. The spinner is the endless one. The owner decides.", When::Spec, Measure::None),
    ]);
    tol_half(rows)
}

/// Whether `rule` holds now.
pub fn applies(rule: &Rule, model: &ProgressModel) -> bool {
    let rest = !model.moving();
    match rule.when {
        When::Always => true,
        When::Rest => rest,
        When::RestAtMin => rest && model.target <= 0.,
        When::RestAtMax => rest && model.target >= 1.,
        When::Shown | When::Spec => false,
    }
}

/// One input to the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProgressInput {
    /// A new reading, a fraction 0..=1.
    Set(f32),
}

/// The progress motion: the shown fraction, a spring toward the reading.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressModel {
    /// The feel.
    pub tuning: ProgressTuning,
    /// The clock time reached, seconds.
    pub time: f64,
    /// The reading, 0..=1.
    pub target: f32,
    /// The shown fraction.
    pub shown: SpringState,
}

impl ProgressModel {
    /// At rest showing `value` at time `t`.
    pub fn new(value: f32, t: f64) -> Self {
        let value = value.clamp(0., 1.);
        Self {
            tuning: ProgressTuning::calm(),
            time: t,
            target: value,
            shown: SpringState { x: value, v: 0. },
        }
    }

    /// The shown fraction, 0..=1.
    pub fn fraction(&self) -> f32 {
        self.shown.x.clamp(0., 1.)
    }
}

impl Motion for ProgressModel {
    type Input = ProgressInput;

    fn time(&self) -> f64 {
        self.time
    }

    fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    fn advance_to(&mut self, t: f64) {
        let (target, tuning) = (self.target, self.tuning);
        let (mut time, mut shown) = (self.time, self.shown);
        steps(&mut time, t, |dt| {
            spring_step(&mut shown, target, tuning.glide.0, tuning.glide.1, dt);
        });
        (self.time, self.shown) = (time, shown);
    }

    fn apply(&mut self, timed: Timed<ProgressInput>) {
        self.advance_to(timed.t);
        match timed.input {
            ProgressInput::Set(v) => self.target = v.clamp(0., 1.),
        }
    }

    fn moving(&self) -> bool {
        !(self.shown.v == 0. && self.shown.x == self.target)
    }
}

/// What [`progress_parts`] needs besides the model.
#[derive(Clone, Copy)]
pub struct Frame {
    /// Bar or ring.
    pub shape: Shape,
    /// The top-left, logical px.
    pub origin: Point<gpui::Pixels>,
    /// The bar's length, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Sizes.
    pub metrics: ProgressMetrics,
}

/// The parts, device px. The bar's fill is whole pixels wide (GPUI rounds edges, so rounding here keeps the drawn
/// rectangle what is reported).
pub fn progress_parts(model: &ProgressModel, frame: &Frame) -> Vec<Part> {
    let s = frame.scale;
    let m = frame.metrics;
    let (ox, oy) = (
        dev(f32::from(frame.origin.x) * s),
        dev(f32::from(frame.origin.y) * s),
    );
    match frame.shape {
        Shape::Bar => {
            let (w, h) = (dev(frame.width * s), even(m.thickness * s));
            vec![
                Part {
                    name: "track",
                    bounds: rect(ox, oy, w, h),
                    opacity: 1.,
                },
                Part {
                    name: "fill",
                    bounds: rect(ox, oy, dev(model.fraction() * w), h),
                    opacity: 1.,
                },
            ]
        }
        Shape::Ring => {
            let d = even(m.ring * s);
            vec![Part {
                name: "ring",
                bounds: rect(ox, oy, d, d),
                opacity: 1.,
            }]
        }
    }
}

/// The ring's arc points, device px: from the top clockwise, `fraction` of a turn.
pub fn ring_points(centre: Point<f32>, radius: f32, fraction: f32) -> Vec<Point<f32>> {
    // Clamped first: an infinite fraction would size the point count at usize::MAX.
    let fraction = fraction.clamp(0., 1.);
    let n = ((fraction * 96.).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = -TAU / 4. + TAU * fraction * i as f32 / n as f32;
            point(centre.x + radius * a.cos(), centre.y + radius * a.sin())
        })
        .collect()
}

/// The colours, from the theme's roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    /// The track.
    pub track: gpui::Hsla,
    /// The fill.
    pub fill: gpui::Hsla,
}

impl Paints {
    /// From the theme, enabled or disabled.
    pub fn of(cx: &App, disabled: bool, min_contrast: f32) -> Self {
        let c = cx.theme().colors;
        match disabled {
            false => Self {
                track: crate::feedback::quiet_track(&c, c.surface, min_contrast),
                fill: c.primary,
            },
            true => Self {
                track: c.muted,
                fill: c.muted_foreground,
            },
        }
    }
}

/// The parts hook.
type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The generic progress element.
#[derive(IntoElement)]
pub struct ElasticProgress {
    state: Entity<Live<ProgressModel>>,
    shape: Shape,
    sizing: crate::Width,
    max_w: Option<f32>,
    label: SharedString,
    metrics: Option<ProgressMetrics>,
    tuning: Option<ProgressTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticProgress {
    /// A bar `width` px long over `state`.
    pub fn bar(state: &Entity<Live<ProgressModel>>, width: f32) -> Self {
        Self::of(state, Shape::Bar, width)
    }

    /// A ring over `state`.
    pub fn ring(state: &Entity<Live<ProgressModel>>) -> Self {
        Self::of(state, Shape::Ring, 0.)
    }

    fn of(state: &Entity<Live<ProgressModel>>, shape: Shape, width: f32) -> Self {
        Self {
            state: state.clone(),
            shape,
            sizing: crate::Width::Fixed(width),
            max_w: None,
            label: "Progress".into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ProgressMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ProgressTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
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

    /// Debug hook: every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticProgress {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.elastic_progress;
        let metrics = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| s.model.tuning = tuning);
        let on_parts = self.on_parts;
        let shape = self.shape;
        // Shape → element id, sizing and height: a bar takes its width as asked; a ring is its own square. The id
        // names the shape, so a bar and a ring over one state (the guide's demo) are two accessibility nodes.
        let (id, sizing, h) = match shape {
            Shape::Bar => ("elastic-progress-bar", self.sizing, metrics.thickness),
            Shape::Ring => (
                "elastic-progress-ring",
                crate::Width::Fixed(metrics.ring),
                metrics.ring,
            ),
        };
        let target = f64::from(state.read(cx).model.target);
        let root = div()
            .id((id, state.entity_id()))
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(1.)
            .aria_numeric_value(target);
        // Its least width while filling: the bar's thickness, so it still reads as a bar; it hugs nothing.
        sizing
            .apply(root, metrics.thickness, metrics.thickness, self.max_w)
            .h(px(h))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, _, window, cx| {
                        let s = window.scale_factor();
                        let (model, disabled) = frame_of(&state, cx);
                        let paints = Paints::of(cx, disabled, metrics.base.grid.contrast);
                        let frame = Frame {
                            shape,
                            origin: bounds.origin,
                            width: f32::from(bounds.size.width),
                            scale: s,
                            metrics,
                        };
                        let parts = progress_parts(&model, &frame);
                        match shape {
                            Shape::Bar => {
                                let (track, fill) = (parts[0].bounds, parts[1].bounds);
                                fill_part(window, &track, s, track.size.height / 2., paints.track);
                                if fill.size.width > 0. {
                                    fill_part(
                                        window,
                                        &fill,
                                        s,
                                        fill.size.width.min(fill.size.height) / 2.,
                                        paints.fill,
                                    );
                                }
                            }
                            Shape::Ring => {
                                let b = parts[0].bounds;
                                let centre = point(
                                    b.origin.x + b.size.width / 2.,
                                    b.origin.y + b.size.height / 2.,
                                );
                                let stroke = dev(metrics.thickness * s);
                                let r = b.size.width / 2. - stroke / 2.;
                                polyline(
                                    window,
                                    &ring_points(centre, r, 1.),
                                    s,
                                    stroke,
                                    paints.track,
                                );
                                let f = model.fraction();
                                let arc = ring_points(centre, r, f);
                                let length = TAU * r * f;
                                // A short arc's weight scales with its length, so growing from 0 never pops a dot.
                                if length > 0.01 {
                                    polyline(window, &arc, s, stroke.min(length), paints.fill);
                                }
                            }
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
