// The roles follow Radix Themes' `Heading`, `Text` and `Code` (radix-ui/themes packages/radix-ui-themes/src/components,
// @ 3.3.0; MIT, see third_party/radix-themes/LICENSE) and Flutter's `TextTheme` (display, headline, body roles); the
// prose block follows Tailwind Typography's `prose` (tailwindcss-typography src/styles.js @ v0.5.20; MIT, see
// third_party/tailwindcss-typography/LICENSE). Their numbers live in the type ramp (theme_text.rs); this file holds no
// ported code beyond CSS's rule for an unmeasurable `ch` (CSS Values and Units 4, §6.1.1: 0.5em).

//! Semantic typography: [`Heading`], [`Text`] and [`Prose`] set themselves from the theme's type ramp, colours and the
//! OS text scale, so app code names a role, never a size (docs/widgets-typography.md).

use std::cell::Cell;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::panic::Location;
use std::rc::Rc;

use gpui::{
    App, ElementId, FontFeatureTag, FontFeatures, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::theme_text::Typeset as _;
use crate::{ActiveTheme as _, ColorTokens, Root, StyledExt as _, TextTokens, TypeStyle};

/// What a [`Text`] is: picks its ramp role, colour, family and accessibility role ([`TextKind::look`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextKind {
    /// The largest heading: a screen's large title ([`Heading::display`]).
    Display,
    /// A page's first heading ([`Heading::h1`]).
    H1,
    /// A section heading ([`Heading::h2`]).
    H2,
    /// A sub-section heading ([`Heading::h3`]).
    H3,
    /// Running text ([`Text::body`]).
    Body,
    /// Secondary running text, in the muted colour ([`Text::muted`]).
    Muted,
    /// Small secondary text: a timestamp, a count, a hint ([`Text::caption`]).
    Caption,
    /// Code and other monospaced text ([`Text::mono`]).
    Mono,
}

/// How a [`Text`]'s digits are spaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numerals {
    /// The font's own digits (most are proportional).
    Proportional,
    /// Equal-width digits (OpenType `tnum`), so a changing number never shifts; a font without them keeps its own.
    Tabular,
}

/// The family a role is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    /// The window's family.
    Window,
    /// The monospaced family the window's [`Root`] resolved ([`TextTokens::mono_families`]).
    Mono,
}

/// One kind's look: its ramp role, its colour, its family and its heading level (none: not a heading).
type Look = (
    fn(&TextTokens) -> TypeStyle,
    fn(&ColorTokens) -> Hsla,
    Family,
    Option<usize>,
);

impl TextKind {
    /// Kind → look. Add a row with a new kind.
    fn look(self) -> Look {
        match self {
            TextKind::Display => (|t| t.display, |c| c.foreground, Family::Window, Some(1)),
            TextKind::H1 => (|t| t.h1, |c| c.foreground, Family::Window, Some(1)),
            TextKind::H2 => (|t| t.h2, |c| c.foreground, Family::Window, Some(2)),
            TextKind::H3 => (|t| t.h3, |c| c.foreground, Family::Window, Some(3)),
            TextKind::Body => (|t| t.body, |c| c.foreground, Family::Window, None),
            TextKind::Muted => (|t| t.body, |c| c.muted_foreground, Family::Window, None),
            TextKind::Caption => (|t| t.caption, |c| c.muted_foreground, Family::Window, None),
            TextKind::Mono => (|t| t.mono, |c| c.foreground, Family::Mono, None),
        }
    }
}

/// The box a [`Text`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextBox {
    /// Its line height (the default).
    Line,
    /// Its first line's cap height (Capsize's trim, [`crate::capsize`]): centred in a row of controls, its baseline
    /// is theirs.
    Cap,
}

/// A run of text in one ramp role: its size and weight (times the OS text scale), line height, colour and family come
/// from the theme. In a flex row it shrinks to its widest word (CSS's `min-width: auto`), so long text wraps between
/// words instead of pushing past its parent. Style it like a `div` to override (the app's styles win).
#[derive(IntoElement)]
pub struct Text {
    kind: TextKind,
    text: SharedString,
    numerals: Numerals,
    text_box: TextBox,
    id: ElementId,
    style: StyleRefinement,
    tier: crate::surface::SurfaceTier,
}

