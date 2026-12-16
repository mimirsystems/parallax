// Ported from the owner's design: touch-physics.ts (the finger-following scroll with a rubber band past the ends and
// a fling that carries the finger's speed) and the iOS overlay scrollbar the owner's lists use (a thin thumb that
// thickens under the pointer). Changed ("calmer"): critically damped returns, a thumb that squashes at the edge
// instead of leaving the track, fades after an idle beat.

//! The generic scroll view and scrollbar: content that follows the finger, an overlay thumb that grows on hover.

use crate::i18n::{Text, text};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::kit::*;
use crate::{ActiveTheme as _, ScrollbarMode, Scrollbars};

/// The scroll view's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollMetrics {
    /// The base numbers.
    pub base: Base,
    /// The viewport's height, px (the app's).
    pub view_h: f32,
    /// The content's height, px (the app's).
    pub content_h: f32,
    /// The thumb's width at rest: u = 2.
    pub thumb_w: f32,
    /// The thumb's width under the pointer: 2u more = 6 (iOS and Material both thicken ~3×).
    pub thumb_grown: f32,
    /// The thumb's gap to the viewport's edge: u = 2.
    pub margin: f32,
    /// The thumb's least length: T = 44 (a grabbable target).
    pub thumb_min: f32,
    /// How far from the edge the pointer wakes the thumb: T/2... the hover zone's width: 3u + margin = 8.
    pub zone: f32,
    /// Idle time before the thumb fades, s: 0.8.
    pub idle: f32,
    /// A key's step as a share of the viewport: 0.1 (a line); paging uses 0.9.
    pub line: f32,
}

impl ScrollMetrics {
    /// Every size from `b`, for a viewport and content.
    pub const fn derive(b: Base, view_h: f32, content_h: f32) -> Self {
        Self {
            base: b,
            view_h,
            content_h,
            thumb_w: b.u,
            thumb_grown: 3. * b.u,
            margin: b.u,
            thumb_min: b.target,
            zone: 4. * b.u,
            idle: 0.8,
            line: 0.1,
        }
    }
    /// The owner's design: a 240 px view of 800 px.
    pub const DESIGN: Self = Self::derive(Base::DEFAULT, 240., 800.);

    /// How far the content scrolls, px.
    pub fn range(&self) -> f32 {
        (self.content_h - self.view_h).max(0.)
    }
}

impl Default for ScrollMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The scroll view's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollTuning {
    /// The axis: settle spring, fling drag, band.
    pub axis: AxisTune,
    /// The thumb's grow spring.
    pub grow: (f32, f32),
    /// The thumb's fade spring.
    pub fade: (f32, f32),
}

impl ScrollTuning {
    /// The feel from `m`.
    pub fn derive(m: &ScrollMetrics) -> Self {
        let b = m.base;
        Self {
            axis: AxisTune::of(&b),
            grow: spring_for(1., b.settle_time * 2. / 3.),
            fade: b.detail(),
        }
    }
}

impl Default for ScrollTuning {
    fn default() -> Self {
        Self::derive(&ScrollMetrics::DESIGN)
    }
}

/// The scroll view's defaults in the theme (`theme.parts.containers.scroll`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScrollTokens {
    /// Sizes.
    pub metrics: ScrollMetrics,
    /// The feel.
    pub tuning: ScrollTuning,
}

