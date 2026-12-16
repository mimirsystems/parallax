#[cfg(test)]
mod tests {
    use gpui::{Styled as _, px};

    use super::*;

    #[test]
    fn a_hovered_link_keeps_the_link_color_until_given_its_own() {
        let style = TextViewStyle::default().with_link(gpui::blue());
        assert_eq!(style.link_hover(), gpui::blue());

        let style = style.with_link_hover(gpui::red());
        assert_eq!(style.link_hover(), gpui::red());
        assert!(style != TextViewStyle::default().with_link(gpui::blue()));

        // On an inverted surface links take the surface text color, and a
        // hovered link stays with it.
        let colors = ColorTokens::light();
        let inverted = style.on_text_color(colors.primary_foreground);
        assert_eq!(inverted.link_hover(), inverted.link());
    }

    #[test]
    fn selection_layout_fingerprint_covers_callback_table_and_theme_fields() {
        let base = TextViewStyle::default();
        let heading = base
            .clone()
            .with_heading(|_| StyleRefinement::default().text_size(px(14.)));
        assert!(
            heading
                == base
                    .clone()
                    .with_heading(|_| StyleRefinement::default().text_size(px(14.)))
        );
        assert!(
            heading
                != base
                    .clone()
                    .with_heading(|_| StyleRefinement::default().text_size(px(28.)))
        );

        let mut table = StyleRefinement::default();
        table.text.white_space = Some(gpui::WhiteSpace::Nowrap);
        assert!(base != base.clone().with_table_cell(table));
        assert!(base != base.clone().with_table_row_hover(gpui::red()));

        assert!(base != base.clone().with_dark(true));
        assert!(
            base != base
                .clone()
                .with_inline_code_style(StyleRefinement::default().border_color(gpui::red()))
        );
        assert!(
            base != base
                .clone()
                .with_list_style(StyleRefinement::default().text_color(gpui::red()))
        );
        assert!(
            base != base
                .clone()
                .with_blockquote_style(StyleRefinement::default().border_color(gpui::red()))
        );
    }

    #[test]
    fn heading_equality_skips_shared_callbacks_and_compares_distinct_ones() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_for_heading = calls.clone();
        let style = TextViewStyle::default().with_heading(move |_| {
            calls_for_heading.fetch_add(1, Ordering::Relaxed);
            StyleRefinement::default().text_size(px(14.))
        });

        assert!(style == style.clone());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert!(style != style.clone().with_paragraph_gap(rems(1.)));
        assert!(style != style.clone().with_dark(!style.is_dark()));
        assert_eq!(calls.load(Ordering::Relaxed), 0);

        let equal = style
            .clone()
            .with_heading(|_| StyleRefinement::default().text_size(px(14.)));
        assert!(style == equal);
        assert_eq!(calls.load(Ordering::Relaxed), 6);

