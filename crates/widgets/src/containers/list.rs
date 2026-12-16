// After the owner's .ur-list rows and gpui-base's list, calmer: rows sit on the 44 px target with spacing instead of
// dividers (the owner's Avoid #6), and one highlight travels between rows (Encouraged #20, a shared element)
// instead of each row lighting up on its own.

//! The generic list: rows on the touch target, separated by space, with one highlight that travels.

use crate::i18n::{Text, text};
use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::kit::*;
use crate::ActiveTheme as _;

/// The list's sizes: every field derives from [`Base`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListMetrics {
    /// The base numbers.
    pub base: Base,
    /// A row's height: T = 44.
    pub row: f32,
    /// The space between rows, which replaces a divider: u = 2.
    pub gap: f32,
    /// The list's inset to its rows: 4u = 8.
    pub pad: f32,
    /// A row's corner radius: 4u = 8.
    pub row_r: f32,
    /// A row's text inset from its edge: 6u = 12.
    pub text_inset: f32,
    /// The title's font size: base font = 14.
    pub font: f32,
    /// Capitals' height share of the font size.
    pub cap_ratio: f32,
}

impl ListMetrics {
    /// Every size from `b`.
    pub const fn derive(b: Base) -> Self {
        Self {
            base: b,
            row: b.target,
            gap: b.u,
            pad: 4. * b.u,
            row_r: 4. * b.u,
            text_inset: 6. * b.u,
            font: b.font,
            cap_ratio: 0.7,
        }
    }

    /// The owner's design, derived from [`Base::DEFAULT`].
    pub const DESIGN: Self = Self::derive(Base::DEFAULT);

    /// The distance from one row's top to the next's.
    pub fn pitch(&self) -> f32 {
        self.row + self.gap
    }

    /// The list's corner radius: row radius + inset (concentric, structural).
    pub fn radius(&self) -> f32 {
        self.row_r + self.pad
    }

    /// The list's height for `n` rows.
    pub fn height(&self, n: usize) -> f32 {
        2. * self.pad + n as f32 * self.pitch() - self.gap
    }
}

impl Default for ListMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The list's feel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListTuning {
    /// The selection highlight's spring (ω², 2ζω): ζ = 1, 0.3 s.
    pub select: (f32, f32),
    /// The hover highlight's spring: ζ = 1, a beat behind (Overlap).
    pub hover: (f32, f32),
    /// The hover highlight's fade spring.
    pub presence: (f32, f32),
}

impl ListTuning {
    /// The feel from `m`.
    pub fn derive(m: &ListMetrics) -> Self {
        let b = m.base;
        Self {
            select: b.settle(),
            hover: b.detail(),
            presence: spring_for(1., b.settle_time * 2. / 3.),
        }
    }
}

impl Default for ListTuning {
    fn default() -> Self {
        Self::derive(&ListMetrics::DESIGN)
    }
}

/// The list's defaults in the theme (`theme.parts.containers.list`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ListTokens {
    /// Sizes.
    pub metrics: ListMetrics,
    /// The feel.
    pub tuning: ListTuning,
}

/// The list's geometry table.
pub fn geometry(m: &ListMetrics, t: &ListTuning) -> Vec<Rule> {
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
            "row = T = 44",
            "Fitts: the whole row is the touch target (HIG 44 pt, Material 48 dp, WCAG 2.5.8).",
            When::Always,
            Measure::Height("highlight"),
        ),
        rule(
            "row",
            "row gap",
            m.gap,
            "gap = u",
            "Owner's Avoid #6: no dividers; the rows are told apart by space (proximity).",
            When::Always,
            Measure::Distance(("row-a", Side::Bottom), ("row-b", Side::Top)),
        ),
        rule(
            "list",
            "inset (top)",
            m.pad,
            "row_top − list_top = pad = 4u",
            "One inset on every side, concentric with the rows' curve.",
            When::Always,
            Measure::Distance(("list", Side::Top), ("row-a", Side::Top)),
        ),
        rule(
            "list",
            "inset (left)",
            m.pad,
            "row_left − list_left = pad",
            "Equal inset on every side.",
            When::Always,
            Measure::Distance(("list", Side::Left), ("row-a", Side::Left)),
        ),
        rule(
            "list",
            "inset (right)",
            m.pad,
            "list_right − row_right = pad",
            "Equal inset on every side.",
            When::Always,
            Measure::Distance(("row-a", Side::Right), ("list", Side::Right)),
        ),
        rule(
            "row",
            "row radius",
            m.row_r,
            "row_r = 4u",
            "The small radius shared with the card's content.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "list",
            "list radius",
            m.radius(),
            "list_r = row_r + pad",
            "Concentric radii: outer = inner + inset.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "row",
            "text inset",
            m.text_inset,
            "6u = 12",
            "Past the row's curve (1.5 × radius), so text never meets the highlight's corner.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "row",
            "title centred",
            0.,
            "title_cy − row_cy = 0",
            "Optical centring on the capitals, not the line box.",
            When::Always,
            Measure::Distance(("row-a", Side::CentreY), ("title", Side::CentreY)),
        ),
        rule(
            "motion",
            "highlight ω², 2ζω",
            t.select.0,
            "ζ = 1, t = 0.3 s",
            "One highlight travels from row to row (Encouraged #20) and never jumps; no bounce (Encouraged #13).",
            When::Spec,
            Measure::None,
        ),
        rule(
            "motion",
            "hover lag",
            t.hover.0,
            "detail spring, 0.1 s",
            "Overlap: the hover trails the pointer a beat.",
            When::Spec,
            Measure::None,
        ),
        rule(
            "colour",
            "selected row",
            m.base.contrast,
            "primary fill, ink by contrast",
            "Solid colour roles for emphasis, never opacity (Avoid #7); text switches role with the highlight's overlap.",
            When::Spec,
            Measure::None,
        ),
    ];
    rows.push(ring_rule(&m.base));
    tolerate(rows)
}