/// The scroll view's geometry table.
pub fn geometry(m: &ScrollMetrics, t: &ScrollTuning) -> Vec<Rule> {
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
            "thumb",
            "thumb width at rest",
            m.thumb_w,
            "u = 2",
            "A hairline that does not hide content (iOS 2.5, Android 4).",
            When::Rest,
            Measure::Width("thumb"),
        ),
        rule(
            "thumb",
            "thumb width grown",
            m.thumb_grown,
            "3u = 6",
            "Grows on hover so the pointer can hit it (Fitts) without taking space at rest.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "thumb",
            "thumb margin",
            m.margin,
            "u = 2",
            "Gap from the viewport's edge, kept while it grows (the thumb's right edge is fixed).",
            When::Always,
            Measure::Distance(("thumb", Side::Right), ("viewport", Side::Right)),
        ),
        rule(
            "thumb",
            "thumb radius",
            m.thumb_w / 2.,
            "r = w / 2",
            "A real capsule (owner's Avoid #1 allows it).",
            When::Rest,
            Measure::Radius("thumb"),
        ),
        rule(
            "thumb",
            "least length",
            m.thumb_min,
            "T = 44",
            "A thumb shorter than the touch target cannot be grabbed (Fitts); it squashes below it only at the edge.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "thumb",
            "inside the track",
            0.,
            "thumb_top ≥ viewport_top, thumb_bottom ≤ viewport_bottom",
            "The thumb squashes at an overscrolled end instead of leaving the viewport.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "content",
            "content flush at the start",
            0.,
            "content_top − viewport_top = 0 at rest at the top",
            "No gap above the content at rest.",
            When::RestAtMin,
            Measure::Distance(("viewport", Side::Top), ("content", Side::Top)),
        ),
        rule(
            "motion",
            "return ω², 2ζω",
            t.axis.settle.0,
            "ζ = 1, t = 0.3 s",
            "Overscroll returns without a bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "rubber band",
            t.axis.band,
            "k = 2T = 88",
            "Encouraged #19: the content follows the finger past the end with a band that asymptotes at 88 px.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "fling drag",
            t.axis.drag,
            "ln(1/0.135) ≈ 2 per s",
            "UIScrollView's normal deceleration (0.998 per ms); the finger's speed is carried.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "grow ω², 2ζω",
            t.grow.0,
            "ζ = 1, t = 0.2 s",
            "The thumb thickens from what is on screen.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "idle",
            m.idle,
            "0.8 s",
            "The thumb fades a beat after the motion stops; no principle fixes the number (iOS ~1.0 s, Android 0.3 s + 2 s).",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.push(ring_rule(&m.base));
    tolerate(rows)
}

/// The scroll view's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollIn {
    /// Scroll by this many px (positive: toward the end), as a wheel tick: animated.
    By(f32),
    /// Scroll to the start (false) or the end (true).
    Edge(bool),
}

/// The scroll view's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollModel {
    /// The feel.
    pub tuning: ScrollTuning,
    /// The sizes.
    pub metrics: ScrollMetrics,
    /// The clock time reached.
    pub time: f64,
    /// The viewport's width, px (the element sets it).
    pub width: f32,
    /// The content's position: −offset.
    pub axis: Axis,
    /// The pointer is over the thumb's zone.
    pub hovering: bool,
    /// A drag on the thumb: where in the thumb it was grabbed, px.
    pub grab: Option<f32>,
    /// 0 thin, 1 grown.
    pub grow: SpringState,
    /// 0 hidden, 1 shown.
    pub shown: SpringState,
    /// Seconds since anything moved.
    pub still: f32,
    /// When the thumb shows: `Auto` is `Scrolling` here (the overlay thumb fades after `idle`); `Hidden` also takes
    /// away the thumb's grab zone.
    pub scrollbar: Scrollbars,
    /// The pointer is over the viewport (for `Hover`).
    pub inside: bool,
}

impl ScrollModel {
    /// At the start, at time `t`.
    pub fn new(m: ScrollMetrics, t: f64) -> Self {
        let at = |x| SpringState { x, v: 0. };
        Self {
            tuning: ScrollTuning::derive(&m),
            metrics: m,
            time: t,
            width: 320.,
            axis: Axis::new(0., -m.range(), 0.),
            hovering: false,
            grab: None,
            grow: at(0.),
            shown: at(0.),
            still: 0.,
            scrollbar: Scrollbars::Auto,
            inside: false,
        }
    }

    /// The offset into the content, px (never negative at rest; negative while pulled past the start).
    pub fn offset(&self) -> f32 {
        -self.axis.pos.x
    }

