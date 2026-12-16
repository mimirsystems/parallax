// Ported from longbridge/gpui-kit crates/base/src/theme.rs @ 57db94a. Copyright 2024 - 2026 Longbridge. Apache-2.0,
// see third_party/gpui-kit/LICENSE.
//
// Dropped: the scrollbar, resizable, plot and cursor-blink themes (widgets not ported), `Default` and the silent
// fallback to it in `Theme::global` (the app sets a theme; reading none is `Error::NoTheme`), serde. Added: the
// size, motion and material groups, the neutral preset, `Theme::set`, and `Theme::sync_system_appearance` after
// gpui-kit crates/component/src/theme/mod.rs (`sync_system_appearance`: the window's appearance, kept in step
// through `observe_window_appearance`; the light/dark theme pair is the app's `build` function).

//! Theme as data: one [`Theme`] value of tokens in a GPUI global the app sets, read by every widget. See
//! docs/widgets-theme.md.

use gpui::{App, Global, Subscription, Window, WindowAppearance};
use parallax_platform::behaviour::Behaviour;

use crate::{
    Error,
    color_picker::ColorPickerTokens,
    layout::LayoutTokens,
    part_tokens::PartTokens,
    slider::elastic::ElasticBase,
    space::SpaceTokens,
    surface::SurfaceTokens,
    theme_feedback::FeedbackTokens,
    theme_lists::ListTokens,
    theme_styles::ThemeStyles,
    theme_text::TextTokens,
    theme_tokens::{
        ColorTokens, MaterialTokens, MotionTokens, RadiusTokens, ShadowTokens, SizeTokens,
    },
};

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// Dark text on light surfaces.
    Light,
    /// Light text on dark surfaces.
    Dark,
}

impl Appearance {
    /// Light or dark for GPUI's window appearance: the vibrant (translucent) variants are their base.
    pub fn of_window(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
        }
    }
}

/// Every look value a widget reads. Build one from a preset ([`Theme::neutral`]) and change any field; set it with
/// [`Theme::set`].
#[derive(Clone)]
#[non_exhaustive]
pub struct Theme {
    /// Light or dark: which palette the colours came from.
    pub appearance: Appearance,
    /// Colour roles every widget paints with.
    pub colors: ColorTokens,
    /// The type ramp: the font family and one size, weight and line height per text role.
    pub text: TextTokens,
    /// Control metrics, the touch-target minimum, toggle and navigation sizes.
    pub size: SizeTokens,
    /// Corner radii.
    pub radius: RadiusTokens,
    /// The spacing steps containers pad and gap with (docs/widgets-space.md).
    pub space: SpaceTokens,
    /// Section gaps, divider insets and the split handle (docs/widgets-layout.md).
    pub layout: LayoutTokens,
    /// How far each surface tier's ground steps from the background (docs/widgets-surface.md).
    pub surfaces: SurfaceTokens,
    /// Drop shadows by elevation.
    pub shadow: ShadowTokens,
    /// Default transitions, reduced motion and tooltip timing.
    pub motion: MotionTokens,
    /// What surfaces and the scrim are made of.
    pub material: MaterialTokens,
    /// Lists, scroll views, cards and avatars (docs/widgets-lists.md).
    pub lists: ListTokens,
    /// Toasts, progress, spinner, skeleton and badge (docs/widgets-feedback.md).
    pub feedback: FeedbackTokens,
    /// Chart colours and motion (parallax-charts).
    pub charts: crate::theme_charts::ChartTokens,
    /// Code editor colours (parallax-code-editor).
    pub code: crate::theme_code::CodeTokens,
    /// Dockable panel colours and motion (parallax-dock-panels).
    pub dock: crate::theme_dock::DockTokens,
    /// Data table colours (parallax-data-table).
    pub table: crate::theme_table::TableTokens,
    /// The diff viewer's row height, gutter and scroll steps (parallax-diff-viewer).
    pub diff: crate::theme_diff::DiffTokens,
    /// Stream fade timings and description list sizes (parallax-rich-text).
    pub rich_text: crate::theme_rich_text::RichTextTokens,
    /// The colour picker's sizes (docs/widgets-color-picker.md).
    pub color_picker: ColorPickerTokens,
    /// Parts a look adds to the everyday widgets; every default is today's look.
    pub parts: PartTokens,
    /// The theme sheet: part × state styles per widget, over each widget's look and under the app's own
    /// (docs/widgets-styling.md).
    pub styles: ThemeStyles,
    /// Every tier's colours from `colors` and `surfaces` ([`Theme::resolve`]).
    pub(crate) resolved: crate::surface::ResolvedTiers,
}

impl Global for Theme {}

