use parallax::gpui::{App, Bounds, Pixels, Size, point, px, size};

/// Where the tray icon is, in device pixels (what the OS reports; divide by the display's scale for GPUI's pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconBounds {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Where a window of `popup` size goes beside the icon: centred on it, above it when the icon is in the lower half of
/// `area` (a Windows or Linux taskbar), below it otherwise (a Mac's menu bar), and kept inside `area`.
/// `scale` turns the icon's device pixels into GPUI's.
fn beside(
    icon: IconBounds,
    scale: f32,
    popup: Size<Pixels>,
    area: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let scale = f64::from(scale.max(f32::EPSILON));
    let icon_centre_x = px(((icon.x + icon.width / 2.0) / scale) as f32);
    let icon_top = px((icon.y / scale) as f32);
    let icon_bottom = px(((icon.y + icon.height) / scale) as f32);
    let below = icon_top < area.origin.y + area.size.height / 2.0;
    let y = if below {
        icon_bottom
    } else {
        icon_top - popup.height
    };
    let x = icon_centre_x - popup.width / 2.0;
    let x = x
        .max(area.origin.x)
        .min(area.origin.x + area.size.width - popup.width)
        .max(area.origin.x);
    let y = y
        .max(area.origin.y)
        .min(area.origin.y + area.size.height - popup.height)
        .max(area.origin.y);
    Bounds::new(point(x, y), size(popup.width, popup.height))
}

/// [`beside`] on the display the icon is on (the primary one when none holds it), inside that display's visible area:
/// the bounds to open the small window with.
pub fn popup_bounds_beside(
    icon: IconBounds,
    scale: f32,
    popup: Size<Pixels>,
    cx: &App,
) -> Option<Bounds<Pixels>> {
    let scale_f64 = f64::from(scale.max(f32::EPSILON));
    let centre = point(
        px(((icon.x + icon.width / 2.0) / scale_f64) as f32),
        px(((icon.y + icon.height / 2.0) / scale_f64) as f32),
    );
    let displays = cx.displays();
    let display = displays
        .iter()
        .find(|display| display.bounds().contains(&centre))
        .cloned()
        .or_else(|| cx.primary_display())?;
    Some(beside(icon, scale, popup, display.visible_bounds()))
}