/// The list's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListIn {
    /// Select row `i`.
    Select(usize),
    /// Move the selection by this many rows.
    Step(i32),
}

/// The list's motion.
#[derive(Clone, Debug, PartialEq)]
pub struct ListModel {
    /// The feel.
    pub tuning: ListTuning,
    /// The sizes (the pointer needs the row pitch).
    pub metrics: ListMetrics,
    /// The clock time reached.
    pub time: f64,
    /// Rows.
    pub n: usize,
    /// The selected row.
    pub selected: usize,
    /// The row a pointer went down on.
    pub down: Option<usize>,
    /// The row under the pointer.
    pub hover_row: Option<usize>,
    /// The highlight's row position.
    pub sel: SpringState,
    /// The hover highlight's row position.
    pub hover: SpringState,
    /// The hover highlight's presence, 0 to 1.
    pub presence: SpringState,
}

impl ListModel {
    /// `n` rows with `selected` chosen, at time `t`.
    pub fn new(n: usize, selected: usize, t: f64) -> Self {
        Self {
            tuning: ListTuning::default(),
            metrics: ListMetrics::default(),
            time: t,
            n,
            selected,
            down: None,
            hover_row: None,
            sel: SpringState {
                x: selected as f32,
                v: 0.,
            },
            hover: SpringState { x: 0., v: 0. },
            presence: SpringState { x: 0., v: 0. },
        }
    }

    fn row_at(&self, y: f32) -> Option<usize> {
        let r = ((y - self.metrics.pad) / self.metrics.pitch()).floor();
        (r >= 0. && (r as usize) < self.n).then_some(r as usize)
    }
}

impl Motion for ListModel {
    type Own = ListIn;
    fn time(&self) -> f64 {
        self.time
    }
    fn set_time(&mut self, t: f64) {
        self.time = t;
    }
    fn step(&mut self, dt: f32) {
        let t = self.tuning;
        spring_step(
            &mut self.sel,
            self.selected as f32,
            t.select.0,
            t.select.1,
            dt,
        );
        if let Some(r) = self.hover_row {
            if self.presence.x < 0.01 && self.presence.v == 0. {
                self.hover.x = r as f32;
            }
            spring_step(&mut self.hover, r as f32, t.hover.0, t.hover.1, dt);
        }
        let shown = f32::from(u8::from(self.hover_row.is_some()));
        spring_step(&mut self.presence, shown, t.presence.0, t.presence.1, dt);
    }
    fn input(&mut self, input: Act<ListIn>) {
        match input {
            Act::Own(ListIn::Select(i)) => self.selected = i.min(self.n.saturating_sub(1)),
            Act::Own(ListIn::Step(d)) => {
                if self.n > 0 {
                    self.selected =
                        (self.selected as i64 + i64::from(d)).clamp(0, self.n as i64 - 1) as usize;
                }
            }
            Act::Ptr(Ptr::Down(_, y)) => self.down = self.row_at(y),
            Act::Ptr(Ptr::Move(_, y)) => self.hover_row = self.row_at(y),
            Act::Ptr(Ptr::Up) => {
                if let Some(r) = self.down.take() {
                    self.selected = r;
                }
            }
            Act::Ptr(Ptr::Leave) => {
                self.hover_row = None;
                self.down = None;
            }
            Act::Ptr(Ptr::Wheel(..)) => {}
        }
    }
    fn moving(&self) -> bool {
        let rest = |s: &SpringState, at: f32| s.v == 0. && s.x == at;
        let shown = f32::from(u8::from(self.hover_row.is_some()));
        let hover_rest = self.hover_row.is_none_or(|r| rest(&self.hover, r as f32));
        !(rest(&self.sel, self.selected as f32) && rest(&self.presence, shown) && hover_rest)
    }
    fn held(&self) -> bool {
        self.down.is_some()
    }
    fn released(&mut self) {
        self.down = None;
    }
    fn key(&self, key: &str) -> Option<ListIn> {
        // Key → input. Add a row to extend.
        match key {
            "down" => Some(ListIn::Step(1)),
            "up" => Some(ListIn::Step(-1)),
            "home" => Some(ListIn::Select(0)),
            "end" => Some(ListIn::Select(self.n.saturating_sub(1))),
            _ => None,
        }
    }
}

