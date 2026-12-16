//! A surface: a small tree of our own parts (box, row, column, text, symbol, timer, progress, image, button) that the OS draws
//! outside the app: on the lock screen, in the Dynamic Island, on the home screen. It is described here, in Rust, and
//! serialised as compact JSON; the renderer extension (apple/extension/ParallaxRenderer.swift) draws it with SwiftUI,
//! android/java/.../Surface.java with RemoteViews.
//!
//! The JSON keys are Prism's `SNode` ones (0xtlt/prismsdk crates/prism-core/src/surfaces.rs @ d8dad48,
//! `SNode::write_json`; Copyright (c) 2026 Prism contributors, MIT OR Apache-2.0, third_party/prism/), so the ported
//! renderer reads them unchanged. The tree, its builder and its writer are ours (Prism snapshots GPUI elements).

use std::time::{SystemTime, UNIX_EPOCH};

use parallax::AppAction;
use parallax::gpui::Rgba;
use serde_json::{Map, Value, json};

/// What a node is. Its JSON `k` and the keys only it has.
#[derive(Clone, Debug)]
enum Part {
    /// A column (`k` `v`, no `d`): children top to bottom.
    Column,
    /// A row (`k` `v`, `d` 1): children leading to trailing.
    Row,
    /// Text (`k` `t`, `s`).
    Text(String),
    /// An SF Symbol (`k` `i`, `s`), as large as its font size.
    Symbol(String),
    /// A countdown to a moment, ticking by itself (`k` `m`, `v` seconds since 1970); `after` once it ended (`ph`).
    Timer { ends: SystemTime, after: String },
    /// A bar from 0 to 1 (`k` `p`, `v`).
    Progress(f32),
    /// An image from the app's assets (`k` `im`, `s` its path in app.assets): Parallax's own kind, not Prism's.
    Image(String),
}

/// A length: points, or all the room there is (`"f"`).
#[derive(Clone, Copy, Debug)]
pub enum Length {
    Points(f32),
    Fill,
}

/// How children sit across a row or column (`ai`), and along it (`jc`).
#[derive(Clone, Copy, Debug)]
pub enum Align {
    Start,
    Center,
    End,
    /// Along only: the room between the children (`b`).
    SpaceBetween,
}

impl Align {
    fn key(self) -> &'static str {
        match self {
            Align::Start => "s",
            Align::Center => "c",
            Align::End => "e",
            Align::SpaceBetween => "b",
        }
    }
}

/// A colour, or one for light appearance and one for dark.
#[derive(Clone, Copy, Debug)]
pub enum SurfaceColour {
    Same(Rgba),
    LightDark(Rgba, Rgba),
}

impl From<Rgba> for SurfaceColour {
    fn from(colour: Rgba) -> Self {
        SurfaceColour::Same(colour)
    }
}

/// `#RRGGBBAA`.
fn hex(c: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        byte(c.r),
        byte(c.g),
        byte(c.b),
        byte(c.a)
    )
}

impl SurfaceColour {
    /// The light one, `#RRGGBBAA` (a Live Update's track has one colour).
    pub fn light_hex(self) -> String {
        match self {
            SurfaceColour::Same(c) | SurfaceColour::LightDark(c, _) => hex(c),
        }
    }

    /// Its JSON: `#RRGGBBAA`, or `[light, dark]`.
    pub fn to_json(self) -> Value {
        match self {
            SurfaceColour::Same(c) => json!(hex(c)),
            SurfaceColour::LightDark(light, dark) => json!([hex(light), hex(dark)]),
        }
    }
}

/// One node of a surface. Build it with [`column`], [`row`], [`text`], [`symbol`], [`timer`] or [`progress`], then
/// its style methods.
#[derive(Clone, Debug)]
pub struct Surface {
    part: Part,
    children: Vec<Surface>,
    /// Every other key, already in its JSON form (`pd`, `bg`, `fs`…), in the order set.
    style: Map<String, Value>,
    /// A button's action (`wa`); the activity's kind is added when it is written.
    action: Option<AppAction>,
}

pub fn column() -> Surface {
    Surface::new(Part::Column)
}

pub fn row() -> Surface {
    Surface::new(Part::Row)
}

pub fn text(text: impl Into<String>) -> Surface {
    Surface::new(Part::Text(text.into()))
}

/// An SF Symbol by name (`"bicycle"`).
pub fn symbol(name: impl Into<String>) -> Surface {
    Surface::new(Part::Symbol(name.into()))
}

/// A countdown to `ends`, drawn and ticked by the OS; `after` shows once it ended.
pub fn timer(ends: SystemTime, after: impl Into<String>) -> Surface {
    Surface::new(Part::Timer {
        ends,
        after: after.into(),
    })
}

/// An image of the app's: `path` inside `app.assets` (`"icons/rider.png"`), drawn scaled to fit the size it is given
/// (`width`, `height`). The OS draws it from the app's own files: the iPhone extension reads the app's bundle, Android
/// its APK's assets. Keep it small: a Live Activity's image is drawn at its size, and too large a one is not shown.
pub fn image(path: impl Into<String>) -> Surface {
    Surface::new(Part::Image(path.into()))
}

