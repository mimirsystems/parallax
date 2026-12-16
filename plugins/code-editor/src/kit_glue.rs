// The glue is Parallax's; `Side`, `ScrollbarPlacement`, `StepAction`, `NumberStep` and `state_style::resolve_style` are ported from longbridge/gpui-kit crates/base/src @ e226cb2 (Copyright 2024 - 2026 Longbridge, Apache-2.0).
//! What GPUI Kit's code editor takes from the rest of its base and component crates, mapped to Parallax's in one place so the
//! ported files stay as GPUI Kit wrote them. Our scrollbar, state styles, role override and colour roles stand in for
//! theirs; the overscroll bounce is the fork's own (patch 0017), so the editor's own stays off.

use web_time::Instant;

use parallax::gpui::{
    AnyElement, App, Bounds, Entity, EntityId, Global, IntoElement, Pixels, Point, ScrollEvent,
    Size, StyleRefinement, TouchPhase, Window, px,
};

pub use parallax::widgets::{
    A11yDisabledExt, ActiveTheme, ScrollbarAxis, ScrollbarHandle, StateStyle, Theme,
};
pub use parallax::widgets::{ColorTokens, LayoutDirection, RoleOverride};
pub use parallax_kit_base::{StyledExt, TestSupportExt};
/// GPUI Kit's test-support wrapper, which ours does not have: the element itself.
pub type ObservedElement<E> = E;

/// GPUI Kit's `state_style::resolve_style`: `instance`, then each active state over it, in order.
pub(crate) mod state_style {
    use super::*;

    pub(crate) fn resolve_style<'a>(
        instance: &StyleRefinement,
        active_states: impl IntoIterator<Item = &'a StyleRefinement>,
    ) -> StyleRefinement {
        use parallax::gpui::Refineable as _;
        let mut style = StyleRefinement::default();
        style.refine(instance);
        for state in active_states {
            style.refine(state);
        }
        style
    }
}

/// The syntax styles of `Theme::code` as a highlight resolver: a capture with no row of its own falls back to the row of the
/// part before its last dot (`string.escape` to `string`), as GPUI Kit's `SyntaxColors::style` does.
pub struct ThemeSyntax {
    styles: Vec<(&'static str, parallax::widgets::CodeStyle)>,
}

impl ThemeSyntax {
    pub fn of(theme: &Theme) -> Self {
        ThemeSyntax {
            styles: theme.code.syntax.clone(),
        }
    }
}

impl crate::input::HighlightStyleResolver for ThemeSyntax {
    fn style(&self, name: &str) -> Option<parallax::gpui::HighlightStyle> {
        if name.is_empty() {
            return None;
        }
        let row = self.styles.iter().find(|(row, _)| *row == name);
        match (row, name.rsplit_once('.')) {
            (Some((_, style)), _) => Some(parallax::gpui::HighlightStyle {
                color: Some(style.color),
                font_weight: style.bold.then_some(parallax::gpui::FontWeight::BOLD),
                font_style: style.italic.then_some(parallax::gpui::FontStyle::Italic),
                ..Default::default()
            }),
            (None, Some((parent, _))) => crate::input::HighlightStyleResolver::style(self, parent),
            (None, None) => None,
        }
    }
}

/// A enum for defining the side of the element (GPUI Kit's `Side`, crates/base/src/geometry.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
}

impl Side {
    #[inline]
    pub fn is_left(&self) -> bool {
        matches!(self, Self::Left)
    }

    #[inline]
    pub fn is_right(&self) -> bool {
        matches!(self, Self::Right)
    }
}

/// Where the scrollbars sit in the viewport (GPUI Kit's `ScrollbarPlacement`, crates/base/src/scrollbar.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarPlacement {
    /// Vertical scrollbar on the right, horizontal scrollbar at the bottom.
    #[default]
    BottomRight,
    /// Vertical scrollbar on the left, horizontal scrollbar at the bottom.
    BottomLeft,
    /// Vertical scrollbar on the right, horizontal scrollbar at the top.
    TopRight,
    /// Vertical scrollbar on the left, horizontal scrollbar at the top.
    TopLeft,
}

