//! Windows where you left them: one small text file per app, a line per window name:
//! `name <TAB> windowed|maximized|fullscreen <TAB> x <TAB> y <TAB> width <TAB> height` (GPUI's pixels).

use std::path::PathBuf;
use std::time::Duration;

use parallax::gpui::{
    Bounds, Context, Pixels, Subscription, Window, WindowBounds, point, px, size,
};

use crate::Error;
use crate::error::check_name;

/// Resizing a window fires many times a second: the file is written once it has been still this long.
const WRITE_AFTER: Duration = Duration::from_millis(500);

/// The state word of each kind, so that a new kind is a row.
type Make = fn(Bounds<Pixels>) -> WindowBounds;
const KINDS: [(&str, Make); 3] = [
    ("windowed", WindowBounds::Windowed),
    ("maximized", WindowBounds::Maximized),
    ("fullscreen", WindowBounds::Fullscreen),
];

fn word(bounds: &WindowBounds) -> (&'static str, Bounds<Pixels>) {
    match bounds {
        WindowBounds::Windowed(bounds) => (KINDS[0].0, *bounds),
        WindowBounds::Maximized(bounds) => (KINDS[1].0, *bounds),
        WindowBounds::Fullscreen(bounds) => (KINDS[2].0, *bounds),
    }
}

fn line(name: &str, bounds: &WindowBounds) -> String {
    let (kind, bounds) = word(bounds);
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    format!("{name}\t{kind}\t{x}\t{y}\t{width}\t{height}")
}

fn parse(line: &str) -> Option<(&str, WindowBounds)> {
    let mut fields = line.split('\t');
    let (name, kind) = (fields.next()?, fields.next()?);
    let mut number = || fields.next()?.parse::<f32>().ok();
    let (x, y, width, height) = (number()?, number()?, number()?, number()?);
    let (_, make) = KINDS.iter().find(|(word, _)| *word == kind)?;
    Some((
        name,
        make(Bounds::new(
            point(px(x), px(y)),
            size(px(width), px(height)),
        )),
    ))
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn file(app_id: &str) -> Result<PathBuf, Error> {
    check_name("the app id", app_id)?;
    let dir = dirs::data_local_dir().ok_or_else(|| Error::Failed("no data directory".into()))?;
    Ok(dir.join(app_id).join("window-bounds.txt"))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn file(_app_id: &str) -> Result<PathBuf, Error> {
    Err(Error::NotAvailable)
}

/// Where the window called `window_name` was left, or `None` the first time. Read it before opening the window and
/// give it to `WindowOptions::window_bounds`. A screen that is gone since is GPUI's to handle.
pub fn restored_window_bounds(
    app_id: &str,
    window_name: &str,
) -> Result<Option<WindowBounds>, Error> {
    check_name("the window name", window_name)?;
    let text = match std::fs::read_to_string(file(app_id)?) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::failed(error)),
    };
    Ok(text
        .lines()
        .filter_map(parse)
        .find(|(name, _)| *name == window_name)
        .map(|(_, bounds)| bounds))
}

fn write(app_id: &str, window_name: &str, bounds: &WindowBounds) -> Result<(), Error> {
    let path = file(app_id)?;
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines = old
        .lines()
        .filter(|text| parse(text).is_some_and(|(name, _)| name != window_name))
        .map(String::from)
        .collect::<Vec<_>>();
    lines.push(line(window_name, bounds));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(Error::failed)?;
    }
    std::fs::write(path, lines.join("\n") + "\n").map_err(Error::failed)
}

/// Keeps the file up to date while `window` moves and resizes, for as long as the returned [`Subscription`] lives
/// (keep it with the view). Call it in the view's constructor, or after opening the window.
pub fn remember_window_bounds<T: 'static>(
    app_id: &str,
    window_name: &str,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Result<Subscription, Error> {
    check_name("the app id", app_id)?;
    check_name("the window name", window_name)?;
    let (app_id, window_name) = (app_id.to_owned(), window_name.to_owned());
    // Replacing the task cancels the write it was waiting to do.
    let mut pending = None;
    Ok(cx.observe_window_bounds(window, move |_, window, cx| {
        let (app_id, window_name, bounds) =
            (app_id.clone(), window_name.clone(), window.window_bounds());
        pending.replace(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(WRITE_AFTER).await;
            // Nowhere to report to: the next change writes again.
            write(&app_id, &window_name, &bounds).ok();
        }));
    }))
}
