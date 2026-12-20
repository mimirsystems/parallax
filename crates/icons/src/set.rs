//! The set of icons a theme holds: the built-in table by default, any name overridable or added with path strings or
//! a 24 x 24 SVG file's elements.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

use gpui::SharedString;

use crate::{
    Error, ICONS,
    path::{Seg, parse_path},
    style::GRID,
};

/// Parsed drawings: one segment list per stroked path.
pub type Paths = Arc<[Vec<Seg>]>;

/// Name → drawing. [`IconSet::default`] is the built-in Lucide set, every name and alias in [`ICONS`], with the app's
/// own drawings over it. Cloning is cheap (two `Arc`s), so a theme clone never copies the table.
#[derive(Clone, Debug)]
pub struct IconSet {
    /// The app's drawings ([`IconSet::with`], [`IconSet::with_svg`]): they win over a built-in of the same name.
    /// Copied only when a clone that shares it adds one.
    icons: Arc<BTreeMap<SharedString, Paths>>,
    /// One slot per [`ICONS`] row, parsed on first use and kept for every clone of this set; `None` for
    /// [`IconSet::empty`]. Parsing on use keeps a theme build from parsing the 2,500 built-ins up front.
    builtin: Option<Arc<[Builtin]>>,
    /// The square grid the app's drawings are on, in units ([`IconSet::with_grid`]); the built-ins stay on [`GRID`].
    grid: f32,
}

/// A built-in row: its name, and its drawing once something has asked for it (`None` inside: it does not parse).
#[derive(Debug)]
struct Builtin {
    name: SharedString,
    paths: OnceLock<Option<Paths>>,
}

/// The one built-in table every [`IconSet::default`] shares: its parsed paths survive theme rebuilds and
/// light/dark switches instead of being re-allocated (and re-parsed) per set.
static BUILTINS: OnceLock<Arc<[Builtin]>> = OnceLock::new();

fn builtins() -> Arc<[Builtin]> {
    BUILTINS
        .get_or_init(|| {
            ICONS
                .iter()
                .map(|row| Builtin {
                    name: SharedString::new_static(row.name),
                    paths: OnceLock::new(),
                })
                .collect()
        })
        .clone()
}

impl Default for IconSet {
    fn default() -> Self {
        Self {
            icons: Arc::default(),
            builtin: Some(builtins()),
            grid: GRID,
        }
    }
}

fn parse_all(paths: &[&str]) -> Result<Paths, Error> {
    paths.iter().map(|d| parse_path(d)).collect()
}

impl IconSet {
    /// A set with no icons (an app that ships only its own).
    pub fn empty() -> Self {
        Self {
            icons: Arc::default(),
            builtin: None,
            grid: GRID,
        }
    }

    /// This set with the app's drawings on a `grid` x `grid` grid (default 24, Lucide's): an icon set drawn on 15
    /// units takes `with_grid(15.)` and is drawn scaled from there, with no rescaling of its path data. Set it before
    /// [`IconSet::with`] and [`IconSet::with_svg`], which read it (an SVG's `viewBox` must be `0 0 grid grid`). The
    /// built-ins stay on their own 24 grid.
    pub fn with_grid(mut self, grid: f32) -> Self {
        self.grid = grid;
        self
    }

    /// The grid the app's drawings are on ([`IconSet::with_grid`]).
    pub fn grid(&self) -> f32 {
        self.grid
    }

    /// The grid the drawing `name` is on: the app's grid for its own drawings, [`GRID`] for a built-in.
    pub fn grid_of(&self, name: &str) -> f32 {
        match self.icons.contains_key(name) {
            true => self.grid,
            false => GRID,
        }
    }

    /// This set with `name` drawn by `paths` (SVG path strings on the set's grid, 24 by default): replaces the built-in or adds a new name.
    pub fn with(mut self, name: impl Into<SharedString>, paths: &[&str]) -> Result<Self, Error> {
        Arc::make_mut(&mut self.icons).insert(name.into(), parse_all(paths)?);
        Ok(self)
    }

    /// This set with `name` drawn by the shapes of a 24 x 24 SVG file's text ([`parse_svg`]).
    pub fn with_svg(mut self, name: impl Into<SharedString>, svg: &str) -> Result<Self, Error> {
        Arc::make_mut(&mut self.icons).insert(name.into(), parse_svg_on_grid(svg, self.grid)?);
        Ok(self)
    }