impl ScrollbarPlacement {
    #[inline]
    pub fn is_left(&self) -> bool {
        matches!(self, Self::BottomLeft | Self::TopLeft)
    }

    #[inline]
    pub fn is_top(&self) -> bool {
        matches!(self, Self::TopRight | Self::TopLeft)
    }
}

/// What a numeric editor's step is asked for (GPUI Kit's `StepAction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepAction {
    Decrement,
    Increment,
}

/// Strategy used by numeric editors when stepping their value (GPUI Kit's `NumberStep`).
#[derive(Clone)]
pub enum NumberStep {
    Fixed(f64),
    ByValue(std::rc::Rc<dyn Fn(f64, StepAction, &mut App) -> f64>),
}

impl NumberStep {
    pub fn by_value(f: impl Fn(f64, StepAction, &mut App) -> f64 + 'static) -> Self {
        Self::ByValue(std::rc::Rc::new(f))
    }

    pub(crate) fn value(&self, current: f64, action: StepAction, cx: &mut App) -> f64 {
        match self {
            Self::Fixed(step) => *step,
            Self::ByValue(f) => f(current, action, cx),
        }
    }
}

impl From<f64> for NumberStep {
    fn from(step: f64) -> Self {
        Self::Fixed(step)
    }
}

/// GPUI Kit's `Scrollbar`, the builder the editor calls, over the theme's scrollbar. The theme's bar sits on the
/// right and the bottom, whatever the placement says.
pub struct Scrollbar {
    inner: parallax::widgets::Scrollbar,
}

impl Scrollbar {
    pub fn new(handle: &(impl ScrollbarHandle + Clone)) -> Self {
        Scrollbar {
            inner: parallax::widgets::Scrollbar::new("code-editor-scrollbar", handle)
                .axis(ScrollbarAxis::Both),
        }
    }

    pub fn vertical(handle: &(impl ScrollbarHandle + Clone)) -> Self {
        Scrollbar {
            inner: parallax::widgets::Scrollbar::new("code-editor-scrollbar", handle)
                .axis(ScrollbarAxis::Vertical),
        }
    }

    /// The width of a bar's track: the thumb at its widest and the inset on both sides, as the theme draws it.
    pub fn themed_track_width(cx: &App) -> Pixels {
        let lists = &cx.theme().lists;
        lists.scrollbar_thumb_active + lists.scrollbar_inset * 2.
    }

    pub fn full_width(&self, cx: &App) -> Pixels {
        Self::themed_track_width(cx)
    }

    pub fn placement(self, _: ScrollbarPlacement) -> Self {
        self
    }

    pub fn viewport_bounds(self, _: Bounds<Pixels>) -> Self {
        self
    }

    pub fn horizontal_viewport_bounds(self, _: Bounds<Pixels>) -> Self {
        self
    }

    pub fn scroll_viewport_size(self, _: Size<Pixels>) -> Self {
        self
    }

    pub fn scroll_size(self, _: Size<Pixels>) -> Self {
        self
    }
}

impl IntoElement for Scrollbar {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        self.inner.into_any_element()
    }
}

/// GPUI Kit's `GlobalState`, the three touch calls the editor makes: when a finger last went down, so a press that follows
/// is known to be a tap's. Window-level text selection is not ours, so suppressing it does nothing.
#[derive(Default)]
pub struct GlobalState {
    last_touch: Option<Instant>,
}

impl Global for GlobalState {}

impl GlobalState {
    pub fn note_touch(cx: &mut App) {
        cx.default_global::<Self>().last_touch = Some(Instant::now());
    }

