#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::{Position, Range as LspRange};

    #[test]
    fn test_document_colors_from_response_enforces_limit() {
        let color = ColorInformation {
            range: lsp_types::Range::new(
                lsp_types::Position::new(0, 0),
                lsp_types::Position::new(0, 1),
            ),
            color: lsp_types::Color {
                red: 1.,
                green: 0.,
                blue: 0.,
                alpha: 1.,
            },
        };
        let colors = vec![color; MAX_DOCUMENT_COLORS + 1];

        assert_eq!(
            document_colors_from_response(&colors[..MAX_DOCUMENT_COLORS])
                .unwrap()
                .len(),
            MAX_DOCUMENT_COLORS
        );
        assert!(document_colors_from_response(&colors).is_none());
    }

    #[test]
    fn test_document_colors_for_range_ignores_empty_and_inverted_ranges() {
        let text = Rope::from_str("01234567890123456789");
        let mut lsp = Lsp::default();
        lsp.document_colors.extend([
            (
                LspRange::new(Position::new(0, 10), Position::new(0, 5)),
                gpui::red(),
            ),
            (
                LspRange::new(Position::new(0, 10), Position::new(0, 10)),
                gpui::green(),
            ),
            (
                LspRange::new(Position::new(0, 5), Position::new(0, 10)),
                gpui::blue(),
            ),
        ]);

        assert_eq!(
            lsp.document_colors_for_range(&text, &(0..0)),
            vec![(5..10, gpui::blue())]
        );
    }
}