/// A bar filled to `value`, 0 to 1.
pub fn progress(value: f32) -> Surface {
    Surface::new(Part::Progress(value))
}

impl Surface {
    fn new(part: Part) -> Self {
        Surface {
            part,
            children: Vec::new(),
            style: Map::new(),
            action: None,
        }
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.style.insert(key.to_string(), value);
        self
    }

    pub fn child(mut self, child: Surface) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Surface>) -> Self {
        self.children.extend(children);
        self
    }

    /// Space between children.
    pub fn gap(self, points: f32) -> Self {
        self.set("g", json!(points))
    }

    /// Space inside, on every side.
    pub fn padding(self, points: f32) -> Self {
        self.set("pd", json!([points, points, points, points]))
    }

    /// Space inside: top, trailing, bottom, leading.
    pub fn padding_edges(self, top: f32, trailing: f32, bottom: f32, leading: f32) -> Self {
        self.set("pd", json!([top, trailing, bottom, leading]))
    }

    pub fn width(self, width: Length) -> Self {
        self.set("w", length(width))
    }

    pub fn height(self, height: Length) -> Self {
        self.set("h", length(height))
    }

    /// Takes the room left in its row (`f`).
    pub fn grow(self) -> Self {
        self.set("f", json!(1))
    }

    /// How children sit across a row or column.
    pub fn align_items(self, align: Align) -> Self {
        self.set("ai", json!(align.key()))
    }

    /// How children sit along a row or column.
    pub fn justify(self, align: Align) -> Self {
        self.set("jc", json!(align.key()))
    }

    pub fn background(self, colour: impl Into<SurfaceColour>) -> Self {
        self.set("bg", colour.into().to_json())
    }

    /// Text, symbol and progress colour.
    pub fn colour(self, colour: impl Into<SurfaceColour>) -> Self {
        self.set("fg", colour.into().to_json())
    }

    pub fn corner_radius(self, points: f32) -> Self {
        self.set("r", json!(points))
    }

    pub fn border(self, points: f32, colour: impl Into<SurfaceColour>) -> Self {
        self.set("bw", json!(points))
            .set("bc", colour.into().to_json())
    }

    pub fn font_size(self, points: f32) -> Self {
        self.set("fs", json!(points))
    }

    /// A CSS weight, 100 to 900.
    pub fn font_weight(self, weight: u16) -> Self {
        self.set("fw", json!(weight))
    }

    /// Digits all one width, so a changing number does not shift.
    pub fn tabular_digits(self) -> Self {
        self.set("tn", json!(1))
    }

    pub fn opacity(self, opacity: f32) -> Self {
        self.set("o", json!(opacity))
    }

    /// What a screen reader says for it.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.set("al", json!(label.into()))
    }

    /// Opens the app on `url` when tapped.
    pub fn link(self, url: impl Into<String>) -> Self {
        self.set("l", json!(url.into()))
    }

    /// Makes it a button: pressing it dispatches `action` in the app, by its name, without opening the app (iOS
    /// starts it in the background when it is not running). Listen with `cx.on_action`, which needs no window.
    pub fn button(mut self, action: AppAction) -> Self {
        self.action = Some(action);
        self
    }

    /// Its JSON, with `kind` (the activity's or the widget's) in its buttons.
    pub fn to_json(&self, kind: &str) -> Value {
        let mut node = Map::new();
        let (k, content) = match &self.part {
            Part::Column => ("v", None),
            Part::Row => {
                node.insert("d".into(), json!(1));
                ("v", None)
            }
            Part::Text(text) => ("t", Some(("s", json!(text)))),
            Part::Symbol(name) => ("i", Some(("s", json!(name)))),
            Part::Timer { ends, after } => {
                node.insert("ph".into(), json!(after));
                let seconds = ends
                    .duration_since(UNIX_EPOCH)
                    .map_or(0.0, |since| since.as_secs_f64());
                ("m", Some(("v", json!(seconds))))
            }
            Part::Progress(value) => ("p", Some(("v", json!(value.clamp(0.0, 1.0))))),
            Part::Image(path) => ("im", Some(("s", json!(path)))),
        };
        node.insert("k".into(), json!(k));
        if let Some((key, value)) = content {
            node.insert(key.into(), value);
        }
        node.extend(self.style.clone());
        if let Some(action) = &self.action {
            node.insert(
                "wa".into(),
                json!({ "k": kind, "a": action.action.name(), "p": "" }),
            );
        }
        if !self.children.is_empty() {
            let children = self.children.iter().map(|c| c.to_json(kind)).collect();
            node.insert("c".into(), Value::Array(children));
        }
        Value::Object(node)
    }
}

fn length(length: Length) -> Value {
    match length {
        Length::Points(points) => json!(points),
        Length::Fill => json!("f"),
    }
}