    pub fn is_touch_press(cx: &App) -> bool {
        cx.try_global::<Self>()
            .and_then(|state| state.last_touch)
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(1))
    }

    pub fn is_in_deferred_context(_: &App) -> bool {
        false
    }

    pub fn suppress_text_selection(_: &mut App) {}
}

/// GPUI Kit's `ScrollBounce`: the editor's own stretch past its ends is off, as the fork bounces every scroll area (patch 0017).
pub struct ScrollBounce;

impl ScrollBounce {
    #[allow(
        clippy::new_ret_no_self,
        reason = "GPUI Kit's `ScrollBounce::new` wraps the rows"
    )]
    pub fn new<E>(_: &'static str, _: &impl ScrollbarHandle, rows: E) -> KeptRows<E> {
        KeptRows(rows)
    }

    pub fn enabled_by_default() -> bool {
        false
    }
}

/// GPUI Kit's `Overscroll`, inert: with the bounce off it never leaves its edge.
#[derive(Default)]
pub(crate) struct Overscroll;

impl Overscroll {
    pub(crate) fn offset(&self) -> f32 {
        0.
    }

    pub(crate) fn is_dragging(&self) -> bool {
        false
    }

    pub(crate) fn interrupt_drag(&mut self, _: Instant) -> bool {
        false
    }

    pub(crate) fn packet(
        &mut self,
        delta: f32,
        _: TouchPhase,
        _: f32,
        _: Instant,
        mut scroll: impl FnMut(f32) -> f32,
    ) -> bool {
        scroll(delta);
        false
    }

    pub(crate) fn touch_phase(&mut self, _: TouchPhase, _: Instant) {}

    pub(crate) fn step(&mut self, _: Instant) -> bool {
        false
    }

    pub(crate) fn reset(&mut self) {}
}

pub(crate) mod overscroll {
    pub(crate) use super::Overscroll;
    pub(crate) use web_time::Instant;
}

/// GPUI Kit's `scroll_bounce`: which scroll area takes a wheel event among nested ones, which the fork decides itself, so
/// the editor claims every event it can use.
pub(crate) mod scroll_bounce {
    use super::*;
    use parallax::gpui::{DispatchPhase, HitboxId};

    pub(crate) fn observe_scroll(_: &ScrollEvent, _: DispatchPhase, _: &mut Window, _: &mut App) {}

    pub(crate) fn take_scroll(_: HitboxId, _: &ScrollEvent, _: &mut App) -> Option<bool> {
        None
    }

    pub(crate) fn scroll_start_pending(_: &ScrollEvent, _: &mut Window, _: &mut App) -> bool {
        false
    }

    pub(crate) fn take_scroll_start(_: &ScrollEvent, _: &mut Window, _: &mut App) -> bool {
        false
    }

    pub(crate) fn claimed_around(_: HitboxId, _: &mut Window, _: &mut App) -> bool {
        false
    }

    pub(crate) fn claim_scroll(
        _: HitboxId,
        _: Option<()>,
        _: bool,
        _: &ScrollEvent,
        _: &mut Window,
        _: &mut App,
    ) -> bool {
        true
    }

    /// Whether a wheel gesture is still held by the editor.
    #[derive(Default)]
    pub(crate) struct WheelHold;

    impl WheelHold {
        pub(crate) fn begin(&mut self, _: &ScrollEvent) {}

        pub(crate) fn take_interruption(&mut self) -> Option<Instant> {
            None
        }

        pub(crate) fn take_end(&mut self) -> Option<(TouchPhase, Instant)> {
            None
        }

        pub(crate) fn is_current(&self) -> bool {
            false
        }

        pub(crate) fn note_release(&mut self, _: Instant) {}

        pub(crate) fn hold(
            &mut self,
            _: bool,
            _: bool,
            _: Instant,
            _: &mut Window,
            _: EntityId,
            _: &mut App,
        ) {
        }

