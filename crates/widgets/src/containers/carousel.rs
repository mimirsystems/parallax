// Ported from the owner's design: the touch pager (touch-*.ts: the page follows the finger, a release carries the
// finger's speed and snaps to the page it would stop nearest to), with Flutter's PageView snap on the same rule.
// Changed ("calmer"): a critically damped snap, no bounce; one shared marker travels along the dots (Encouraged #20).

//! The generic carousel: pages that follow the finger and snap with the finger's speed carried, with a travelling
//! page marker.

use crate::i18n::{Text, text};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::ActiveTheme as _;

/// The carousel's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselMetrics {
    /// The base numbers.
    pub base: Base,
    /// The viewport's width, px (the app's).
    pub view_w: f32,
    /// The viewport's height, px (the app's).
    pub view_h: f32,
    /// The space between pages: 4u = 8.
    pub gap: f32,
    /// The marker's diameter: 4u = 8.
    pub dot: f32,
    /// The active marker's width: 3 · dot = 12u = 24 (an elongated capsule; the other dots stay circles).
    pub marker_w: f32,
    /// The distance between dot centres: T = 44, so every dot is a touch target of its own (Fitts).
    pub dot_pitch: f32,
    /// The indicator row's height: T = 44, the dots' hit targets' height.
    pub dots_h: f32,
}

impl CarouselMetrics {
    /// Every size from `b`, for a viewport.
    pub const fn derive(b: Base, view_w: f32, view_h: f32) -> Self {
        Self {
            base: b,
            view_w,
            view_h,
            gap: 4. * b.u,
            dot: 4. * b.u,
            marker_w: 12. * b.u,
            dot_pitch: b.target,
            dots_h: b.target,
        }
    }
    /// The owner's design: a 320 × 160 viewport.
    pub const DESIGN: Self = Self::derive(Base::DEFAULT, 320., 160.);
    /// One page's pitch.
    pub fn pitch(&self) -> f32 {
        self.view_w + self.gap
    }
}

impl Default for CarouselMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The carousel's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselTuning {
    /// The axis: settle, fling drag, band.
    pub axis: AxisTune,
    /// The least fling speed that turns the page, px/s: 365.
    pub fling_min: f32,
    /// The marker's trailing edge: a detail spring, a beat behind the leading one (Overlap).
    pub tail: (f32, f32),
}

impl CarouselTuning {
    /// The feel from `m`.
    pub fn derive(m: &CarouselMetrics) -> Self {
        Self {
            axis: AxisTune::of(&m.base),
            fling_min: 365.,
            tail: m.base.detail(),
        }
    }
}

impl Default for CarouselTuning {
    fn default() -> Self {
        Self::derive(&CarouselMetrics::DESIGN)
    }
}

/// The carousel's defaults in the theme (`theme.parts.containers.carousel`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CarouselTokens {
    /// Sizes.
    pub metrics: CarouselMetrics,
    /// The feel.
    pub tuning: CarouselTuning,
}