/// The list's parts, whole device pixels. `title_w` is the first row's title width in logical px.
pub fn list_parts(
    model: &ListModel,
    origin: (f32, f32),
    width: f32,
    scale: f32,
    title_w: f32,
) -> Vec<Part> {
    let m = model.metrics;
    let (x, y) = (dev(origin.0 * scale), dev(origin.1 * scale));
    let (w, h) = (dev(width * scale), dev(m.height(model.n) * scale));
    let (pad, row, pitch) = (
        dev(m.pad * scale),
        even(m.row * scale),
        dev(m.pitch() * scale),
    );
    let rw = w - 2. * pad;
    let row_y = |r: f32| y + pad + dev(r * pitch);
    let inset = dev(m.text_inset * scale);
    let (cap, tw) = (even(m.font * m.cap_ratio * scale), even(title_w * scale));
    vec![
        Part {
            name: "list",
            bounds: rect(x, y, w, h),
            opacity: 1.,
        },
        Part {
            name: "row-a",
            bounds: rect(x + pad, row_y(0.), rw, row),
            opacity: 1.,
        },
        Part {
            name: "row-b",
            bounds: rect(x + pad, row_y(1.), rw, row),
            opacity: 1.,
        },
        Part {
            name: "hover",
            bounds: rect(x + pad, row_y(model.hover.x), rw, row),
            opacity: model.presence.x.clamp(0., 1.),
        },
        Part {
            name: "highlight",
            bounds: rect(x + pad, row_y(model.sel.x), rw, row),
            opacity: 1.,
        },
        Part {
            name: "title",
            bounds: rect(x + pad + inset, row_y(0.) + row / 2. - cap / 2., tw, cap),
            opacity: 1.,
        },
    ]
}

/// The generic list element: rows of (title, detail) text.
#[derive(IntoElement)]
pub struct ElasticList {
    state: Entity<ContainerState<ListModel>>,
    items: Vec<(SharedString, SharedString)>,
    width: f32,
    label: SharedString,
    metrics: Option<ListMetrics>,
    tuning: Option<ListTuning>,
    on_parts: Option<PartsHook>,
}

impl ElasticList {
    /// A list over `state` of `items`.
    pub fn new(
        state: &Entity<ContainerState<ListModel>>,
        items: Vec<(SharedString, SharedString)>,
    ) -> Self {
        Self {
            state: state.clone(),
            items,
            width: 320.,
            label: text(Text::List).into(),
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }
    /// The width, logical px.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, m: ListMetrics) -> Self {
        self.metrics = Some(m);
        self
    }
    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, t: ListTuning) -> Self {
        self.tuning = Some(t);
        self
    }
    /// Debug hook: every drawn part each paint, device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