impl Theme {
    /// The neutral built-in preset (gpui-base's palette) in `appearance`, with the touch-target minimum of the
    /// platform behaviour row `behaviour` (`parallax_platform::behaviour::device_behaviour()?` for this device, once at start) and
    /// the spacing of its density.
    pub fn neutral(appearance: Appearance, behaviour: &Behaviour) -> Self {
        // Preset table: appearance → palette. Add a palette as a `ColorTokens` const and a row here.
        let colors = match appearance {
            Appearance::Light => ColorTokens::NEUTRAL_LIGHT,
            Appearance::Dark => ColorTokens::NEUTRAL_DARK,
        };
        // The device's density, read once from the row: a hybrid laptop never reflows on a mouse ↔ touch switch.
        let size = SizeTokens::neutral(behaviour.min_touch_target);
        let space = SpaceTokens::derive(&ElasticBase::DEFAULT, behaviour.primary_input.density());
        let surfaces = SurfaceTokens::material3(appearance);
        Theme {
            appearance,
            colors,
            text: TextTokens::NEUTRAL,
            size,
            radius: RadiusTokens::NEUTRAL,
            space,
            layout: LayoutTokens::derive(&space),
            surfaces,
            shadow: ShadowTokens::elevations(colors.shadow),
            motion: MotionTokens::neutral(),
            material: MaterialTokens::frosted(&colors),
            lists: ListTokens::neutral(behaviour.target),
            feedback: FeedbackTokens::neutral(appearance, &colors),
            charts: crate::theme_charts::ChartTokens::derive(&colors, &MotionTokens::neutral()),
            code: crate::theme_code::CodeTokens::derive(&colors, &size),
            dock: crate::theme_dock::DockTokens::derive(&colors),
            table: crate::theme_table::TableTokens::derive(&colors, &size),
            diff: crate::theme_diff::DiffTokens::derive(&TextTokens::NEUTRAL, &size),
            rich_text: crate::theme_rich_text::RichTextTokens::derive(&TextTokens::NEUTRAL, &size),
            color_picker: ColorPickerTokens::NEUTRAL,
            parts: PartTokens::default(),
            styles: ThemeStyles::default(),
            resolved: crate::surface::ResolvedTiers::of(colors, surfaces),
        }
    }

    /// Makes `self` the app's theme and redraws every window. Its `motion.reduce_motion` becomes the app's
    /// ([`parallax_motion::AppReduceMotion`]), so `window.animated`, chains and navigators follow it as widgets do.
    pub fn set(mut self, cx: &mut App) {
        self.resolve();
        cx.set_global(self.parts.icons.clone());
        cx.set_global(parallax_motion::AppReduceMotion(self.motion.reduce_motion));
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// Follows the OS light/dark setting: sets `build(appearance)` for `window`'s appearance now, and again each time
    /// the OS switches. Nothing follows the OS unless the app calls this (a fixed theme stays fixed); the theme
    /// follows while the returned subscription lives, so drop it to stop (a "Light / Dark / System" setting keeps
    /// it only for System).
    ///
    /// ```ignore
    /// let row = parallax_platform::behaviour::device_behaviour()?;
    /// let sync = Theme::sync_system_appearance(window, cx, move |appearance| Theme::neutral(appearance, &row));
    /// ```
    pub fn sync_system_appearance(
        window: &mut Window,
        cx: &mut App,
        build: impl Fn(Appearance) -> Theme + 'static,
    ) -> Subscription {
        build(Appearance::of_window(window.appearance())).set(cx);
        window.observe_window_appearance(move |window, cx| {
            build(Appearance::of_window(window.appearance())).set(cx)
        })
    }

    /// Makes `self` `window`'s theme, over the app's ([`Theme::set`]): widgets drawn in that window read it instead.
    /// For pages and apps whose windows each show a different look (the docs site's islands).
    pub fn set_for_window(mut self, window: gpui::WindowId, cx: &mut App) {
        self.resolve();
        cx.default_global::<WindowThemes>().0.insert(window, self);
        cx.refresh_windows();
    }

    /// Drops `window`'s own theme ([`Theme::set_for_window`]); it shows the app's again.
    pub fn clear_for_window(window: gpui::WindowId, cx: &mut App) {
        if let Some(themes) = cx.try_global::<WindowThemes>()
            && themes.0.contains_key(&window)
        {
            cx.global_mut::<WindowThemes>().0.remove(&window);
            cx.refresh_windows();
        }
    }

    /// The app's theme, or [`Error::NoTheme`] before [`Theme::set`].
    pub fn try_global(cx: &App) -> Result<&Theme, Error> {
        cx.try_global::<Theme>().ok_or(Error::NoTheme)
    }
}

/// How widgets read the theme while rendering: `cx.theme()`.
pub trait ActiveTheme {
    /// The app's theme. The app sets one with [`Theme::set`] before opening a window; like every GPUI global
    /// (`App::global`), reading it before then panics. Use [`Theme::try_global`] to check.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        let windows = self.try_global::<WindowThemes>().map(|themes| &themes.0);
        theme_for(self.updating_window(), windows, self.global::<Theme>())
    }
}