impl Text {
    #[track_caller]
    fn new(kind: TextKind, text: SharedString) -> Self {
        // A heading's accessibility node needs an id: the call site and the text, as GPUI's `text!` takes the call
        // site, so headings made in one loop differ.
        let at = Location::caller();
        let mut hash = DefaultHasher::new();
        (at.file(), at.line(), at.column(), text.as_ref()).hash(&mut hash);
        Self {
            kind,
            text,
            numerals: Numerals::Proportional,
            text_box: TextBox::Line,
            id: ElementId::Integer(hash.finish()),
            style: StyleRefinement::default(),
            tier: crate::surface::SurfaceTier::Ground,
        }
    }

    /// The tier the text sits on: inside a card, sheet or popover, that container's inner tier (`tier.up()`); muted
    /// and caption text keep their contrast against it (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Running text.
    #[track_caller]
    pub fn body(text: impl Into<SharedString>) -> Self {
        Self::new(TextKind::Body, text.into())
    }

    /// Secondary running text, in the muted colour.
    #[track_caller]
    pub fn muted(text: impl Into<SharedString>) -> Self {
        Self::new(TextKind::Muted, text.into())
    }

    /// Small secondary text in the muted colour: a timestamp, a count, a hint.
    #[track_caller]
    pub fn caption(text: impl Into<SharedString>) -> Self {
        Self::new(TextKind::Caption, text.into())
    }

    /// Code and other monospaced text, in the first of the theme's monospaced families the window has.
    #[track_caller]
    pub fn mono(text: impl Into<SharedString>) -> Self {
        Self::new(TextKind::Mono, text.into())
    }

    /// Equal-width digits, for numbers that change (a timer, a total).
    pub fn tabular(mut self) -> Self {
        self.numerals = Numerals::Tabular;
        self
    }

    /// Trims the space above the caps and below the baseline (Capsize's leading trim), so the text takes exactly its
    /// cap height: centred beside the generic controls in an `HStack`, it shares their first baseline
    /// (docs/widgets-fluid.md). For a one-line label; wrapped lines keep their line height between them.
    pub fn cap_trimmed(mut self) -> Self {
        self.text_box = TextBox::Cap;
        self
    }

    /// The id of a heading's accessibility node, in place of the one made from its call site and text: keep a
    /// heading's node across text changes.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }
}

/// Headings: each constructor makes a [`Text`] in a heading role, with an accessibility heading node of its level.
pub enum Heading {}

impl Heading {
    /// The largest heading: a screen's large title (the ramp's `display`), heading level 1.
    #[track_caller]
    pub fn display(text: impl Into<SharedString>) -> Text {
        Text::new(TextKind::Display, text.into())
    }

    /// A page's first heading, level 1.
    #[track_caller]
    pub fn h1(text: impl Into<SharedString>) -> Text {
        Text::new(TextKind::H1, text.into())
    }

    /// A section heading, level 2.
    #[track_caller]
    pub fn h2(text: impl Into<SharedString>) -> Text {
        Text::new(TextKind::H2, text.into())
    }

    /// A sub-section heading, level 3.
    #[track_caller]
    pub fn h3(text: impl Into<SharedString>) -> Text {
        Text::new(TextKind::H3, text.into())
    }
}