    /// The drawing named `name`: the app's own, else the built-in (parsed the first time it is asked for).
    pub fn get(&self, name: &str) -> Option<&Paths> {
        if let Some(paths) = self.icons.get(name) {
            return Some(paths);
        }
        let builtin = self.builtin.as_ref()?;
        let i = ICONS.binary_search_by(|row| row.name.cmp(name)).ok()?;
        builtin[i]
            .paths
            .get_or_init(|| {
                parse_all(ICONS[i].paths)
                    .map_err(|error| {
                        log::error!("icons: built-in `{name}` does not parse: {error}")
                    })
                    .ok()
            })
            .as_ref()
    }

    /// Every name, sorted.
    pub fn names(&self) -> impl Iterator<Item = &SharedString> {
        let builtin = self
            .builtin
            .iter()
            .flat_map(|rows| rows.iter().map(|row| &row.name));
        self.icons
            .keys()
            .chain(builtin)
            .collect::<BTreeSet<_>>()
            .into_iter()
    }
}

/// The attribute `key` of an element's attribute text: walks the `name=value` pairs in order, so a key's text inside
/// another attribute's quoted value never matches. Values are double or single quoted; an unquoted value (not XML,
/// but editors write it) ends at whitespace.
fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = attrs;
    loop {
        let (names, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let (value, tail) = match after.chars().next() {
            Some(quote @ ('"' | '\'')) => after[1..].split_once(quote)?,
            Some(_) | None => after
                .split_once(|c: char| c.is_ascii_whitespace())
                .unwrap_or((after, "")),
        };
        // `names` may hold attributes without a value before this one's name: the name is its last word.
        if names.split_whitespace().last() == Some(key) {
            return Some(value);
        }
        rest = tail;
    }
}

/// The path data of one shape element, written as the equal path string (`rect` with `rx`/`ry` uses arcs).
fn shape_to_d(element: &'static str, attrs: &str) -> Result<String, Error> {
    // A number attribute: missing is `None`, written but not a number is an error.
    let given = |name: &'static str| -> Result<Option<f32>, Error> {
        attr(attrs, name)
            .map(|v| {
                v.trim().parse().map_err(|_| Error::Attr {
                    element,
                    attr: name,
                })
            })
            .transpose()
    };
    let num = |name: &'static str, default: Option<f32>| -> Result<f32, Error> {
        given(name)?.or(default).ok_or(Error::Attr {
            element,
            attr: name,
        })
    };
    Ok(match element {
        "path" => attr(attrs, "d")
            .ok_or(Error::Attr { element, attr: "d" })?
            .to_string(),
        "line" => format!(
            "M{} {}L{} {}",
            num("x1", Some(0.))?,
            num("y1", Some(0.))?,
            num("x2", Some(0.))?,
            num("y2", Some(0.))?
        ),
        "polyline" | "polygon" => {
            let points = attr(attrs, "points").ok_or(Error::Attr {
                element,
                attr: "points",
            })?;
            let numbers: Vec<&str> = points
                .split(|c: char| c.is_ascii_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .collect();
            // Points come in x, y pairs: an odd count is a broken file, not a zero to pad.
            if numbers.len() % 2 == 1 {
                return Err(Error::Attr {
                    element,
                    attr: "points",
                });
            }
            let mut d = String::new();
            for (i, [x, y]) in numbers.as_chunks::<2>().0.iter().enumerate() {
                d += &format!("{}{x} {y}", if i == 0 { "M" } else { "L" });
            }
            if element == "polygon" {
                d.push('Z');
            }
            d
        }
        "circle" | "ellipse" => {
            let (cx, cy) = (num("cx", Some(0.))?, num("cy", Some(0.))?);
            let rx = if element == "circle" {
                num("r", None)?
            } else {
                num("rx", None)?
            };
            let ry = if element == "circle" {
                rx
            } else {
                num("ry", None)?
            };
            format!(
                "M{} {}a{rx} {ry} 0 1 0 {} 0a{rx} {ry} 0 1 0 {} 0Z",
                cx - rx,
                cy,
                2. * rx,
                -2. * rx
            )
        }
        "rect" => {
            let (x, y) = (num("x", Some(0.))?, num("y", Some(0.))?);
            let (w, h) = (num("width", None)?, num("height", None)?);
            // SVG's rule: a missing radius takes the other one's value (both missing: square corners), a negative one is
            // an error, and each is capped at half its side so the corners never overlap.
            let (rx, ry) = match (given("rx")?, given("ry")?) {
                (Some(rx), Some(ry)) => (rx, ry),
                (Some(r), None) | (None, Some(r)) => (r, r),
                (None, None) => (0., 0.),
            };
            for (r, name) in [(rx, "rx"), (ry, "ry")] {
                if r < 0. {
                    return Err(Error::Attr {
                        element,
                        attr: name,
                    });
                }
            }
            let (rx, ry) = (rx.min(w / 2.), ry.min(h / 2.));
            if rx == 0. || ry == 0. {
                format!("M{x} {y}h{w}v{h}h{}Z", -w)
            } else {
                format!(
                    "M{} {y}h{}a{rx} {ry} 0 0 1 {rx} {ry}v{}a{rx} {ry} 0 0 1 {} {ry}h{}a{rx} {ry} 0 0 1 {} {}v{}a{rx} {ry} 0 0 1 {rx} {}Z",
                    x + rx,
                    w - 2. * rx,
                    h - 2. * ry,
                    -rx,
                    -(w - 2. * rx),
                    -rx,
                    -ry,
                    -(h - 2. * ry),
                    -ry
                )
            }
        }
        _ => return Err(Error::Empty),
    })
}

