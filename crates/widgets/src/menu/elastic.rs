// Ported from the owner's design: overlays.tsx `Floating kind="menu"` and overlays.css `.ur-o-menu`,
// `.ur-o-surface > button[role=menuitemradio]` (a 220 px surface, 6 px padding, 14 px radius, rows of 40 px and 9 px
// radius arriving 40 ms later and 30 ms apart, a swatch and a tick, the trigger's label swapped by overlapping
// layers, its chevron turned). Changed ("calmer"): rows are T = 44 tall with the radius 8 that makes the owner's 14
// concentric (8 + 6); the hover highlight is ONE shape that travels between rows with its leading edge first
// (Encouraged #20) instead of a background that switches per row; the chevron morphs on one skeleton; the surface
// grows out of the trigger. Added: fixed-step clock, whole-pixel edges, keyboard roving, focus ring, derived sizes.

//! The generic menu: a trigger and a surface of rows. One highlight travels between rows; rows stagger in.

use crate::overlays::{
    Curve, Frame, Hit, IconSpec, Input, Key, Lift, Measure, Motion, OverlayBase, Piece, Presence,
    PresenceTuning, Rule, Side, Tone, Travel, Tween, When, grow, grown, lerp, moved, row,
};
use crate::slider::elastic::even_const;

/// Sizes, logical px; every default derives from [`OverlayBase`] ([`MenuMetrics::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuMetrics {
    /// The base numbers.
    pub base: OverlayBase,
    /// Widget width: 300.
    pub frame_w: f32,
    /// Rows: 4 (Hick's law: far under 7).
    pub items: usize,
    /// Trigger width: even(3T) = 132.
    pub anchor_w: f32,
    /// Trigger corner radius: 6u = 12.
    pub anchor_r: f32,
    /// Gap trigger to surface: 4u = 8.
    pub gap: f32,
    /// Surface width: 220 (the owner's 220).
    pub panel_w: f32,
    /// Surface padding: 3u = 6 (the owner's 6).
    pub pad: f32,
    /// Row height: T = 44.
    pub row_h: f32,
    /// Row corner radius: 4u = 8.
    pub row_r: f32,
    /// Swatch diameter and its inset in the row: 6u = 12.
    pub swatch: f32,
    /// Tick and chevron box: 8u = 16.
    pub glyph: f32,
    /// Focus ring width: u.
    pub ring_w: f32,
}

/// How far the hover box mixes surface toward primary (solid colour).
const HOVER_MIX: f32 = 0.14;

impl MenuMetrics {
    /// Every size from `b`.
    pub const fn derive(b: OverlayBase) -> Self {
        Self {
            base: b,
            frame_w: 300.,
            items: 4,
            anchor_w: even_const(3. * b.target),
            anchor_r: 6. * b.u,
            gap: 4. * b.u,
            panel_w: 220.,
            pad: 3. * b.u,
            row_h: b.target,
            row_r: 4. * b.u,
            swatch: 6. * b.u,
            glyph: 8. * b.u,
            ring_w: b.u,
        }
    }

    /// The owner's design.
    pub const DESIGN: Self = Self::derive(OverlayBase::DEFAULT);

    /// Surface height: 2·pad + rows·T = 188.
    pub fn panel_h(&self) -> f32 {
        2. * self.pad + self.items as f32 * self.row_h
    }

    /// Surface corner radius: row radius + padding (concentric) = 14.
    pub fn panel_r(&self) -> f32 {
        self.row_r + self.pad
    }

    /// The widget's box.
    pub fn frame(&self) -> (f32, f32) {
        (self.frame_w, self.base.target + self.gap + self.panel_h())
    }
}

impl Default for MenuMetrics {
    fn default() -> Self {
        Self::DESIGN
    }
}

/// The feel: presence times; the highlight's timings come from the base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTuning {
    /// How the surface and its rows come and go.
    pub presence: PresenceTuning,
}

impl MenuTuning {
    /// The feel from `m`.
    pub const fn derive(m: &MenuMetrics) -> Self {
        Self {
            presence: PresenceTuning::surface(&m.base),
        }
    }
}

/// `theme.parts.menu`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTokens {
    /// Sizes.
    pub metrics: MenuMetrics,
    /// The feel.
    pub tuning: MenuTuning,
}

