//! Home-screen widgets: the app's surfaces on the home screen (and, on iPhone, the lock screen's accessory spots),
//! drawn by the OS while the app is closed. Each kind is declared in the app's `parallax.toml` (`[[widgets]]`), which
//! `cargo parallax` turns into the iPhone extension's widget list and one Android `AppWidgetProvider` per kind. The app
//! gives each kind a render function and writes its drawings, now and ahead, when its state changes (README.md).
//!
//! The timeline (drawings ahead, the reload policy, the document's keys) is ported from Prism (0xtlt/prismsdk @
//! d8dad48, third_party/prism/): crates/prism-core/src/surfaces.rs's widget snapshot, PrismWidgetKit.swift and
//! PrismWidget.java (in parallax-os-surfaces' extension and android/java here).

// One module per target, each with `available` and `write`.
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(
    not(any(target_os = "ios", target_os = "android")),
    path = "unsupported.rs"
)]
mod platform;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parallax::gpui::{App, Global};
use serde_json::{Map, Value, json};

pub use parallax_os_surfaces::{
    Align, Length, Surface, SurfaceColour, column, image, progress, row, symbol, text, timer,
};

/// The most drawings ahead one write takes (Prism's `Widget::MAX_AHEAD`): the extension's timeline holds 64 entries.
pub const MAX_AHEAD: usize = 16;

/// A widget's size and place. iPhone draws each family the kind lists in `parallax.toml`; Android draws the `System*`
/// ones, picking by the size the person gave the widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetFamily {
    SystemSmall,
    SystemMedium,
    SystemLarge,
    SystemExtraLarge,
    /// The lock screen's round spot (iPhone).
    AccessoryCircular,
    /// The lock screen's wide spot (iPhone).
    AccessoryRectangular,
    /// One line above the lock screen's clock (iPhone).
    AccessoryInline,
}

impl WidgetFamily {
    /// Every family, with WidgetKit's name for it: the document's keys, and `ios_families` in `parallax.toml`.
    pub const ALL: [(WidgetFamily, &'static str); 7] = [
        (WidgetFamily::SystemSmall, "systemSmall"),
        (WidgetFamily::SystemMedium, "systemMedium"),
        (WidgetFamily::SystemLarge, "systemLarge"),
        (WidgetFamily::SystemExtraLarge, "systemExtraLarge"),
        (WidgetFamily::AccessoryCircular, "accessoryCircular"),
        (WidgetFamily::AccessoryRectangular, "accessoryRectangular"),
        (WidgetFamily::AccessoryInline, "accessoryInline"),
    ];
}

/// When the OS asks the app's drawings again: WidgetKit's reload policy (Prism's `"reload"`). Android redraws only
/// from the drawings ahead; it never asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reload {
    /// At the last drawing ahead when there are some, else never.
    #[default]
    Default,
    Never,
    /// After the last entry.
    AtEnd,
    /// This long after the write.
    After(Duration),
}

/// What one write holds besides the drawing now.
#[derive(Clone, Debug, Default)]
pub struct WidgetTimeline {
    /// Moments the drawing changes by itself (each drawn ahead by the render function), soonest first; at most
    /// [`MAX_AHEAD`].
    pub ahead: Vec<SystemTime>,
    pub reload: Reload,
    /// The URL a tap outside a button opens the app on; without one, `parallax-widget:<kind>`, which reaches
    /// `on_app_opened` as `AppOpened { by: Widget, page: <kind> }`.
    pub link: Option<String>,
}

#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    #[error("home-screen widgets are not available here (iPhone, Android)")]
    NotAvailable,
    #[error("no widget kind `{0}` was registered (register_widget)")]
    NotRegistered(String),
    #[error("{0} drawings ahead; a write takes at most {MAX_AHEAD}")]
    TooManyAhead(usize),
    /// iOS: the App Group is missing (the kind is not in `parallax.toml`'s `[[widgets]]`), or the file could not be
    /// written. Android: the call into Java failed.
    #[error("the OS refused the widget's drawing: {0}")]
    Os(String),
}

/// A kind's render function: its surface for a family at a moment, or none for a family it does not draw.
type Render = Rc<dyn Fn(WidgetFamily, SystemTime, &mut App) -> Option<Surface>>;

/// The app's widget kinds, by id.
#[derive(Default)]
struct Kinds(BTreeMap<String, Render>);

impl Global for Kinds {}

/// At launch: surface buttons run their actions from now on (presses that came before wait for it).
pub fn init(cx: &mut App) {
    parallax_os_surfaces::listen_for_buttons(cx);
}

/// Gives widget kind `id` (a `[[widgets]]` id of `parallax.toml`) its render function. Again: the new one replaces
/// it.
pub fn register_widget(
    cx: &mut App,
    id: &str,
    render: impl Fn(WidgetFamily, SystemTime, &mut App) -> Option<Surface> + 'static,
) {
    cx.default_global::<Kinds>()
        .0
        .insert(id.to_string(), Rc::new(render));
}

/// Draws kind `id` now and at each moment ahead, writes the drawings where the OS reads them (the App Group on
/// iPhone, the provider's store on Android) and has every placed widget of the kind drawn again.
pub fn reload(cx: &mut App, id: &str, timeline: &WidgetTimeline) -> Result<(), Error> {
    if timeline.ahead.len() > MAX_AHEAD {
        return Err(Error::TooManyAhead(timeline.ahead.len()));
    }
    let render = cx
        .try_global::<Kinds>()
        .and_then(|kinds| kinds.0.get(id).cloned())
        .ok_or_else(|| Error::NotRegistered(id.to_string()))?;
    let families = |at: SystemTime, cx: &mut App| -> Value {
        let drawn = WidgetFamily::ALL.iter().filter_map(|(family, name)| {
            render(*family, at, cx).map(|surface| (name.to_string(), surface.to_json(id)))
        });
        Value::Object(drawn.collect::<Map<_, _>>())
    };
    let mut doc = Map::new();
    doc.insert("kind".into(), json!(id));
    let link = timeline
        .link
        .clone()
        .unwrap_or_else(|| format!("parallax-widget:{id}"));
    doc.insert("link".into(), json!(link));
    doc.insert("families".into(), families(SystemTime::now(), cx));
    let ahead: Vec<Value> = timeline
        .ahead
        .iter()
        .map(|at| json!({ "at": seconds(*at), "families": families(*at, cx) }))
        .collect();
    if !ahead.is_empty() {
        doc.insert("ahead".into(), Value::Array(ahead));
    }
    let reload = match timeline.reload {
        Reload::Default => None,
        Reload::Never => Some(json!("never")),
        Reload::AtEnd => Some(json!("end")),
        Reload::After(delay) => Some(json!(delay.as_secs_f64())),
    };
    if let Some(reload) = reload {
        doc.insert("reload".into(), reload);
    }
    platform::write(id, &Value::Object(doc).to_string())
}

/// Seconds since 1970, as the timeline keys hold moments.
fn seconds(at: SystemTime) -> f64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}