        pub(crate) fn holds(&self, _: &ScrollEvent, _: Instant) -> bool {
            false
        }
    }
}

/// Whether a highlight theme is for a light or a dark window (GPUI Kit's `ThemeMode`).
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    schemars::JsonSchema,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

/// The highlight theme of the running theme: its syntax styles and editor colours as GPUI Kit's theme types hold them. The
/// styles go through the schema's own serde, so the theme types stay as GPUI Kit wrote them.
fn highlight_theme_of(
    name: &str,
    mode: ThemeMode,
    colors: &ColorTokens,
    code: &parallax::widgets::CodeTokens,
) -> crate::highlighter::HighlightTheme {
    let syntax = serde_json::Value::Object(
        code.syntax
            .iter()
            .map(|(name, style)| {
                let mut row = serde_json::Map::new();
                row.insert("color".into(), serde_json::json!(style.color));
                if style.italic {
                    row.insert("font_style".into(), "italic".into());
                }
                if style.bold {
                    row.insert("font_weight".into(), 700.into());
                }
                (name.to_string(), serde_json::Value::Object(row))
            })
            .collect(),
    );
    crate::highlighter::HighlightTheme {
        name: name.into(),
        appearance: mode,
        style: crate::highlighter::HighlightThemeStyle {
            editor_background: Some(colors.background),
            editor_foreground: Some(colors.foreground),
            editor_active_line: Some(code.active_line),
            editor_line_number: Some(code.line_number),
            editor_active_line_number: Some(code.active_line_number),
            editor_invisible: Some(code.invisible),
            editor_gutter_background: Some(code.gutter_background),
            syntax: serde_json::from_value(syntax).unwrap_or_default(),
            ..Default::default()
        },
    }
}

/// The running theme's highlight theme (GPUI Kit's `cx.theme().highlight_theme`).
pub(crate) fn highlight_theme(cx: &App) -> std::sync::Arc<crate::highlighter::HighlightTheme> {
    let theme = cx.theme();
    let mode = match theme.appearance {
        parallax::widgets::Appearance::Light => ThemeMode::Light,
        parallax::widgets::Appearance::Dark => ThemeMode::Dark,
    };
    std::sync::Arc::new(highlight_theme_of(
        "Theme",
        mode,
        &theme.colors,
        &theme.code,
    ))
}

/// GPUI Kit's `DEFAULT_THEME_COLORS`: the highlight theme of each mode, from `Theme::code` of the neutral palettes. The first
/// of each pair is GPUI Kit's theme colour record, which has no counterpart here.
pub static DEFAULT_THEME_COLORS: std::sync::LazyLock<
    std::collections::HashMap<ThemeMode, ((), std::sync::Arc<crate::highlighter::HighlightTheme>)>,
> = std::sync::LazyLock::new(|| {
    [
        (
            ThemeMode::Light,
            "Default Light",
            ColorTokens::NEUTRAL_LIGHT,
        ),
        (ThemeMode::Dark, "Default Dark", ColorTokens::NEUTRAL_DARK),
    ]
    .into_iter()
    .map(|(mode, name, colors)| {
        let size = parallax::widgets::SizeTokens::neutral(parallax::gpui::px(44.));
        let code = parallax::widgets::CodeTokens::derive(&colors, &size);
        (
            mode,
            (
                (),
                std::sync::Arc::new(highlight_theme_of(name, mode, &colors, &code)),
            ),
        )
    })
    .collect()
});

/// The syntax tree a grammar builds, which a build without grammars has none of (GPUI Kit's `input::Tree` stand-in).
#[cfg(not(grammars))]
pub struct Tree;

/// The rows [`ScrollBounce`] was handed, unchanged.
pub struct KeptRows<E>(E);

impl<E> KeptRows<E> {
    pub fn enabled(self, _: bool) -> Self {
        self
    }
}

impl<E: IntoElement> IntoElement for KeptRows<E> {
    type Element = E::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
}