    /// The thumb's (top, length) in the track of height `view_h`, px, squashed by overscroll.
    pub fn thumb(&self, track_h: f32) -> (f32, f32) {
        let m = self.metrics;
        let full = (m.view_h / m.content_h.max(m.view_h) * track_h)
            .max(m.thumb_min)
            .min(track_h);
        let over = (self.axis.pos.x - self.axis.hi)
            .max(self.axis.lo - self.axis.pos.x)
            .max(0.);
        // The minimum thumb wins over the track only until the track itself: a track
        // shorter than `thumb_w` (a collapsed pane, a window mid-resize) must not make
        // the clamp below inverted, which panics.
        let len = (full - over).max(m.thumb_w).min(track_h.max(0.));
        let travel = track_h - full;
        let at = if m.range() > 0. {
            (self.offset() / m.range()).clamp(0., 1.)
        } else {
            0.
        };
        // At an overscrolled end the thumb keeps its edge on the track's edge and shortens from the other side.
        let top = if self.offset() > m.range() {
            track_h - len
        } else {
            at * travel
        };
        // `max` floors a negative track and turns a NaN one into 0: `clamp` panics on
        // an inverted or NaN bound.
        (top.clamp(0., (track_h - len).max(0.)), len)
    }

    /// The thumb's target opacity, 0 or 1, from the scrollbar setting. Setting → rule; add a row to extend.
    pub fn show_target(&self) -> f32 {
        let scrolling = self.still < self.metrics.idle;
        let show = match self.scrollbar {
            Scrollbars::Auto | Scrollbars::Mode(ScrollbarMode::Scrolling) => scrolling,
            Scrollbars::Mode(ScrollbarMode::Hover) => scrolling || self.inside,
            Scrollbars::Mode(ScrollbarMode::Always) => true,
            Scrollbars::Hidden => false,
        };
        f32::from(u8::from(show))
    }
}

impl Motion for ScrollModel {
    type Own = ScrollIn;
    // The content follows the finger up and down.
    const TOUCH_DRAG: Option<gpui::TouchDragKind> = Some(gpui::TouchDragKind::Vertical);
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        self.axis.lo = -self.metrics.range();
        match self.grab {
            Some(_) => {}
            None => self.axis.step(&t.axis, dt),
        }
        let alive = self.axis.moving() || self.hovering || self.grab.is_some();
        self.still = if alive { 0. } else { self.still + dt };
        spring_step(
            &mut self.grow,
            f32::from(u8::from(self.hovering || self.grab.is_some())),
            t.grow.0,
            t.grow.1,
            dt,
        );
        let show = self.show_target();
        spring_step(&mut self.shown, show, t.fade.0, t.fade.1, dt);
    }
    fn input(&mut self, input: Act<ScrollIn>) {
        let (m, t) = (self.metrics, self.tuning.axis);
        match input {
            Act::Own(ScrollIn::By(d)) => self.axis.wheel(-d, &t),
            Act::Own(ScrollIn::Edge(end)) => {
                let target = if end { -m.range() } else { 0. };
                self.axis.wheel(target - self.axis.pos.x, &t);
            }
            Act::Ptr(Ptr::Wheel(_, dy)) => self.axis.wheel(dy, &t),
            Act::Ptr(Ptr::Down(x, y)) => {
                let (top, len) = self.thumb(m.view_h);
                if self.in_zone(x) && (top..=top + len).contains(&y) {
                    self.grab = Some(y - top);
                } else if self.in_zone(x) {
                    // A press on the track jumps the thumb's centre there, as a drag from its middle.
                    self.grab = Some(len / 2.);
                    self.drag_to(y);
                } else {
                    self.axis.down(y);
                }
            }
            Act::Ptr(Ptr::Move(x, y)) => {
                self.inside = true;
                self.hovering = self.in_zone(x);
                if self.grab.is_some() {
                    self.drag_to(y);
                } else {
                    self.axis.moved(y);
                }
            }
            Act::Ptr(Ptr::Up) => {
                if self.grab.take().is_some() {
                    self.axis.vel = 0.;
                } else {
                    self.axis.up(&t);
                }
            }
            Act::Ptr(Ptr::Leave) => {
                self.hovering = false;
                self.inside = false;
            }
        }
    }
    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let shown = self.show_target();
        let grown = f32::from(u8::from(self.hovering || self.grab.is_some()));
        self.axis.moving()
            || !rest(&self.grow, grown)
            || !rest(&self.shown, shown)
            || self.still < self.metrics.idle + 0.5
    }
    fn held(&self) -> bool {
        self.grab.is_some() || matches!(self.axis.grip, Grip::Held { .. })
    }
    fn released(&mut self) {
        self.grab = None;
        self.axis.grip = Grip::Free;
    }
    fn key(&self, key: &str) -> Option<ScrollIn> {
        let m = self.metrics;
        // Key → input. Add a row to extend.
        match key {
            "down" => Some(ScrollIn::By(m.view_h * m.line * 4.)),
            "up" => Some(ScrollIn::By(-m.view_h * m.line * 4.)),
            "pagedown" | "space" => Some(ScrollIn::By(m.view_h * 0.9)),
            "pageup" => Some(ScrollIn::By(-m.view_h * 0.9)),
            "home" => Some(ScrollIn::Edge(false)),
            "end" => Some(ScrollIn::Edge(true)),
            _ => None,
        }
    }
}