/// Windows with a theme of their own ([`Theme::set_for_window`]).
#[derive(Default)]
struct WindowThemes(std::collections::HashMap<gpui::WindowId, Theme>);

impl Global for WindowThemes {}

/// The theme a widget reads: the window it draws in has its own, else the app's.
fn theme_for<'a, T>(
    window: Option<gpui::WindowId>,
    windows: Option<&'a std::collections::HashMap<gpui::WindowId, T>>,
    app: &'a T,
) -> &'a T {
    window
        .and_then(|window| windows?.get(&window))
        .unwrap_or(app)
}

#[cfg(test)]
mod tests {
    use parallax_platform::{Target, behaviour::behaviour};

    use super::*;

    /// Lookup order: the drawing window's own theme, else the app's (also outside any window).
    #[test]
    fn window_theme_before_app_theme() {
        let (own, other) = (gpui::WindowId::from(1), gpui::WindowId::from(2));
        let windows = std::collections::HashMap::from([(own, "own")]);
        let rows = [
            (
                "window with its own theme",
                Some(own),
                Some(&windows),
                "own",
            ),
            ("window without one", Some(other), Some(&windows), "app"),
            ("outside any window", None, Some(&windows), "app"),
            ("no window themes at all", Some(own), None, "app"),
        ];
        for (name, window, windows, expected) in rows {
            assert_eq!(*theme_for(window, windows, &"app"), expected, "{name}");
        }
    }

    /// The touch-target minimum comes from each target's behaviour row, never from a default.
    #[test]
    fn neutral_reads_the_touch_target_from_the_behaviour_table() {
        let rows = [
            (Target::Android, 48.),
            (Target::Ios, 44.),
            (Target::MacOs, 36.),
            (Target::Linux, 48.),
        ];
        for (target, expected) in rows {
            let row = behaviour(Some(target)).expect("every target has a behaviour row");
            let theme = Theme::neutral(Appearance::Light, row);
            assert_eq!(
                theme.size.min_touch_target,
                gpui::px(expected),
                "{target:?}"
            );
        }
    }

    #[test]
    fn appearance_picks_the_palette_row() {
        let row = behaviour(Some(Target::Linux)).expect("linux row");
        let rows = [
            (Appearance::Light, ColorTokens::NEUTRAL_LIGHT),
            (Appearance::Dark, ColorTokens::NEUTRAL_DARK),
        ];
        for (appearance, colors) in rows {
            let theme = Theme::neutral(appearance, row);
            assert_eq!(theme.colors, colors, "{appearance:?}");
            assert_eq!(
                theme.material.surface.fill(),
                colors.surface,
                "{appearance:?}"
            );
        }
    }

    #[test]
    fn window_appearance_maps_to_light_or_dark() {
        let rows = [
            (WindowAppearance::Light, Appearance::Light),
            (WindowAppearance::VibrantLight, Appearance::Light),
            (WindowAppearance::Dark, Appearance::Dark),
            (WindowAppearance::VibrantDark, Appearance::Dark),
        ];
        for (window, appearance) in rows {
            assert_eq!(Appearance::of_window(window), appearance, "{window:?}");
        }
    }

    struct Empty;

    impl gpui::Render for Empty {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::Empty
        }
    }

    /// gpui-kit's `sync_system_appearance`: the theme matches the OS at once and after each switch, and stops
    /// following when the app drops the subscription.
    #[gpui::test]
    fn a_synced_theme_follows_the_os_appearance(cx: &mut gpui::TestAppContext) {
        let row = *behaviour(Some(Target::Linux)).expect("linux row");
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let sync = cx.update(|window, cx| {
            Theme::sync_system_appearance(window, cx, move |appearance| {
                Theme::neutral(appearance, &row)
            })
        });
        let appearance =
            |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| cx.theme().appearance);
        assert_eq!(appearance(cx), Appearance::Light, "the window starts light");

        // (OS switches to, theme appearance after)
        let rows = [
            (WindowAppearance::Dark, Appearance::Dark),
            (WindowAppearance::VibrantLight, Appearance::Light),
            (WindowAppearance::VibrantDark, Appearance::Dark),
        ];
        for (os, expected) in rows {
            cx.simulate_appearance_change(os);
            cx.run_until_parked();
            assert_eq!(appearance(cx), expected, "{os:?}");
        }

        drop(sync);
        cx.simulate_appearance_change(WindowAppearance::Light);
        cx.run_until_parked();
        assert_eq!(appearance(cx), Appearance::Dark, "dropped: the theme stays");
    }

    #[gpui::test]
    fn reading_before_set_is_an_error(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(Theme::try_global(cx).err(), Some(Error::NoTheme));
            let row = behaviour(Some(Target::Linux)).expect("linux row");
            Theme::neutral(Appearance::Dark, row).set(cx);
            assert_eq!(cx.theme().appearance, Appearance::Dark);
        });
    }
}
