// After gpui-base's virtual list (only the visible rows exist) on the generic scroll view's motion, calmer: the same
// finger-following, rubber-banded, flinging axis and growing thumb as [`super::scroll`], with rows on the 44 px
// target separated by space.

//! The generic virtual list: a scroll view of many fixed-height rows of which only the visible ones are built.

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};

use super::kit::*;
pub use super::scroll::{ScrollIn, ScrollModel, ScrollTokens, ScrollTuning};
use super::scroll::{ScrollMetrics, paint_thumb, scroll_parts};
use crate::{ActiveTheme as _, Scrollbars};

/// The virtual list's sizes: the scroll view's, with rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualMetrics {
    /// The scroll view's sizes (its content is `n` rows).
    pub scroll: ScrollMetrics,
    /// A row's height: T = 44.
    pub row: f32,
    /// The space between rows: u = 2 (no dividers, Avoid #6).
    pub gap: f32,
    /// Rows.
    pub n: usize,
}

impl VirtualMetrics {
    /// `n` rows in a `view_h` viewport.
    pub const fn derive(b: Base, view_h: f32, n: usize) -> Self {
        let (row, gap) = (b.target, b.u);
        Self {
            scroll: ScrollMetrics::derive(b, view_h, n as f32 * (row + gap) - gap),
            row,
            gap,
            n,
        }
    }
    /// A row's top to the next's.
    pub fn pitch(&self) -> f32 {
        self.row + self.gap
    }
}

/// The virtual list's geometry table: the scroll view's rows, then the rows'.
pub fn geometry(m: &VirtualMetrics, t: &ScrollTuning) -> Vec<Rule> {
    let mut rows = super::scroll::geometry(&m.scroll, t);
    rows.push(rule(
        "row",
        "row height",
        m.row,
        "T = 44",
        "Fitts: every row is a touch target.",
        When::Always,
        Measure::Height("row-a"),
    ));
    rows.push(rule(
        "row",
        "row gap",
        m.gap,
        "u = 2",
        "Owner's Avoid #6: space, not dividers.",
        When::Always,
        Measure::Distance(("row-a", Side::Bottom), ("row-b", Side::Top)),
    ));
    rows.push(rule(
        "row",
        "only the visible rows exist",
        0.,
        "rows built = ceil(view / pitch) + 1",
        "A million rows cost what a screenful does.",
        When::Spec,
        Measure::None,
    ));
    rows.push(ring_rule(&m.scroll.base));
    tolerate(rows)
}

/// A row builder: index → its element.
pub type RowFn = Rc<dyn Fn(usize, &mut App) -> AnyElement>;

/// The visible rows' range for an offset: (first, last + 1).
pub fn visible(m: &VirtualMetrics, offset: f32) -> (usize, usize) {
    // A zero or negative pitch (both fields are pub) divides to infinity; saturate instead.
    let pitch = m.pitch();
    if pitch.partial_cmp(&0.) != Some(std::cmp::Ordering::Greater) {
        return (0, m.n.min(1));
    }
    let first = (offset.max(0.) / pitch).floor() as usize;
    let last = ((offset.max(0.) + m.scroll.view_h) / pitch).ceil() as usize;
    (first.min(m.n), last.saturating_add(1).min(m.n))
}

/// The parts: the scroll view's, plus the first two visible rows.
pub fn virtual_parts(
    model: &ScrollModel,
    m: &VirtualMetrics,
    origin: (f32, f32),
    scale: f32,
) -> Vec<Part> {
    let mut parts = scroll_parts(model, origin, scale);
    let (first, _) = visible(m, model.offset());
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, row, pitch) = (
        dev(model.width * scale),
        even(m.row * scale),
        dev(m.pitch() * scale),
    );
    let top = |i: usize| y + dev(model.axis.pos.x * scale) + dev(i as f32 * pitch);
    for (name, i) in [("row-a", first), ("row-b", first + 1)] {
        parts.push(Part {
            name,
            bounds: rect(x, top(i), w, row),
            opacity: f32::from(u8::from(i < m.n)),
        });
    }
    parts
}

/// The generic virtual list element.
#[derive(IntoElement)]
pub struct ElasticVirtualList {
    state: Entity<ContainerState<ScrollModel>>,
    metrics: VirtualMetrics,
    width: f32,
    label: SharedString,
    row: RowFn,
    tuning: Option<ScrollTuning>,
    scrollbars: Scrollbars,
    on_parts: Option<PartsHook>,
}

impl ElasticVirtualList {
    /// A list over `state` (made with `ScrollModel::new(metrics.scroll, ..)`).
    pub fn new(
        state: &Entity<ContainerState<ScrollModel>>,
        metrics: VirtualMetrics,
        row: impl Fn(usize, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            state: state.clone(),
            metrics,
            width: 320.,
            label: text(Text::List).into(),
            row: Rc::new(row),
            tuning: None,
            scrollbars: Scrollbars::Auto,
            on_parts: None,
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
    /// When the thumb shows, as [`ElasticScroll::scrollbar`](super::scroll::ElasticScroll::scrollbar).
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

impl RenderOnce for ElasticVirtualList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tuning = self
            .tuning
            .unwrap_or(cx.theme().parts.containers.scroll.tuning);
        let state = self.state.clone();
        let (width, m, scrollbars) = (self.width, self.metrics, self.scrollbars);
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.model.width = width;
            s.model.metrics = m.scroll;
            s.model.scrollbar = scrollbars;
        });
        let model = state.read(cx).model.clone();
        let c = cx.theme().colors;
        let dis = state.read(cx).disabled;
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let (first, last) = visible(&m, model.offset());
        let rows: Vec<AnyElement> = (first..last)
            .map(|i| {
                let top = (model.axis.pos.x + i as f32 * m.pitch()).round();
                div()
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .w(px(width))
                    .h(px(m.row))
                    .child((self.row)(i, cx))
                    .into_any_element()
            })
            .collect();
        let hook = self.on_parts;
        div()
            .id(("elastic-virtual-list", state.entity_id()))
            .track_focus(&focus)
            .role(Role::List)
            .aria_label(self.label)
            .aria_disabled(dis)
            .relative()
            .w(px(width))
            .h(px(m.scroll.view_h))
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
                    .children(rows)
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
                                    let parts = virtual_parts(
                                        model,
                                        &m,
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
            .child(ring_overlay(
                &state,
                m.scroll.base,
                "viewport",
                0.,
                move |model, b, s| {
                    virtual_parts(model, &m, (f32::from(b.origin.x), f32::from(b.origin.y)), s)
                },
            ))
    }
}