impl Default for MenuTokens {
    fn default() -> Self {
        Self {
            metrics: MenuMetrics::DESIGN,
            tuning: MenuTuning::derive(&MenuMetrics::DESIGN),
        }
    }
}

/// Where keyboard focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// On the trigger.
    Trigger,
    /// On row `i`.
    Row(usize),
}

/// The menu's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuModel {
    /// Sizes.
    pub metrics: MenuMetrics,
    /// Feel.
    pub tuning: MenuTuning,
    /// Open or closed, and the progress.
    pub presence: Presence,
    /// The chosen row.
    pub chosen: usize,
    /// Each row's tick (and the trigger's label layer): 1 on the chosen row.
    pub ticks: [Tween; 8],
    /// The lit row, from the pointer or the keys.
    pub lit: Option<usize>,
    /// The highlight's top and bottom edges, px from the surface's top.
    pub light: Travel,
    /// The highlight's visibility.
    pub shown: Tween,
    /// Keyboard focus.
    pub focus: Focus,
}

impl MenuModel {
    /// At rest, open or closed.
    pub fn new(open: bool) -> Self {
        let t = MenuTokens::default();
        let mut ticks = [Tween::rest(0.); 8];
        ticks[0] = Tween::rest(1.);
        Self {
            metrics: t.metrics,
            tuning: t.tuning,
            presence: Presence::new(open),
            chosen: 0,
            ticks,
            lit: None,
            light: Travel::at(0., 0.),
            shown: Tween::rest(0.),
            focus: Focus::Trigger,
        }
    }

    /// At rest, closed, with row `chosen` ticked (a controlled menu's start).
    pub fn closed_on(chosen: usize) -> Self {
        let mut m = Self::new(false);
        let rows = m.rows();
        let chosen = chosen.min(rows.saturating_sub(1));
        m.ticks[0] = Tween::rest(0.);
        if rows > 0 {
            m.ticks[chosen] = Tween::rest(1.);
        }
        m.chosen = chosen;
        m
    }

    fn open_to(&mut self, now: f64, open: bool) {
        self.presence.set(now, open, &self.tuning.presence);
        if !open {
            self.lit = None;
            self.focus = Focus::Trigger;
            self.shown
                .go(now, 0., 0., self.metrics.base.fade, Curve::Ease);
        }
    }

    fn light_row(&mut self, now: f64, i: Option<usize>) {
        let m = self.metrics;
        self.lit = i;
        match i {
            Some(i) => {
                let (a, b) = (m.pad + i as f32 * m.row_h, m.pad + (i + 1) as f32 * m.row_h);
                if self.shown.to == 0. && self.shown.done(now) {
                    self.light.set(a, b);
                } else {
                    self.light.go(now, a, b, &m.base);
                }
                self.shown.go(now, 1., 0., m.base.fade, Curve::Ease);
            }
            None => self.shown.go(now, 0., 0., m.base.fade, Curve::Ease),
        }
    }

    /// The rows this model draws and steps: the fixed tick budget caps a larger metrics count.
    fn rows(&self) -> usize {
        self.metrics.items.min(self.ticks.len())
    }

    fn pick(&mut self, now: f64, i: usize) {
        let Some(last) = self.rows().checked_sub(1) else {
            self.open_to(now, false);
            return;
        };
        let i = i.min(last);
        let fade = self.metrics.base.fade;
        self.ticks[self.chosen].go(now, 0., 0., fade, Curve::Ease);
        self.chosen = i;
        self.ticks[i].go(now, 1., 0., fade, Curve::Ease);
        self.open_to(now, false);
    }
}

