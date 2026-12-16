#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{StyleRefinement, Styled as _, px};

    use crate::Theme;

    /// The component highlighter is the only place that still knows about
    /// `LanguageRegistry` and `HighlightTheme`, so these two cases follow it
    /// here from the code block it used to live in.
    /// A Markdown code fence in a language tree-sitter is not built with —
    /// TOML here — is highlighted by syntect in a build that chose it.
    #[cfg(all(feature = "syntect", not(feature = "tree-sitter")))]
    #[test]
    fn syntect_highlights_a_code_fence() {
        use gpui_base::text::CodeBlock;

        use crate::highlighter::HighlightTheme;

        let code = "[package]\nname = \"demo\"\n";
        let highlighter = super::component_code_block_highlighter(HighlightTheme::default_light());
        let styles = highlighter(&CodeBlock::from_code(code, Some("toml")));
        let string = code.find("\"demo\"").unwrap();
        assert!(
            styles
                .iter()
                .any(|(range, style)| range.contains(&string) && style.color.is_some()),
            "the string must be colored: {styles:?}"
        );
        assert_eq!(
            styles.last().map(|(range, _)| range.end),
            Some(code.len()),
            "the runs cover the whole block"
        );
        assert!(highlighter(&CodeBlock::from_code(code, Some("no-such-language"))).is_empty());
    }

    #[cfg(feature = "tree-sitter")]
    mod code_block_highlighter {
        use std::ops::Range;

        use gpui::{HighlightStyle, Hsla, SharedString};
        use gpui_base::text::CodeBlock;

        use crate::highlighter::{HighlightTheme, LanguageConfig, LanguageRegistry};

        fn register_json(lang: &SharedString) {
            LanguageRegistry::singleton().register(
                lang.as_ref(),
                &LanguageConfig::new(
                    lang.clone(),
                    tree_sitter_json::LANGUAGE.into(),
                    vec![],
                    "(number) @number",
                    "",
                    "",
                ),
            );
        }

        fn color_at(
            styles: &[(Range<usize>, HighlightStyle)],
            range: Range<usize>,
        ) -> Option<Hsla> {
            styles
                .iter()
                .find(|(span, _)| span.start <= range.start && span.end >= range.end)
                .and_then(|(_, style)| style.color)
        }

        #[test]
        fn registering_a_language_refreshes_the_cached_highlighter() {
            let lang = SharedString::from("json-cache-test");
            let code = SharedString::from(r#"{"value": 42}"#);
            let number = code.find("42").unwrap()..code.find("42").unwrap() + 2;
            let highlighter =
                super::super::component_code_block_highlighter(HighlightTheme::default_light());

            // The first call caches a plain-text highlighter for the unknown
            // language; the cache must not outlive the registration.
            let block = CodeBlock::from_code(code.clone(), Some(lang.clone()));
            assert_eq!(color_at(&highlighter(&block), number.clone()), None);

            register_json(&lang);

            let block = CodeBlock::from_code(code, Some(lang));
            assert!(
                color_at(&highlighter(&block), number).is_some(),
                "a newly registered language must reach the cached highlighter"
            );
        }

        #[test]
        fn styles_follow_the_highlight_theme_they_were_built_with() {
            let lang = SharedString::from("json-theme-test");
            register_json(&lang);
            let code = SharedString::from(r#"{"value": 42}"#);
            let number = code.find("42").unwrap()..code.find("42").unwrap() + 2;

            let light = HighlightTheme::default_light();
            let dark = HighlightTheme::default_dark();
            let light_number = light.style("number").and_then(|style| style.color);
            let dark_number = dark.style("number").and_then(|style| style.color);
            assert_ne!(
                light_number, dark_number,
                "the default themes must use different number colors"
            );

            let block = CodeBlock::from_code(code, Some(lang));
            let light_styles = super::super::component_code_block_highlighter(light)(&block);
            let dark_styles = super::super::component_code_block_highlighter(dark)(&block);

            assert_eq!(color_at(&light_styles, number.clone()), light_number);
            assert_eq!(
                color_at(&dark_styles, number),
                dark_number,
                "a theme change must not reuse syntax styles from the previous theme"
            );
        }

        #[test]
        fn shared_highlighter_is_reused_for_the_same_theme() {
            // An explicit generation, so registrations by tests running in
            // parallel cannot drop the entries between calls.
            const GENERATION: u64 = u64::MAX;
            let light = HighlightTheme::default_light();
            let dark = HighlightTheme::default_dark();

            let first = super::super::shared_code_block_highlighter_at(&light, GENERATION);
            let again = super::super::shared_code_block_highlighter_at(&light, GENERATION);
            let other = super::super::shared_code_block_highlighter_at(&dark, GENERATION);

            // Code blocks keep their highlights only while the highlighter is
            // the same `Arc`.
            assert!(std::sync::Arc::ptr_eq(&first, &again));
            assert!(!std::sync::Arc::ptr_eq(&first, &other));
        }

        #[test]
        fn registering_a_language_replaces_the_shared_highlighter() {
            let light = HighlightTheme::default_light();

            let before = super::super::shared_code_block_highlighter_at(&light, u64::MAX - 1);
            let after = super::super::shared_code_block_highlighter_at(&light, u64::MAX - 2);

            // A new `Arc` makes code blocks painted before the registration
            // highlight again.
            assert!(!std::sync::Arc::ptr_eq(&before, &after));
        }
    }

    #[test]
    fn component_theme_adapter_maps_text_colors_without_highlighting() {
        let theme = Theme::default();
        let style = super::base_text_view_style(&theme);

        assert_eq!(style.foreground(), theme.foreground);
        assert_eq!(style.muted_foreground(), theme.muted_foreground);
        assert_eq!(style.link(), theme.link);
        assert_eq!(style.selection(), theme.selection);
        assert_eq!(style.inline_code().background_color, Some(theme.accent));
        assert_eq!(style.table_row_hover(), Some(theme.table_hover));
        let radius = theme.semantic_tokens().radius.md;
        assert_eq!(style.table().corner_radii.top_left, Some(radius.into()));
        assert_eq!(style.table().corner_radii.top_right, Some(radius.into()));
        assert_eq!(style.table().corner_radii.bottom_left, Some(radius.into()));
        assert_eq!(style.table().corner_radii.bottom_right, Some(radius.into()));
    }

    #[test]
    fn component_text_view_table_respects_square_base_radius_token() {
        let mut theme = Theme::default();
        theme.radius = gpui::px(0.);

        let style = super::base_text_view_style(&theme);
        let square = Some(gpui::px(0.).into());
        assert_eq!(style.table().corner_radii.top_left, square);
        assert_eq!(style.table().corner_radii.top_right, square);
        assert_eq!(style.table().corner_radii.bottom_left, square);
        assert_eq!(style.table().corner_radii.bottom_right, square);
    }

    #[cfg(feature = "tree-sitter")]
    #[gpui::test]
    fn component_initialization_installs_default_code_highlighting(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);

        cx.update(|cx| {
            assert!(gpui_base::TextViewDefaults::global(cx).has_code_block_highlighter());
        });
    }

    #[test]
    fn test_text_view_builder() {
        let mut style = super::TextViewStyle::default();
        style.highlight_theme = crate::highlighter::HighlightTheme::default_dark();

        let _: super::TextView = super::markdown("# compatible")
            .style(style)
            .selectable(true)
            .scrollable(true)
            .image_source(|uri| gpui::ImageSource::from(std::path::PathBuf::from(uri.as_ref())))
            .on_task_toggle(|_event, _, _| {});
    }

    #[test]
    fn legacy_text_view_keeps_element_associated_types() {
        fn assert_element_types<T>()
        where
            T: gpui::Element<
                    RequestLayoutState = super::TextViewLayoutState,
                    PrepaintState = super::TextViewPrepaintState,
                >,
        {
        }

        assert_element_types::<super::TextView>();
    }

    #[test]
    fn legacy_default_style_keeps_active_component_theme_colors() {
        let mut theme = Theme::default();
        theme.foreground = gpui::rgb(0xf4f4f5).into();
        theme.link = gpui::rgb(0x38bdf8).into();
        theme.selection = gpui::rgba(0x2563eb66).into();

        let style = super::compat::resolve_component_style(&theme, super::TextViewStyle::default());

        assert_eq!(style.foreground(), theme.foreground);
        assert_eq!(style.link(), theme.link);
        assert_eq!(style.selection(), theme.selection);
    }

    #[test]
    fn legacy_table_refinement_keeps_component_radius() {
        let theme = Theme::default();
        let mut table = gpui::StyleRefinement::default();
        table.overflow.x = Some(gpui::Overflow::Scroll);

        let style = super::compat::resolve_component_style(
            &theme,
            super::TextViewStyle::default().table(table),
        );

        let radius = Some(theme.semantic_tokens().radius.md.into());
        assert_eq!(style.table().corner_radii.top_left, radius);
        assert_eq!(style.table().corner_radii.top_right, radius);
        assert_eq!(style.table().corner_radii.bottom_left, radius);
        assert_eq!(style.table().corner_radii.bottom_right, radius);
        assert_eq!(style.table().overflow.x, Some(gpui::Overflow::Scroll));
    }

    #[test]
    fn legacy_partial_styles_refine_component_theme_defaults() {
        let theme = Theme::default();
        let mut table_head = gpui::StyleRefinement::default();
        table_head.text.font_weight = Some(gpui::FontWeight::BOLD);
        let inline_code = gpui::HighlightStyle {
            font_style: Some(gpui::FontStyle::Italic),
            ..Default::default()
        };

        let style = super::compat::resolve_component_style(
            &theme,
            super::TextViewStyle::default()
                .table_head(table_head)
                .inline_code(inline_code),
        );

        assert_eq!(style.table_head().background, Some(theme.table_head.into()));
        assert_eq!(
            style.table_head().text.color,
            Some(theme.table_head_foreground)
        );
        assert_eq!(
            style.table_head().text.font_weight,
            Some(gpui::FontWeight::BOLD)
        );
        assert_eq!(style.inline_code().background_color, Some(theme.accent));
        assert_eq!(
            style.inline_code().font_style,
            Some(gpui::FontStyle::Italic)
        );
    }

    #[test]
    fn legacy_heading_configuration_maps_to_base_heading_refinements() {
        let theme = Theme::default();
        let mut legacy = super::TextViewStyle::default();
        legacy.heading_base_font_size = px(10.);
        legacy.heading_font_size = Some(Arc::new(|level, base| base * level as f32));

        let style = super::compat::resolve_component_style(&theme, legacy);

        assert_eq!(
            style.heading(2),
            StyleRefinement::default().text_size(px(20.))
        );
    }
}