/// The carousel's geometry table.
pub fn geometry(m: &CarouselMetrics, t: &CarouselTuning) -> Vec<Rule> {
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
            "page",
            "page gap",
            m.gap,
            "4u = 8",
            "Pages are told apart by space, not borders (Avoid #8).",
            When::RestAtMin,
            Measure::Distance(("page-a", Side::Right), ("page-b", Side::Left)),
        ),
        rule(
            "page",
            "page width",
            m.view_w,
            "page = viewport",
            "One page fills the viewport at rest.",
            When::RestAtMin,
            Measure::Width("page-a"),
        ),
        rule(
            "dots",
            "marker height",
            m.dot,
            "4u = 8",
            "The marker is as tall as the dots, so it covers its dot exactly.",
            When::Always,
            Measure::Height("marker"),
        ),
        rule(
            "dots",
            "marker width at rest",
            m.marker_w,
            "3 · dot = 12u = 24",
            "An elongated capsule marks the active page (a real capsule: Avoid #1 allows it); the other dots stay 8 px circles. Its edges are whole pixels about the dot's centre.",
            When::Rest,
            Measure::Width("marker"),
        ),
        rule(
            "motion",
            "marker stretch",
            t.tail.0,
            "leading edge follows the pages, trailing edge a detail spring (0.1 s)",
            "Morph over teleport (Overlap): the capsule stretches toward the next dot and contracts, its trailing edge a beat behind; the dot row's width never changes.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "a fling moves at most one page",
            t.fling_min,
            "target = start ± 1: past 1/2 page of drag or over 365 px/s",
            "Like iOS and Android paging (Flutter PageView snapping): velocity only decides between staying and the neighbour; the carried speed is clamped so the critically damped settle never passes the page (no overshoot).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "dots",
            "dot pitch",
            m.dot_pitch,
            "T = 44",
            "Each dot is drawn at 8 px but takes a 44 px hit target (Fitts; HIG 44 pt, Material 48 dp): a click on its slot springs to that page.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "dots",
            "dot hit target (width)",
            m.dot_pitch,
            "slot = T = 44",
            "Fitts: a click anywhere in the dot's 44 px slot goes to its page.",
            When::Always,
            Measure::Width("hit-0"),
        ),
        rule(
            "dots",
            "dot hit target (height)",
            m.dots_h,
            "slot = T = 44",
            "Fitts.",
            When::Always,
            Measure::Height("hit-0"),
        ),
        rule(
            "dots",
            "marker on its dot",
            0.,
            "marker_cx − dot_cx = 0 at rest on page 0",
            "The shared marker lands exactly on its dot.",
            When::RestAtMin,
            Measure::Distance(("dot-0", Side::CentreX), ("marker", Side::CentreX)),
        ),
        rule(
            "dots",
            "dots centred",
            0.,
            "dots_cx − viewport_cx = 0",
            "The dot row is centred under the pages.",
            When::Always,
            Measure::Distance(("viewport", Side::CentreX), ("dots", Side::CentreX)),
        ),
        rule(
            "dots",
            "dots row height",
            m.dots_h,
            "T = 44",
            "The hit targets' height (Fitts). Swipe, arrow keys and the dots all move between pages.",
            When::Always,
            Measure::Height("dots"),
        ),
        rule(
            "motion",
            "snap ω², 2ζω",
            t.axis.settle.0,
            "ζ = 1, t = 0.3 s",
            "Snaps to the page the finger would stop nearest to (position + v/drag), carrying its speed; no bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            t.axis.band,
            "k = 2T = 88",
            "Encouraged #19: past the first and last page the pages follow the finger with a band.",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.push(ring_rule(&m.base));
    tolerate(rows)
}

/// The carousel's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CarouselIn {
    /// Go by this many pages.
    Go(i32),
    /// Go to page `i`.
    To(usize),
}

/// The carousel's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct CarouselModel {
    /// The feel.
    pub tuning: CarouselTuning,
    /// The sizes.
    pub metrics: CarouselMetrics,
    /// The clock time reached.
    pub time: f64,
    /// Pages.
    pub n: usize,
    /// The pages' position: −(page · pitch).
    pub axis: Axis,
    /// The dot a pointer went down on.
    pub dot_down: Option<usize>,
    /// The marker's left edge along the dot row, px from the first dot's centre.
    pub left: SpringState,
    /// The marker's right edge.
    pub right: SpringState,
}

impl CarouselModel {
    /// `n` pages at page 0, at time `t`.
    pub fn new(m: CarouselMetrics, n: usize, t: f64) -> Self {
        let mut axis = Axis::new(0., -(n.saturating_sub(1) as f32) * m.pitch(), 0.);
        axis.page = m.pitch();
        Self {
            tuning: CarouselTuning::derive(&m),
            metrics: m,
            time: t,
            n,
            axis,
            dot_down: None,
            left: SpringState {
                x: -m.marker_w / 2.,
                v: 0.,
            },
            right: SpringState {
                x: m.marker_w / 2.,
                v: 0.,
            },
        }
    }

    /// A finger let go: it moves at most one page from where the drag began. Past half a page of drag, or a fling over
    /// the least speed, goes to the neighbour; the carried speed is clamped so the settle cannot pass the page.
    fn release_paged(&mut self) {
        let Grip::Held { from_pos, .. } = self.axis.grip else {
            return;
        };
        let (pitch, tune) = (self.metrics.pitch(), self.tuning);
        let start = (-from_pos / pitch).round() as i64;
        let (d, v) = (self.axis.pos.x - from_pos, self.axis.vel);
        let dir = if d.abs() > pitch / 2. {
            -d.signum() as i64
        } else if v.abs() > tune.fling_min {
            -v.signum() as i64
        } else {
            0
        };
        let target = (start + dir).clamp(0, self.n.saturating_sub(1) as i64) as usize;
        self.axis.up(&tune.axis);
        self.go_to(target);
        let gap = self.axis.rest.map_or(0., |r| r - self.axis.pos.x);
        let top = tune.axis.settle.0.sqrt() * gap.abs();
        if gap * self.axis.pos.v > 0. && self.axis.pos.v.abs() > top {
            self.axis.pos.v = top * gap.signum();
        }
    }