impl Motion for MenuModel {
    fn apply(&mut self, now: f64, input: Input) {
        let n = self.rows();
        let open = self.presence.open;
        match (input, open) {
            (Input::Open(o), _) => self.open_to(now, o),
            (Input::Pick(i), _) => self.pick(now, i),
            (Input::Hover(i), true) if self.lit != i => self.light_row(now, i),
            (Input::Hover(_), true | false) => {}
            (Input::Key(Key::Escape), _) => self.open_to(now, false),
            (Input::Key(Key::Activate), false) | (Input::Key(Key::Next | Key::Prev), false) => {
                self.open_to(now, true);
                self.focus = Focus::Row(self.chosen);
                self.light_row(now, Some(self.chosen));
            }
            (Input::Key(Key::Activate), true) => match self.focus {
                Focus::Row(i) => self.pick(now, i),
                Focus::Trigger => self.open_to(now, false),
            },
            (Input::Key(key @ (Key::Next | Key::Prev | Key::First | Key::Last)), true) => {
                if n == 0 {
                    return;
                }
                let at = self.lit.unwrap_or(self.chosen);
                let to = match key {
                    Key::First => 0,
                    Key::Last => n - 1,
                    Key::Next => (at + 1) % n,
                    Key::Prev | Key::Escape | Key::Activate | Key::TabNext | Key::TabPrev => {
                        (at + n - 1) % n
                    }
                };
                self.focus = Focus::Row(to);
                self.light_row(now, Some(to));
            }
            (Input::Key(Key::First | Key::Last | Key::TabNext | Key::TabPrev), false)
            | (Input::Key(Key::TabNext | Key::TabPrev), true)
            | (Input::Scroll(_) | Input::Press(_) | Input::Move(_) | Input::Release, _) => {}
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.presence.moving(now)
            || self.light.moving(now)
            || !self.shown.done(now)
            || self.ticks.iter().any(|t| !t.done(now))
    }

    fn open(&self) -> bool {
        self.presence.open
    }

    fn chosen(&self) -> usize {
        self.chosen
    }

    fn parts(&self, now: f64, f: &Frame) -> Vec<Piece> {
        let m = &self.metrics;
        let s = f.scale;
        let e = self.presence.e(now);
        let size = m.base.font;
        let rh = m.base.row();
        let ax = (m.frame_w - m.anchor_w) / 2.;
        let anchor = f.rect(ax, 0., m.anchor_w, m.base.target);
        let (pl, pt) = ((m.frame_w - m.panel_w) / 2., m.base.target + m.gap);
        let full = f.rect(pl, pt, m.panel_w, m.panel_h());
        let panel = grow(&anchor, &full, e);
        let cy = m.base.target / 2.;
        let mut out = vec![
            Piece::fill("anchor", anchor, m.anchor_r * s, Tone::Secondary, 1.).hit(Hit::Trigger),
        ];
        let items = &f.content.items;
        let name = |i: usize| items.get(i).cloned().unwrap_or_default();
        for (i, tick) in self.ticks.iter().enumerate().take(m.items) {
            let t = tick.at(now).clamp(0., 1.);
            out.push(Piece::fill(
                "anchor-swatch",
                f.about(ax + 2. * m.swatch, cy, m.swatch, m.swatch),
                m.swatch * s / 2.,
                Tone::Swatch(i as u8),
                t,
            ));
            let label = name(i);
            out.push(Piece::text(
                "anchor-label",
                f.line(ax + 2. * m.swatch + m.swatch, cy, &label, size, rh),
                &label,
                size,
                Tone::OnSecondary,
                t,
            ));
        }
        let chev = IconSpec::Morph("chevron-down", "chevron-up", e);
        out.push(Piece::icon(
            "anchor-chevron",
            f.about(ax + m.anchor_w - m.glyph, cy, m.glyph, m.glyph),
            chev,
            Tone::OnSecondary,
            1.,
        ));
        out.push(
            Piece::fill(
                "panel",
                panel,
                lerp(m.anchor_r, m.panel_r(), e) * s,
                Tone::Surface,
                f32::from(u8::from(panel.size.height >= 2.)),
            )
            .hit(Hit::Panel)
            .lift(Lift::Md),
        );
        let (la, lb) = self.light.edges(now);
        let lit = f.rect(pl + m.pad, pt + la, m.panel_w - 2. * m.pad, lb - la);
        let shown = self.shown.at(now).clamp(0., 1.) * e;
        let items = self.rows();
        // Hover: the surface mixed a little toward primary, a solid colour (never an opacity), one box that travels.
        out.push(
            Piece::fill(
                "hover",
                lit,
                m.row_r * s,
                Tone::Surface,
                f32::from(u8::from(shown > 0.)),
            )
            .blend(Tone::Primary, HOVER_MIX * shown),
        );
        for i in 0..items {
            let r = self.presence.row(i, now);
            let top = pt + m.pad + i as f32 * m.row_h;
            let spot = f.rect(pl + m.pad, top, m.panel_w - 2. * m.pad, m.row_h);
            // Selected: a primary box on the chosen row, as the same radius as the hover box.
            out.push(Piece::fill(
                "row-selected",
                spot,
                m.row_r * s,
                Tone::Primary,
                self.ticks[i].at(now).clamp(0., 1.) * r,
            ));
            out.push(Piece::area("row", spot, r).hit(Hit::Item(i)));
        }
        let rise = |r: f32| f.len(2. * m.base.u * (1. - r));
        for i in 0..items {
            let r = self.presence.row(i, now);
            let ry = pt + m.pad + i as f32 * m.row_h;
            let c = ry + m.row_h / 2.;
            let lx = pl + m.pad + m.swatch;
            let up = |b: gpui::Bounds<f32>| moved(&b, 0., -rise(r));
            out.push(Piece::fill(
                "row-swatch",
                up(f.about(lx + m.swatch / 2., c, m.swatch, m.swatch)),
                m.swatch * s / 2.,
                Tone::Swatch(i as u8),
                r,
            ));
            let label = name(i);
            out.push(
                Piece::text(
                    "row-label",
                    up(f.line(lx + m.swatch + 2. * m.base.u * 2., c, &label, size, rh)),
                    &label,
                    size,
                    Tone::Text,
                    r,
                )
                .blend(Tone::OnPrimary, self.ticks[i].at(now).clamp(0., 1.)),
            );
            let t = self.ticks[i].at(now).clamp(0., 1.) * r;
            out.push(
                Piece::icon(
                    "row-tick",
                    up(f.about(
                        pl + m.panel_w - m.pad - m.swatch - m.glyph / 2.,
                        c,
                        m.glyph,
                        m.glyph,
                    )),
                    IconSpec::Name("check"),
                    Tone::Text,
                    t,
                )
                .blend(Tone::OnPrimary, 1.),
            );
        }
        let ring = f.len(2. * m.base.u + m.ring_w);
        let (target, radius) = match self.focus {
            Focus::Trigger => (anchor, m.anchor_r),
            Focus::Row(_) => (lit, m.row_r),
        };
        out.push(Piece::ring(
            grown(&target, ring),
            radius * s + ring,
            f.ring && (self.focus == Focus::Trigger || shown > 0.99),
        ));
        out
    }

    fn rules(&self) -> Vec<Rule> {
        let m = &self.metrics;
        let t = &self.tuning.presence;
        let b = &m.base;
        vec![
            row(
                "base",
                "u (grid unit)",
                b.u,
                "u = 2",
                "Pixel grid: an even unit.",
                When::Spec,
                Measure::None,
            ),
            row(
                "base",
                "target",
                b.target,
                "T = 44",
                "Fitts / HIG 44 pt; the row is the target.",
                When::Spec,
                Measure::None,
            ),
            row(
                "anchor",
                "trigger width",
                m.anchor_w,
                "even(3T) = 132",
                "Three targets wide.",
                When::Always,
                Measure::Width("anchor"),
            ),
            row(
                "anchor",
                "trigger height (constant across phases)",
                b.target,
                "T",
                "A widget never changes size with its state: the trigger is one box for every label and every open phase.",
                When::Always,
                Measure::Height("anchor"),
            ),
            row(
                "anchor",
                "chevron slot centre (constant)",
                0.,
                "chevron centre − trigger centre = 0",
                "Icons live in one fixed slot and morph inside it; its centre never moves (0.5 px).",
                When::Always,
                Measure::Distance(("anchor", Side::CentreY), ("anchor-chevron", Side::CentreY)),
            ),
            row(
                "row",
                "row height (constant)",
                m.row_h,
                "T",
                "A row never resizes on hover, select or open; the highlight travels over it.",
                When::Always,
                Measure::Height("row"),
            ),
            row(
                "panel",
                "surface width",
                m.panel_w,
                "owner 220",
                "The owner's 220 px menu.",
                When::RestAtMax,
                Measure::Width("panel"),
            ),
            row(
                "panel",
                "surface height",
                m.panel_h(),
                "2·pad + rows·T = 188",
                "Rows of one target plus the owner's 6 px padding (Hick: 4 rows).",
                When::RestAtMax,
                Measure::Height("panel"),
            ),
            row(
                "panel",
                "gap to trigger",
                m.gap,
                "4u = 8",
                "The owner's 8 px.",
                When::RestAtMax,
                Measure::Distance(("anchor", Side::Bottom), ("panel", Side::Top)),
            ),
            row(
                "panel",
                "centred on trigger",
                0.,
                "centre − centre = 0",
                "Hangs from the trigger's centre line (the owner's left: 50%).",
                When::RestAtMax,
                Measure::Distance(("anchor", Side::CentreX), ("panel", Side::CentreX)),
            ),
            row(
                "panel",
                "surface radius",
                m.panel_r(),
                "row_r + pad = 14",
                "Concentric radii: outer = inner + inset (the owner's 14 is exactly this with its 9 px rows rounded to 8).",
                When::Spec,
                Measure::None,
            ),
            row(
                "row",
                "row radius",
                m.row_r,
                "4u = 8",
                "Concentric with the surface (14 − 6).",
                When::Spec,
                Measure::None,
            ),
            row(
                "hover",
                "highlight height",
                m.row_h,
                "T",
                "One highlight the height of a row; it travels, it is never redrawn per row.",
                When::Rest,
                Measure::Height("hover"),
            ),
            row(
                "hover",
                "highlight width",
                m.panel_w - 2. * m.pad,
                "panel_w − 2·pad = 208",
                "Flush to the padding on both sides.",
                When::Rest,
                Measure::Width("hover"),
            ),
            row(
                "hover",
                "inset left",
                m.pad,
                "pad",
                "Equal padding on both sides.",
                When::Rest,
                Measure::Distance(("panel", Side::Left), ("hover", Side::Left)),
            ),
            row(
                "panel",
                "elevation",
                0.,
                "theme.shadow.md",
                "Floating (the theme gives menus `md`): depth from a shadow, never a border (Avoid #8).",
                When::Spec,
                Measure::None,
            ),
            row(
                "anchor",
                "label centre constant",
                0.,
                "label centre − trigger centre",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Distance(("anchor", Side::CentreY), ("anchor-label", Side::CentreY)),
            ),
            row(
                "anchor",
                "trigger size constant: width",
                m.anchor_w,
                "even(3T)",
                "A widget never changes size or moves its slot centre with its state: measured in every frame, red at 0.5 px.",
                When::Always,
                Measure::Width("anchor"),
            ),
            row(
                "motion",
                "enter",
                t.enter,
                ".2 s",
                "Encouraged #1: ease-out entrance (the owner's .2 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "exit",
                t.exit,
                "enter × .8",
                "Exits about 20% faster (the owner's .16 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "row delay / stagger",
                t.delay,
                "40 ms + 30 ms · row",
                "Overlap: the owner's 40 ms beat and 30 ms stagger.",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "highlight leading edge",
                b.lead,
                ".26 s",
                "Encouraged #20: the shared indicator's leading edge moves first (the owner's tab indicator, .26 s).",
                When::Spec,
                Measure::None,
            ),
            row(
                "motion",
                "highlight trailing edge",
                b.trail,
                ".3 s after .06 s",
                "The trailing edge follows a beat later, so the highlight stretches (the owner's .3 s / .06 s).",
                When::Spec,
                Measure::None,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlays::{Input, Key, Motion};

    /// An empty menu ignores row keys and picks: `Next` used to divide by zero and `Last` to underflow.
    #[test]
    fn an_empty_menu_ignores_row_keys() {
        let mut model = MenuModel::new(true);
        model.metrics.items = 0;
        for key in [Key::Next, Key::Prev, Key::First, Key::Last] {
            model.apply(0., Input::Key(key));
        }
        assert_eq!(model.focus, Focus::Trigger);
        model.apply(0., Input::Pick(3));
        assert_eq!(model.focus, Focus::Trigger);
    }

    /// More rows than the fixed tick budget are capped to it, not indexed past the array.
    #[test]
    fn more_rows_than_ticks_are_capped() {
        let mut model = MenuModel::new(true);
        model.metrics.items = 9;
        model.apply(0., Input::Key(Key::Last));
        assert_eq!(model.focus, Focus::Row(7));
        model.apply(0., Input::Pick(8));
        assert_eq!(model.chosen(), 7);
    }

    /// `closed_on` clamps to the rows the menu has, not the tick array's 8 slots.
    #[test]
    fn a_menu_starts_on_one_of_its_own_rows() {
        assert_eq!(MenuModel::closed_on(7).chosen(), 3);
        assert_eq!(MenuModel::closed_on(0).chosen(), 0);
    }
}