impl ScrollModel {
    fn in_zone(&self, x: f32) -> bool {
        // A hidden thumb has nothing to grab: the whole width scrolls the content.
        self.scrollbar != Scrollbars::Hidden && x >= self.zone_left()
    }

    fn zone_left(&self) -> f32 {
        self.width - self.metrics.zone - self.metrics.margin
    }

    fn drag_to(&mut self, y: f32) {
        let m = self.metrics;
        let (_, len) = self.thumb(m.view_h);
        let travel = (m.view_h - len).max(1.);
        let grab = self.grab.unwrap_or(0.);
        let at = ((y - grab) / travel).clamp(0., 1.);
        self.axis.pos = SpringState {
            x: -at * m.range(),
            v: 0.,
        };
        self.axis.vel = 0.;
    }
}

/// The scroll view's parts, whole device pixels: the viewport, the content, the thumb.
pub fn scroll_parts(model: &ScrollModel, origin: (f32, f32), scale: f32) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, h) = (dev(model.width * scale), dev(m.view_h * scale));
    let top = y + dev(model.axis.pos.x * scale);
    // `thumb` works in logical px, like hit testing; scale its answer for the device-pixel parts.
    let (t_top, t_len) = model.thumb(m.view_h);
    let (t_top, t_len) = (dev(t_top * scale), dev(t_len * scale));
    let tw =
        even(m.thumb_w * scale + (m.thumb_grown - m.thumb_w) * scale * model.grow.x.clamp(0., 1.));
    let right = x + w - dev(m.margin * scale);
    vec![
        Part {
            name: "viewport",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "content",
            bounds: rect(x, top, w, dev(m.content_h * scale)),
            opacity: 1.,
        },
        Part {
            name: "thumb",
            bounds: rect(right - tw, y + t_top, tw, t_len),
            opacity: model.shown.x.clamp(0., 1.),
        },
    ]
}

/// Paints the thumb part in the muted role.
pub fn paint_thumb(window: &mut Window, parts: &[Part], scale: f32, color: gpui::Hsla) {
    if let Some(p) = parts
        .iter()
        .find(|p| p.name == "thumb")
        .filter(|p| p.opacity > 0.01)
    {
        let b = p.bounds;
        fill_part(
            window,
            &b,
            b.size.width / 2.,
            scale,
            gpui::hsla(color.h, color.s, color.l, color.a * p.opacity),
        );
    }
}

/// The generic scroll view element: children in a viewport.
#[derive(IntoElement)]
pub struct ElasticScroll {
    state: Entity<ContainerState<ScrollModel>>,
    width: f32,
    label: SharedString,
    tuning: Option<ScrollTuning>,
    on_parts: Option<PartsHook>,
    scrolls_to_top: bool,
    scrollbars: Scrollbars,
    children: Vec<AnyElement>,
}

