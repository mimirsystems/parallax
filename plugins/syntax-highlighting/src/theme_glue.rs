//! What the highlighter needs of Parallax's theme, mapped in one place so the ported files stay as GPUI Kit wrote them: the
//! syntax styles of `Theme::code` as GPUI Kit's `HighlightTheme`, and its `ThemeMode` and `DEFAULT_THEME_COLORS`.
//! The glue is Parallax's.

use parallax::gpui::App;
use parallax::widgets::{ActiveTheme as _, ColorTokens};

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
pub fn highlight_theme_of(
    name: &str,
    mode: ThemeMode,
    colors: &ColorTokens,
    code: &parallax::widgets::CodeTokens,
) -> crate::HighlightTheme {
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
    crate::HighlightTheme {
        name: name.into(),
        appearance: mode,
        style: crate::HighlightThemeStyle {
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

/// The highlight theme of the running theme ([`highlight_theme_of`]). It is rebuilt only when the colours or the code tokens
/// differ from the last call's, so a caller per line pays one comparison, not the JSON round trip.
pub fn highlight_theme(cx: &App) -> std::sync::Arc<crate::HighlightTheme> {
    static LAST: std::sync::Mutex<Option<LastHighlightTheme>> = std::sync::Mutex::new(None);
    let theme = cx.theme();
    let key = (theme.appearance, theme.colors, theme.code.clone());
    // A poisoned lock only means a rebuild panicked: the cache is still a whole value or `None`.
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(last) = last.as_ref()
        && last.key == key
    {
        return last.built.clone();
    }
    let mode = match key.0 {
        parallax::widgets::Appearance::Light => ThemeMode::Light,
        parallax::widgets::Appearance::Dark => ThemeMode::Dark,
    };
    let built = std::sync::Arc::new(highlight_theme_of("Theme", mode, &key.1, &key.2));
    *last = Some(LastHighlightTheme {
        key,
        built: built.clone(),
    });
    built
}

/// What [`highlight_theme`] built last, and the theme parts it was built from.
struct LastHighlightTheme {
    key: (
        parallax::widgets::Appearance,
        ColorTokens,
        parallax::widgets::CodeTokens,
    ),
    built: std::sync::Arc<crate::HighlightTheme>,
}

/// GPUI Kit's `DEFAULT_THEME_COLORS`: the highlight theme of each mode, from `Theme::code` of the neutral palettes. The first
/// of each pair is GPUI Kit's theme colour record, which has no counterpart here.
pub static DEFAULT_THEME_COLORS: std::sync::LazyLock<
    std::collections::HashMap<ThemeMode, ((), std::sync::Arc<crate::HighlightTheme>)>,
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