impl RenderOnce for ElasticList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().parts.containers.list;
        let m = self.metrics.unwrap_or(tokens.metrics);
        let tuning = self.tuning.unwrap_or(tokens.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.tuning = tuning;
            s.model.metrics = m;
            s.model.n = self.items.len();
            // Rows can go (a filter): keep the selection and pointer on rows that still exist.
            let last = s.model.n.saturating_sub(1);
            s.model.selected = s.model.selected.min(last);
            s.model.hover_row = s.model.hover_row.filter(|row| *row <= last);
            s.model.down = s.model.down.filter(|row| *row <= last);
        });
        let c = cx.theme().colors;
        let dis = state.read(cx).disabled;
        let font = elastic_font(window, cx);
        let (width, items, hook) = (self.width, self.items, self.on_parts);
        let focus = state.read(cx).focus.clone();
        let key_state = state.clone();
        let height = m.height(items.len());
        div()
            .id(("elastic-list", state.entity_id()))
            .track_focus(&focus)
            .role(Role::List)
            .aria_disabled(dis)
            .relative()
            .aria_label(self.label)
            .w(px(width))
            .h(px(height))
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let own = key_state.read(cx).model.key(event.keystroke.key.as_str());
                if let Some(own) = own {
                    key_state.update(cx, |s, cx| s.send(Act::Own(own), cx));
                    cx.stop_propagation();
                }
            })
            .child(canvas_surface(
                &state,
                hook,
                move |model, bounds, s, window, cx| {
                    let origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                    let first_width = items.first().map_or(0., |(title, _)| {
                        f32::from(shape(window, title, m.font, c.foreground, &font).width)
                    });
                    let parts = list_parts(model, origin, width, s, first_width);
                    let radius = |b: &Bounds<f32>| (b.size.height / 2.).min(m.row_r * s);
                    let get = |name| part_of(&parts, name).copied();
                    if let Some(b) = get("list") {
                        fill_part(
                            window,
                            &b,
                            m.radius() * s,
                            s,
                            if dis { c.muted } else { c.surface },
                        );
                    }
                    if let Some(b) = get("hover") {
                        let on = parts
                            .iter()
                            .find(|p| p.name == "hover")
                            .map_or(0., |p| p.opacity);
                        fill_part(window, &b, radius(&b), s, mix(c.surface, c.secondary, on));
                    }
                    if let Some(b) = get("highlight") {
                        fill_part(
                            window,
                            &b,
                            radius(&b),
                            s,
                            if dis { c.muted } else { c.primary },
                        );
                    }
                    let pitch = dev(m.pitch() * s);
                    let (pad, row) = (dev(m.pad * s), even(m.row * s));
                    let inset = dev(m.text_inset * s);
                    for (i, (title, detail)) in items.iter().enumerate() {
                        let list = parts[0].bounds;
                        let cy = list.origin.y + pad + dev(i as f32 * pitch) + row / 2.;
                        // The text takes the highlight's ink as it passes under it, and the surface's after.
                        let near = (1. - (model.sel.x - i as f32).abs()).clamp(0., 1.);
                        let on = if dis {
                            c.muted_foreground
                        } else {
                            ink_on(&c, c.primary)
                        };
                        let ink = mix(
                            if dis {
                                c.muted_foreground
                            } else {
                                c.foreground
                            },
                            on,
                            near,
                        );
                        let sub = mix(c.muted_foreground, on, near);
                        let (t, d) = (
                            shape(window, title, m.font, ink, &font),
                            shape(window, detail, m.font, sub, &font),
                        );
                        let left = (list.origin.x + pad + inset + f32::from(t.width) * s / 2.) / s;
                        let right = (list.origin.x + list.size.width - pad - inset) / s
                            - f32::from(d.width) / 2.;
                        paint_cap_centred(
                            window,
                            cx,
                            &t,
                            (left, cy / s),
                            m.font * m.cap_ratio,
                            m.font * 1.25,
                        );
                        paint_cap_centred(
                            window,
                            cx,
                            &d,
                            (right, cy / s),
                            m.font * m.cap_ratio,
                            m.font * 1.25,
                        );
                    }
                    parts
                },
            ))
            .child(ring_overlay(
                &state,
                m.base,
                "list",
                m.radius(),
                move |model, b, s| {
                    list_parts(
                        model,
                        (f32::from(b.origin.x), f32::from(b.origin.y)),
                        width,
                        s,
                        0.,
                    )
                },
            ))
    }
}

use gpui::Bounds;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::init_with_theme;
    use gpui::{AppContext as _, Context, Render, TestAppContext};

    struct Harness(Entity<ContainerState<ListModel>>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ElasticList::new(&self.0, Vec::new())
        }
    }

    /// An empty elastic list paints: it has no first row to measure.
    #[gpui::test]
    fn an_empty_elastic_list_paints(cx: &mut TestAppContext) {
        cx.update(init_with_theme);
        let (_, cx) = cx.add_window_view(|_, cx| {
            let state = cx.new(|cx| ContainerState::new(ListModel::new(0, 0, 0.), cx));
            Harness(state)
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// Stepping an empty list is a no-op, not `clamp(0, -1)`.
    #[test]
    fn stepping_an_empty_list_is_a_no_op() {
        let mut model = ListModel::new(0, 0, 0.);
        model.input(Act::Own(ListIn::Step(1)));
        assert_eq!(model.selected, 0);
    }

    struct Shrinking(Entity<ContainerState<ListModel>>);

    impl Render for Shrinking {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ElasticList::new(
                &self.0,
                vec![("a".into(), "a".into()), ("b".into(), "b".into())],
            )
        }
    }

    /// When the rows go (a filter), the selection stays on a row that still exists.
    #[gpui::test]
    fn a_shrinking_list_clamps_its_selection(cx: &mut TestAppContext) {
        cx.update(init_with_theme);
        let state = cx.new(|cx| ContainerState::new(ListModel::new(5, 4, 0.), cx));
        let probe = state.clone();
        assert_eq!(
            cx.update(|cx| probe.read(cx).model.selected),
            4,
            "the model starts on row 4"
        );
        let (_, cx) = cx.add_window_view(move |_, _| Shrinking(state));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let selected = probe.read_with(cx, |s, _| s.model.selected);
        assert_eq!(selected, 1, "the selection moves to the last remaining row");
    }
}
