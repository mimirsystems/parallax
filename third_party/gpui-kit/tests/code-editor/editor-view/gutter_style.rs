#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Styled as _, div, px, rems, rgb};

    #[test]
    fn test_gutter_style_builder_and_partial_overrides() {
        let normal = rgb(0x808080).into();
        let active = rgb(0xeeeeee).into();
        let mut style = GutterStyle::default()
            .with_gap(px(12.))
            .with_line_number_color(normal)
            .with_active_line_number_color(active)
            .with_line_number_font_family("Number Font")
            .with_line_number_font_size(px(12.));
        let defaults = style.clone();

        style.apply_overrides(GutterStyle::default());
        assert_eq!(style, defaults);

        // Zero spacing and transparent ink are explicit values, so treating
        // either as an unset sentinel would lose an application's override.
        style.apply_overrides(
            GutterStyle::default()
                .with_gap(px(0.))
                .with_line_number_color(Hsla::transparent_black())
                .with_line_number_font_size(px(10.)),
        );
        assert_eq!(style.gap(), Some(px(0.).into()));
        assert_eq!(style.line_number_color(), Some(Hsla::transparent_black()));
        assert_eq!(style.active_line_number_color(), Some(active));
        assert_eq!(
            style.line_number_font_family().unwrap().as_ref(),
            "Number Font"
        );
        assert_eq!(style.line_number_font_size(), Some(px(10.).into()));

        style.apply_overrides(GutterStyle::default().with_active_line_number_color(normal));
        assert_eq!(style.active_line_number_color(), Some(normal));
        assert_eq!(style.line_number_color(), Some(Hsla::transparent_black()));
    }

    #[test]
    fn gutter_typography_inherits_unspecified_properties_without_changing_the_body() {
        let mut body = TextStyle::default();
        body.font_family = "Body Font".into();
        body.font_size = px(16.).into();
        let original = body.clone();

        assert_eq!(GutterStyle::default().resolve_text_style(&body), original);
        assert_eq!(GutterStyle::default().resolve_gap(px(16.)), px(6.));

        let family_only = GutterStyle::default()
            .with_line_number_font_family("Number Font")
            .resolve_text_style(&body);
        assert_eq!(family_only.font_family.as_ref(), "Number Font");
        assert_eq!(family_only.font_size, body.font_size);
        assert_eq!(family_only.line_height, body.line_height);

        let size_only = GutterStyle::default()
            .with_line_number_font_size(px(12.))
            .resolve_text_style(&body);
        assert_eq!(size_only.font_family, body.font_family);
        assert_eq!(size_only.font_size.to_pixels(px(16.)), px(12.));
        assert_eq!(size_only.line_height, body.line_height);
        assert_eq!(body, original);
    }

    #[test]
    fn gutter_dimensions_follow_zoom_without_changing_configured_values() {
        let style = GutterStyle::default()
            .with_gap(rems(0.75))
            .with_line_number_font_size(rems(0.75));
        let fixed_style = GutterStyle::default()
            .with_gap(px(12.))
            .with_line_number_font_size(px(12.));
        let mut body = TextStyle::default();
        body.font_size = rems(1.).into();
        let resolved = style.resolve_text_style(&body);
        let reference_gap = div().gap_3().style().gap.width.unwrap();

        for (rem_size, expected_size) in [(12., 9.), (16., 12.), (24., 18.), (32., 24.), (16., 12.)]
        {
            assert_eq!(style.resolve_gap(px(rem_size)), px(expected_size));
            assert_eq!(fixed_style.resolve_gap(px(rem_size)), px(12.));
            assert_eq!(
                fixed_style
                    .resolve_text_style(&body)
                    .font_size
                    .to_pixels(px(rem_size)),
                px(12.)
            );
            assert_eq!(
                style.resolve_gap(px(rem_size)),
                reference_gap.to_pixels(px(0.).into(), px(rem_size))
            );
            assert_eq!(
                resolved.font_size.to_pixels(px(rem_size)),
                px(expected_size)
            );
            assert_eq!(GutterStyle::default().resolve_gap(px(rem_size)), px(6.));
            assert_eq!(
                style.clone().with_gap(px(0.)).resolve_gap(px(rem_size)),
                px(0.)
            );
            assert_eq!(GutterStyle::default().resolve_text_style(&body), body);
        }
        assert_eq!(style.gap(), Some(rems(0.75).into()));
        assert_eq!(style.line_number_font_size(), Some(rems(0.75).into()));
    }
}