    /// The dot whose slot holds x (px along the carousel), if any.
    fn dot_at(&self, x: f32) -> Option<usize> {
        let m = self.metrics;
        let left = (m.view_w - self.n as f32 * m.dot_pitch) / 2.;
        let i = ((x - left) / m.dot_pitch).floor();
        (i >= 0. && (i as usize) < self.n).then_some(i as usize)
    }

    /// The page the carousel is on (or heads to), as a fraction.
    pub fn at(&self) -> f32 {
        -self.axis.pos.x / self.metrics.pitch()
    }

    fn go_to(&mut self, page: usize) {
        let target = -(page.min(self.n.saturating_sub(1)) as f32) * self.metrics.pitch();
        self.axis.rest = Some(target);
    }
}

impl Motion for CarouselModel {
    type Own = CarouselIn;
    // The pages follow the finger across.
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Horizontal);
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        self.axis.page = self.metrics.pitch();
        self.axis.lo = -(self.n.saturating_sub(1) as f32) * self.metrics.pitch();
        // Pages can go: a rest beyond the last one heads back to the last page still shown.
        if let Some(rest) = self.axis.rest {
            self.axis.rest = Some(rest.clamp(self.axis.lo, self.axis.hi));
        }
        let tune = self.tuning.axis;
        self.axis.step(&tune, dt);
        // The marker's leading edge follows the pages exactly; its trailing edge springs after it.
        let (m, tail) = (self.metrics, self.tuning.tail);
        let c = self.at().clamp(0., self.n.saturating_sub(1) as f32) * m.dot_pitch;
        let (dl, dr) = (c - m.marker_w / 2., c + m.marker_w / 2.);
        if dr >= self.right.x {
            self.right = SpringState { x: dr, v: 0. };
        } else {
            spring_step(&mut self.right, dr, tail.0, tail.1, dt);
        }
        if dl <= self.left.x {
            self.left = SpringState { x: dl, v: 0. };
        } else {
            spring_step(&mut self.left, dl, tail.0, tail.1, dt);
        }
    }
    fn input(&mut self, input: Act<CarouselIn>) {
        let here = self
            .axis
            .rest
            .map_or(self.at(), |r| -r / self.metrics.pitch())
            .round() as i64;
        match input {
            Act::Own(CarouselIn::Go(d)) => self.go_to((here + i64::from(d)).max(0) as usize),
            Act::Own(CarouselIn::To(i)) => self.go_to(i),
            Act::Ptr(Ptr::Down(x, y)) => {
                if y >= self.metrics.view_h {
                    // A press on the dots' row: the dot whose 44 px slot it is in (if any).
                    self.dot_down = self.dot_at(x);
                } else {
                    self.axis.down(x);
                }
            }
            Act::Ptr(Ptr::Move(x, _)) => self.axis.moved(x),
            Act::Ptr(Ptr::Up) => match self.dot_down.take() {
                Some(i) => self.go_to(i),
                None => self.release_paged(),
            },
            Act::Ptr(Ptr::Wheel(dx, dy)) => {
                // A tick turns one page from where it is; ticks while a turn runs are ignored.
                let d = if dx == 0. { dy } else { dx };
                if d != 0. && !(self.axis.rest.is_some() && self.axis.moving()) {
                    self.go_to((here - d.signum() as i64).max(0) as usize);
                }
            }
            Act::Ptr(Ptr::Leave) => {}
        }
    }
    fn moving(&self) -> bool {
        let m = self.metrics;
        let c = self.at().clamp(0., self.n.saturating_sub(1) as f32) * m.dot_pitch;
        self.axis.moving()
            || self.left.x != c - m.marker_w / 2.
            || self.right.x != c + m.marker_w / 2.
    }
    fn held(&self) -> bool {
        matches!(self.axis.grip, Grip::Held { .. }) || self.dot_down.is_some()
    }
    fn released(&mut self) {
        self.dot_down = None;
        self.axis.grip = Grip::Free;
    }
    fn key(&self, key: &str) -> Option<CarouselIn> {
        match key {
            "right" => Some(CarouselIn::Go(1)),
            "left" => Some(CarouselIn::Go(-1)),
            "home" => Some(CarouselIn::To(0)),
            "end" => Some(CarouselIn::To(self.n.saturating_sub(1))),
            _ => None,
        }
    }
}