/// Shape elements an icon file may hold; to support another, add its name here and an arm in [`shape_to_d`].
const SHAPES: &[&str] = &[
    "path", "circle", "ellipse", "rect", "line", "polyline", "polygon",
];

/// Markup that holds no shapes, as (what follows its `<`, what ends it); `svg_paths` skips it whole, so a commented-out
/// shape is not drawn. First match wins: to skip another kind, add its row above the catch-all `!` one.
const SKIPPED: &[(&str, &str)] = &[("!--", "-->"), ("![CDATA[", "]]>"), ("?", "?>"), ("!", ">")];

/// Parses a 24 x 24 SVG file's text ([`parse_svg_on_grid`] for another grid): every `<path d>`, `<circle>`, `<ellipse>`, `<rect>`, `<line>`, `<polyline>` and
/// `<polygon>`, in file order, as one stroked path each. Fills, transforms and styles are ignored: icons are
/// stroke drawings, coloured by [`crate::IconStyle`]. A `viewBox` other than `0 0 24 24` is refused (scale the file first).
pub fn parse_svg(svg: &str) -> Result<Paths, Error> {
    parse_svg_on_grid(svg, GRID)
}

/// [`parse_svg`] for an SVG on a `grid` x `grid` grid: its `viewBox` must be `0 0 grid grid`.
pub fn parse_svg_on_grid(svg: &str, grid: f32) -> Result<Paths, Error> {
    svg_paths_on_grid(svg, grid)?
        .iter()
        .map(|d| parse_path(d))
        .collect()
}

/// The path strings [`parse_svg`] draws, one per shape element in file order, each shape written as the equal path
/// string (the Lucide generator, `crates/icons-gen`, writes the built-in table with it).
pub fn svg_paths(svg: &str) -> Result<Vec<String>, Error> {
    svg_paths_on_grid(svg, GRID)
}

/// [`svg_paths`] for an SVG on a `grid` x `grid` grid.
pub fn svg_paths_on_grid(svg: &str, grid: f32) -> Result<Vec<String>, Error> {
    let mut paths = Vec::new();
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        rest = &rest[open + 1..];
        if let Some((_, close)) = SKIPPED.iter().find(|(start, _)| rest.starts_with(start)) {
            rest = rest.find(close).map_or("", |at| &rest[at + close.len()..]);
            continue;
        }
        // The tag ends at the first `>` outside a quoted value.
        let mut quote = None;
        let end = rest
            .char_indices()
            .find(|&(_, c)| match (quote, c) {
                (None, '>') => true,
                (None, '"' | '\'') => {
                    quote = Some(c);
                    false
                }
                (Some(open), c) => {
                    if c == open {
                        quote = None;
                    }
                    false
                }
                (None, _) => false,
            })
            .map_or(rest.len(), |(at, _)| at);
        let tag = &rest[..end];
        let name = tag
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if name == "svg" {
            if let Some(view_box) = attr(tag, "viewBox") {
                let norm = view_box.replace(',', " ");
                let norm = norm.split_whitespace().collect::<Vec<_>>().join(" ");
                if norm != format!("0 0 {grid} {grid}") {
                    return Err(Error::NotGrid(view_box.to_string()));
                }
            }
        } else if let Some(&element) = SHAPES.iter().find(|s| **s == name) {
            paths.push(shape_to_d(element, &tag[name.len()..])?);
        }
        rest = &rest[end..];
    }
    if paths.is_empty() {
        return Err(Error::Empty);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_share_one_builtin_table() {
        let (a, b) = (IconSet::default(), IconSet::default());
        let (a, b) = (
            a.builtin.as_ref().expect("default has builtins"),
            b.builtin.as_ref().expect("default has builtins"),
        );
        assert!(Arc::ptr_eq(a, b), "every default shares the one table");
        assert_eq!(a.len(), ICONS.len());
        assert!(IconSet::empty().builtin.is_none());
    }
}