impl Styled for Text {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Text {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (role, color, family, heading_level) = self.kind.look();
        let theme = cx.theme();
        let mono = match family {
            Family::Window => None,
            Family::Mono => Root::read(window, cx)
                .ok()
                .and_then(|root| root.mono_family().cloned()),
        };
        let style = role(&theme.text);
        let scale = cx.text_scale_factor();
        // TextBox → the margins that trim its box: none, or Capsize's trim at its size and line height.
        let trim = match self.text_box {
            TextBox::Line => crate::capsize::CapTrim {
                top: 0.,
                bottom: 0.,
            },
            TextBox::Cap => {
                let mut font = window.text_style().font();
                if let Some(family) = mono.clone() {
                    font.family = family;
                }
                let ts = window.text_system();
                let id = ts.resolve_font(&font);
                let size = style.size * scale;
                crate::capsize::cap_trim(
                    f32::from(ts.ascent(id, size)),
                    f32::from(ts.descent(id, size)),
                    f32::from(ts.cap_height(id, size)),
                    f32::from(size) * style.line_height,
                )
            }
        };
        let text = div()
            .mt(px(-trim.top))
            .mb(px(-trim.bottom))
            .typeset(style, scale)
            .text_color(color(&theme.colors_on(self.tier)))
            .when_some(mono, |this, family| this.font_family(family))
            .when(self.numerals == Numerals::Tabular, |this| {
                this.font_features(tabular_digits())
            })
            .refine_style(&self.style)
            .child(self.text);
        match heading_level {
            Some(level) => text
                .id(instance_id(self.id, window))
                .role(Role::Heading)
                .aria_level(level)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

/// Digits all as wide as each other (OpenType `tnum`), so a number does not jitter as it changes.
pub(crate) fn tabular_digits() -> FontFeatures {
    FontFeatures::new(FontFeatureTag::new(*b"tnum").map(|tag| (tag, 1)))
}

/// `id` made unique among this frame's headings under the same parent: the first keeps it, the n-th after it becomes
/// (id, n). Identical headings from one call site (a loop, a helper called twice) share their call-site id, and GPUI
/// drops a second node with an id already in the tree; GPUI has no per-instance or sibling index to tell them apart,
/// so each id counts its uses in the frame (element state under that id), reset once the frame is drawn
/// (`on_next_frame`: one callback per id per drawn frame, no redraw). Order in the frame keeps each one's id stable.
fn instance_id(id: ElementId, window: &mut Window) -> ElementId {
    let n = window.with_global_id(id.clone(), |global, window| {
        window.with_element_state(global, |uses: Option<Rc<Cell<u64>>>, window| {
            let uses = uses.unwrap_or_default();
            let n = uses.get();
            uses.set(n + 1);
            if n == 0 {
                let reset = uses.clone();
                window.on_next_frame(move |_, _| reset.set(0));
            }
            (n, uses)
        })
    });
    match n {
        0 => id,
        n => {
            let mut hash = DefaultHasher::new();
            (id, n).hash(&mut hash);
            ElementId::Integer(hash.finish())
        }
    }
}

/// Paragraphs of running text, each a [`Text::body`], set as a reading column: lines no longer than the theme's
/// measure ([`TextTokens::measure`], about 65 characters) and paragraphs [`TextTokens::paragraph_gap`] apart. It fills
/// its parent up to the measure.
#[derive(IntoElement)]
pub struct Prose {
    paragraphs: Vec<Text>,
    measure: Option<f32>,
    tier: crate::surface::SurfaceTier,
    style: StyleRefinement,
}

impl Prose {
    /// A block of `paragraphs`.
    pub fn new(paragraphs: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        Self {
            paragraphs: paragraphs.into_iter().map(Text::body).collect(),
            measure: None,
            tier: crate::surface::SurfaceTier::Ground,
            style: StyleRefinement::default(),
        }
    }

    /// The tier the prose sits on (inside a card or sheet, its inner tier).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// The longest line in widths of "0", over the theme's [`TextTokens::measure`].
    pub fn measure(mut self, ch: f32) -> Self {
        self.measure = Some(ch);
        self
    }
}

impl Styled for Prose {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Prose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = &cx.theme().text;
        let size = text.body.size * cx.text_scale_factor();
        let tier = self.tier;
        let measure = self.measure.unwrap_or(text.measure);
        // CSS's `ch`: the advance of "0" in the font the text is set in; 0.5em where it cannot be measured.
        let font = window.text_style().font();
        let system = window.text_system();
        let ch = system
            .ch_advance(system.resolve_font(&font), size)
            .unwrap_or(size * 0.5);
        let gap: Pixels = px((size * text.paragraph_gap).as_f32().round());
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .max_w(ch * measure)
            .gap(gap)
            .refine_style(&self.style)
            .children(
                self.paragraphs
                    .into_iter()
                    .map(|paragraph| paragraph.tier(tier)),
            )
    }
}