impl ElasticScroll {
    /// A scroll view over `state`.
    pub fn new(state: &Entity<ContainerState<ScrollModel>>) -> Self {
        Self {
            state: state.clone(),
            width: 320.,
            label: text(Text::ScrollView).into(),
            tuning: None,
            on_parts: None,
            scrolls_to_top: true,
            scrollbars: Scrollbars::Auto,
            children: Vec::new(),
        }
    }
    /// The width, logical px.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: ScrollTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Whether a tap on the status bar (iOS) scrolls it to the start, as the Home key does (default true, as React
    /// Native's `scrollsToTop`). The frontmost scroll view that has it on takes the tap.
    pub fn scrolls_to_top(mut self, on: bool) -> Self {
        self.scrolls_to_top = on;
        self
    }
    /// When the thumb shows (default `Auto`, which is `Scrolling` here: it fades `idle` after the motion stops).
    /// `Hover` keeps it while the pointer is over the view, `Always` keeps it, `Hidden` drops it.
    pub fn scrollbar(mut self, scrollbars: Scrollbars) -> Self {
        self.scrollbars = scrollbars;
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl ParentElement for ElasticScroll {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ElasticScroll {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.scroll;
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        let (width, scrollbars) = (self.width, self.scrollbars);
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.model.width = width;
            s.model.scrollbar = scrollbars;
        });
        let model = state.read(cx).model.clone();
        let m = model.metrics;
        let c = cx.theme().colors;
        let dis = state.read(cx).disabled;
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let top_state = state.clone();
        let hook = self.on_parts;
        div()
            .id(("elastic-scroll", state.entity_id()))
            .track_focus(&focus)
            .role(Role::ScrollView)
            .aria_label(self.label)
            .aria_disabled(dis)
            .relative()
            .w(px(width))
            .h(px(m.view_h))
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
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(model.axis.pos.x.round()))
                            .w(px(width))
                            .h(px(m.content_h))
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
                                    let parts = scroll_parts(
                                        model,
                                        (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                                        s,
                                    );
                                    paint_thumb(
                                        window,
                                        &parts,
                                        s,
                                        if dis { c.muted } else { c.muted_foreground },
                                    );
                                    parts
                                },
                            )),
                    ),
            )
            .when(self.scrolls_to_top, |this| {
                this.child(crate::scroll_view::status_bar_layer(move |_, cx| {
                    top_state.update(cx, |s, cx| s.send(Act::Own(ScrollIn::Edge(false)), cx));
                }))
            })
            .child(ring_overlay(
                &state,
                m.base,
                "viewport",
                0.,
                move |model, b, s| {
                    scroll_parts(model, (f32::from(b.origin.x), f32::from(b.origin.y)), s)
                },
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The thumb's height is its logical geometry scaled, not the logical minimum inside a device-pixel track.
    #[test]
    fn a_scaled_thumb_keeps_its_minimum() {
        let m = ScrollMetrics::derive(Base::DEFAULT, 240., 1_000_000.);
        let model = ScrollModel::new(m, 0.);
        let (_, logical) = model.thumb(m.view_h);
        let parts = scroll_parts(&model, (0., 0.), 2.);
        let thumb = parts
            .iter()
            .find(|part| part.name == "thumb")
            .expect("thumb");
        assert_eq!(thumb.bounds.size.height, (logical * 2.).round());
    }

    /// A track shorter than the minimum thumb clamps the thumb into the track, not a panic.
    #[test]
    fn a_short_track_never_panics() {
        let m = ScrollMetrics::derive(Base::DEFAULT, 1., 1_000.);
        let model = ScrollModel::new(m, 0.);
        for track_h in [0., 1., m.thumb_w / 2.] {
            let (top, len) = model.thumb(track_h);
            assert!(
                len <= track_h.max(0.) && top >= 0. && top + len <= track_h.max(0.),
                "{track_h}"
            );
        }
    }

    /// A tap that catches a fling does not put the old speed back on release.
    #[test]
    fn catching_a_fling_stops_it() {
        let m = ScrollMetrics::derive(Base::DEFAULT, 240., 10_000.);
        let mut model = ScrollModel::new(m, 0.);
        model.axis.pos = SpringState { x: -500., v: 1500. };
        model.axis.vel = 1500.;
        model.axis.down(0.);
        model.axis.up(&model.tuning.axis);
        assert_eq!(model.axis.pos.v, 0.);
    }
}
