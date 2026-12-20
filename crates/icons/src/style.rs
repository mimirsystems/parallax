//! Every number that decides how an icon looks, as a field with a default and a cited reason. Precedence: instance
//! ([`IconOverride`] on one icon) over theme (`IconTheme::style`) over default ([`IconStyle::default`]).

use gpui::{Hsla, LineCap, LineJoin, Pixels, px};

/// The drawing grid: Lucide's icons are 24 x 24 units.
pub const GRID: f32 = 24.;
/// Base grid unit, px (the Parallax widgets' u = 2: even, so half of any multiple is a whole pixel).
pub const U: f32 = 2.;
/// 16 px = 8u: the box of body text, where the icon sits beside a 16 px line (cap height about 0.7 em = 11 px, icon
/// ink 12 of 16 units after Lucide's 2-unit padding).
pub const SIZE_SMALL: f32 = 8. * U;
/// 20 px = 10u: the midpoint of the ramp, ink 16 px beside 14 px UI text (line height 20).
pub const SIZE_MEDIUM: f32 = 10. * U;
/// 24 px = 12u: the grid itself, where every Lucide coordinate lands on a whole pixel and the stroke is exactly 2.
pub const SIZE_LARGE: f32 = 12. * U;
/// Lucide's stroke width on the 24 grid (its design constant); scaled with the size.
pub const STROKE_AT_GRID: f32 = 2.;
/// The stroke never goes under one device pixel: below it the line fades to a grey haze, not a thinner line
/// (the optical-size rule of icon fonts, and Apple's hairline minimum).
pub const MIN_STROKE_DEVICE_PX: f32 = 1.;

/// Where an icon's colour comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconColor {
    /// The text colour in effect (`currentColor`: the theme's text role, whatever the parent sets).
    Inherit,
    /// A colour the app resolved from a theme role (`theme.colors.…`).
    Fixed(Hsla),
}

/// The resolved look of an icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconStyle {
    /// Square side, logical px.
    pub size: Pixels,
    /// Stroke width at the 24 grid; the drawn stroke is this times size / 24.
    pub stroke: f32,
    /// End shape of open lines (Lucide: round).
    pub cap: LineCap,
    /// Corner shape (Lucide: round).
    pub join: LineJoin,
    /// Where the colour comes from.
    pub color: IconColor,
    /// Least stroke, device px.
    pub min_stroke_device_px: f32,
}

impl Default for IconStyle {
    /// Lucide's own: 24 px, stroke 2, round caps and joins, the text colour.
    fn default() -> Self {
        Self {
            size: px(SIZE_LARGE),
            stroke: STROKE_AT_GRID,
            cap: LineCap::Round,
            join: LineJoin::Round,
            color: IconColor::Inherit,
            min_stroke_device_px: MIN_STROKE_DEVICE_PX,
        }
    }
}

/// What one icon overrides; `None` keeps the theme's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconOverride {
    pub size: Option<Pixels>,
    pub stroke: Option<f32>,
    pub cap: Option<LineCap>,
    pub join: Option<LineJoin>,
    pub color: Option<IconColor>,
    pub min_stroke_device_px: Option<f32>,
}

impl IconOverride {
    /// `base` with this override's set fields on top.
    pub fn over(self, base: &IconStyle) -> IconStyle {
        IconStyle {
            size: self.size.unwrap_or(base.size),
            stroke: self.stroke.unwrap_or(base.stroke),
            cap: self.cap.unwrap_or(base.cap),
            join: self.join.unwrap_or(base.join),
            color: self.color.unwrap_or(base.color),
            min_stroke_device_px: self
                .min_stroke_device_px
                .unwrap_or(base.min_stroke_device_px),
        }
    }
}

/// One number of the geometry: value, formula, why (the widget harness's justify table).
#[derive(Clone, Debug, PartialEq)]
pub struct IconRule {
    pub name: &'static str,
    pub value: f32,
    pub formula: &'static str,
    pub reason: &'static str,
}

/// The device-pixel stroke width: the scaled width rounded to whole device pixels, never under the minimum.
pub fn snapped_stroke(style: &IconStyle, size: f32, scale_factor: f32) -> f32 {
    snapped_stroke_on_grid(style, size, GRID, scale_factor)
}

/// [`snapped_stroke`] for a drawing on a `grid` x `grid` grid (`style.stroke` is in its units).
pub fn snapped_stroke_on_grid(style: &IconStyle, size: f32, grid: f32, scale_factor: f32) -> f32 {
    let wanted = style.stroke * size / grid * scale_factor;
    wanted.round().max(style.min_stroke_device_px) / scale_factor
}

/// The justify table for `style` at `scale_factor` (1 on a plain screen): grid, padding, size steps and stroke.
pub fn geometry(style: &IconStyle, scale_factor: f32) -> Vec<IconRule> {
    let size = f32::from(style.size);
    let k = size / GRID;
    vec![
        IconRule {
            name: "grid",
            value: GRID,
            formula: "24 units",
            reason: "Lucide's drawing grid; every coordinate is a whole unit, so at size 24 each lands on a whole pixel",
        },
        IconRule {
            name: "padding",
            value: 2.,
            formula: "2 units = 1u",
            reason: "Lucide's keyline padding: ink stays in the 20-unit live area so the 2-unit stroke never clips",
        },
        IconRule {
            name: "live area",
            value: 20. * k,
            formula: "(24 - 2 * 2) * size / 24",
            reason: "the keyline square the keyshapes (circle 20, square 18, tall 16 x 20, wide 20 x 16) are drawn in",
        },
        IconRule {
            name: "size small",
            value: SIZE_SMALL,
            formula: "8u",
            reason: "the 16 px text box; even, so the centre is a whole pixel",
        },
        IconRule {
            name: "size medium",
            value: SIZE_MEDIUM,
            formula: "10u",
            reason: "ink 16 px beside 14 px UI text (line height 20)",
        },
        IconRule {
            name: "size large",
            value: SIZE_LARGE,
            formula: "12u",
            reason: "the grid itself: stroke exactly 2, every coordinate on a pixel",
        },
        IconRule {
            name: "size",
            value: size,
            formula: "style.size",
            reason: "even multiple of u so the box centres on a device pixel",
        },
        IconRule {
            name: "stroke",
            value: snapped_stroke(style, size, scale_factor),
            formula: "round(2 * size / 24 * dpr) / dpr, at least 1 / dpr",
            reason: "scales with size to keep the drawing's weight, then lands on whole device pixels so edges are crisp; never under 1 device pixel",
        },
        IconRule {
            name: "min stroke",
            value: style.min_stroke_device_px,
            formula: "1 device px",
            reason: "optical-size rule: below one pixel a line is a haze, not a thinner line",
        },
    ]
}