        calls.store(0, Ordering::Relaxed);
        let different = style.clone().with_heading(|level| {
            StyleRefinement::default().text_size(px(if level == 6 { 28. } else { 14. }))
        });
        assert!(style != different);
        assert_eq!(calls.load(Ordering::Relaxed), 6);
    }

    #[test]
    fn default_style_is_readable_without_an_application_theme() {
        let style = TextViewStyle::default();

        assert_eq!(style.foreground().a, 1.0);
        assert_eq!(style.link().a, 1.0);
        assert!(style.selection().a > 0.0);
        assert!(style.inline_code().background_color.is_some());
        assert!(style.code_background().a > 0.0);
        assert!(style.border().a > 0.0);
        assert_eq!(style.table_row_hover(), None);
        assert_eq!(style.code_block().corner_radii.top_left, None);
        assert_eq!(style.code_block().corner_radii.top_right, None);
        assert_eq!(style.code_block().corner_radii.bottom_left, None);
        assert_eq!(style.code_block().corner_radii.bottom_right, None);
    }

    #[test]
    fn heading_refinement_defaults_empty_and_resolves_by_level() {
        let base = TextViewStyle::default();
        assert_eq!(base.heading(1), StyleRefinement::default());

        let style = base.clone().with_heading(|level| match level {
            1 => StyleRefinement::default().pt(rems(1.)).pb(rems(0.5)),
            _ => StyleRefinement::default().pb(rems(0.25)),
        });

        assert_eq!(
            style.heading(1),
            StyleRefinement::default().pt(rems(1.)).pb(rems(0.5))
        );
        assert_eq!(style.heading(2), StyleRefinement::default().pb(rems(0.25)));
        assert!(style != base);
    }

    #[test]
    fn inline_code_falls_back_to_the_code_background() {
        let style = TextViewStyle::default()
            .with_code_background(gpui::rgb(0x123456).into())
            .with_inline_code(HighlightStyle::default());

        assert_eq!(
            style.inline_code_highlight().background_color,
            Some(gpui::rgb(0x123456).into())
        );
    }

    #[test]
    fn inline_code_refinements_remain_explicit_on_an_inverted_surface() {
        let colors = ColorTokens::light();
        let plain = TextViewStyle::from_colors(&colors, false);
        assert_eq!(plain.inline_code_style(), &StyleRefinement::default());
        for size in [f32::NAN, f32::INFINITY, 0., -1.] {
            assert!(
                plain
                    .clone()
                    .with_inline_code_style(StyleRefinement::default().text_size(px(size)))
                    .inline_code_style()
                    .text
                    .font_size
                    .is_none()
            );
        }
        let refinement = StyleRefinement::default()
            .text_size(gpui::rems(1.))
            .bg(gpui::red())
            .border_1()
            .border_color(gpui::blue());
        let style = plain.with_inline_code_style(refinement.clone());
        assert_eq!(style.inline_code_style(), &refinement);
        assert_eq!(
            style
                .on_text_color(colors.primary_foreground)
                .inline_code_style(),
            &refinement
        );
    }

    #[test]
    fn list_and_blockquote_refinements_remain_explicit_on_an_inverted_surface() {
        let colors = ColorTokens::light();
        let plain = TextViewStyle::from_colors(&colors, false);
        assert_eq!(plain.list_style(), &StyleRefinement::default());
        assert_eq!(plain.blockquote_style(), &StyleRefinement::default());

        let marker = StyleRefinement::default()
            .text_color(gpui::red())
            .font_weight(gpui::FontWeight::BOLD);
        let quote = StyleRefinement::default()
            .border_l_4()
            .border_color(gpui::blue())
            .bg(gpui::green());
        let style = plain
            .with_list_style(marker.clone())
            .with_blockquote_style(quote.clone());
        assert_eq!(style.list_style(), &marker);
        assert_eq!(style.blockquote_style(), &quote);

        let inverted = style.on_text_color(colors.primary_foreground);
        assert_eq!(inverted.list_style(), &marker);
        assert_eq!(inverted.blockquote_style(), &quote);
    }

    #[test]
    fn text_color_of_a_matching_surface_only_replaces_the_body_text() {
        let style = TextViewStyle::from_colors(&ColorTokens::light(), false)
            .with_table_row_hover(ColorTokens::light().muted);
        let destructive = ColorTokens::light().destructive;

        let adapted = style.on_text_color(destructive);
        assert_eq!(adapted.foreground(), destructive);
        assert_eq!(adapted.link(), style.link());
        assert_eq!(adapted.muted_foreground(), style.muted_foreground());
        assert_eq!(adapted.code_background(), style.code_background());
        assert_eq!(adapted.table_background(), None);
        assert_eq!(adapted.table_row_hover(), style.table_row_hover());
        assert!(!adapted.is_dark());
    }

    #[test]
    fn text_color_of_an_inverted_surface_derives_every_color_from_it() {
        for (colors, is_dark) in [(ColorTokens::light(), false), (ColorTokens::dark(), true)] {
            let style = TextViewStyle::from_colors(&colors, is_dark);
            let text = colors.primary_foreground;
            // Rows without a hover highlight stay without one.
            assert_eq!(style.on_text_color(text).table_row_hover(), None);

            let style = style.with_table_row_hover(colors.muted);
            let adapted = style.on_text_color(text);
            assert_eq!(adapted.foreground(), text);
            assert_eq!(adapted.link(), text);
            assert_eq!(adapted.muted_foreground(), text.opacity(0.7));
            assert_eq!(adapted.code_background(), text.opacity(0.12));
            assert_eq!(
                adapted.inline_code_highlight().background_color,
                Some(text.opacity(0.12))
            );
            assert_eq!(adapted.border(), text.opacity(0.2));
            assert_eq!(adapted.selection(), text.opacity(0.25));
            assert_eq!(adapted.table_background(), Some(gpui::transparent_black()));
            assert_eq!(adapted.table_row_hover(), Some(text.opacity(0.08)));
            assert_eq!(adapted.table_head().text.color, Some(text));
            assert_eq!(adapted.is_dark(), !is_dark);
        }
    }

    #[test]
    fn from_theme_maps_base_semantic_tokens() {
        let mut theme = crate::Theme::default();
        theme.tokens.colors.foreground = gpui::rgb(0x112233).into();
        theme.tokens.colors.muted_foreground = gpui::rgb(0x445566).into();
        theme.tokens.colors.primary = gpui::rgb(0x3366ff).into();
        theme.tokens.colors.accent = gpui::rgb(0xddeeff).into();
        theme.tokens.colors.border = gpui::rgb(0x778899).into();
        theme.tokens.colors.selection = gpui::rgb(0x55a0fc).into();

        let style = TextViewStyle::from_theme(&theme);
        assert_eq!(style.foreground(), theme.tokens.colors.foreground);
        assert_eq!(style.link(), theme.tokens.colors.primary);
        assert_eq!(style.selection(), theme.tokens.colors.selection);
        assert_eq!(style.code_background(), theme.tokens.colors.accent);
        assert_eq!(style.border(), theme.tokens.colors.border);
    }
}