/// The carousel's parts, whole device pixels.
pub fn carousel_parts(model: &CarouselModel, origin: (f32, f32), scale: f32) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, h) = (dev(m.view_w * scale), dev(m.view_h * scale));
    let (pitch, dot, dp) = (
        dev(m.pitch() * scale),
        even(m.dot * scale),
        dev(m.dot_pitch * scale),
    );
    let page_x = |i: f32| x + dev(model.axis.pos.x * scale) + dev(i * pitch);
    let row_h = even(m.dots_h * scale);
    let dots_w = model.n as f32 * dp;
    let dots_w = even(dots_w);
    let dots_x = x + (w - dots_w) / 2.;
    let cy = y + h + row_h / 2.;
    // The marker's edges are the model's two springs, from the first dot's centre; each on a whole pixel.
    let first = dots_x + dp / 2.;
    let (ml, mr) = (
        first + dev(model.left.x * scale),
        first + dev(model.right.x * scale),
    );
    vec![
        Part {
            name: "viewport",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "page-a",
            bounds: rect(page_x(0.), y, w, h),
            opacity: 1.,
        },
        Part {
            name: "page-b",
            bounds: rect(page_x(1.), y, w, h),
            opacity: f32::from(u8::from(model.n > 1)),
        },
        Part {
            name: "dots",
            bounds: rect(dots_x, y + h, dots_w, row_h),
            opacity: 1.,
        },
        Part {
            name: "dot-0",
            bounds: rect(dots_x + (dp - dot) / 2., cy - dot / 2., dot, dot),
            opacity: 1.,
        },
        Part {
            name: "hit-0",
            bounds: rect(dots_x, y + h, dp, row_h),
            opacity: 1.,
        },
        Part {
            name: "marker",
            bounds: rect(ml, cy - dot / 2., mr - ml, dot),
            opacity: 1.,
        },
    ]
}

/// The generic carousel element: one child per page.
#[derive(IntoElement)]
pub struct ElasticCarousel {
    state: Entity<ContainerState<CarouselModel>>,
    label: SharedString,
    tuning: Option<CarouselTuning>,
    on_parts: Option<PartsHook>,
    children: Vec<AnyElement>,
}

impl ElasticCarousel {
    /// A carousel over `state`.
    pub fn new(state: &Entity<ContainerState<CarouselModel>>) -> Self {
        Self {
            state: state.clone(),
            label: text(Text::Carousel).into(),
            tuning: None,
            on_parts: None,
            children: Vec::new(),
        }
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: CarouselTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl ParentElement for ElasticCarousel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ElasticCarousel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.carousel;
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let n = self.children.len();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.model.n = n;
        });
        let model = state.read(cx).model.clone();
        let m = model.metrics;
        let c = cx.theme().colors;
        let dis = state.read(cx).disabled;
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let pages: Vec<AnyElement> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let left = (i as f32 * m.pitch() + model.axis.pos.x).round();
                div()
                    .absolute()
                    .top_0()
                    .left(px(left))
                    .w(px(m.view_w))
                    .h(px(m.view_h))
                    .child(child)
                    .into_any_element()
            })
            .collect();
        let hook = self.on_parts;
        div()
            .id(("elastic-carousel", state.entity_id()))
            .track_focus(&focus)
            .role(Role::Group)
            .aria_label(self.label)
            .aria_disabled(dis)
            .relative()
            .w(px(m.view_w))
            .h(px(m.view_h + m.dots_h))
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
                    .relative()
                    .overflow_hidden()
                    .w(px(m.view_w))
                    .h(px(m.view_h))
                    .children(pages),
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
                            let parts = carousel_parts(
                                model,
                                (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                                s,
                            );
                            let dot = parts[4].bounds.size.width;
                            let d0 = parts[4].bounds;
                            let dp = dev(m.dot_pitch * s);
                            for i in 0..model.n {
                                let b =
                                    rect(d0.origin.x + dev(i as f32 * dp), d0.origin.y, dot, dot);
                                fill_part(
                                    window,
                                    &b,
                                    dot / 2.,
                                    s,
                                    if dis { c.muted } else { c.secondary },
                                );
                            }
                            fill_part(
                                window,
                                &parts[6].bounds,
                                dot / 2.,
                                s,
                                if dis { c.muted_foreground } else { c.primary },
                            );
                            parts
                        },
                    )),
            )
            .child(ring_overlay(
                &state,
                m.base,
                "viewport",
                8. * m.base.u,
                move |model, b, s| {
                    carousel_parts(model, (f32::from(b.origin.x), f32::from(b.origin.y)), s)
                },
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dropping pages moves a rest beyond the new last page back to it, instead of settling off the end.
    #[test]
    fn dropping_pages_clamps_the_rest() {
        let mut model = CarouselModel::new(CarouselMetrics::default(), 3, 0.);
        model.axis.rest = Some(-2. * model.metrics.pitch());
        model.n = 1;
        model.step(1. / 60.);
        assert_eq!(model.axis.rest, Some(0.));
    }
}
