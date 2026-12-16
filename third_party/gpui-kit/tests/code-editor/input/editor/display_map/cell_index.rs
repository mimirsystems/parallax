#[cfg(test)]
mod tests {
    use super::*;

    fn monospace_starts(advance: f32) -> impl FnMut(&str) -> Vec<Pixels> {
        move |text: &str| {
            let count = text.chars().count();
            (0..=count).map(|ix| px(advance * ix as f32)).collect()
        }
    }

    #[test]
    fn detects_a_monospace_font_and_rejects_proportional_ones() {
        assert!(CellWidths::detect(monospace_starts(7.5)).is_some());
        let proportional = |text: &str| {
            let mut x = px(0.);
            let mut starts = vec![x];
            for c in text.chars() {
                x += if c == 'W' { px(11.) } else { px(6.) };
                starts.push(x);
            }
            starts
        };
        assert!(CellWidths::detect(proportional).is_none());
    }

    #[test]
    fn verifies_non_ascii_cells_once_and_rejects_wide_or_combining_characters() {
        let mut starts = monospace_starts(8.);
        let mut cells = CellWidths::detect(&mut starts).unwrap();
        let calls = std::cell::Cell::new(0);
        let mut counting = |text: &str| {
            calls.set(calls.get() + 1);
            starts(text)
        };
        assert!(cells.is_cell('č', &mut counting));
        assert!(cells.is_cell('č', &mut counting));
        assert_eq!(calls.get(), 1, "a verified character is cached");
        assert!(!cells.is_cell('\t', &mut counting));
        assert!(!cells.is_cell('\u{0301}', &mut counting), "combining mark");
        assert!(!cells.is_cell('漢', &mut counting), "wide script");
        assert!(!cells.is_cell('\u{00AD}', &mut counting), "soft hyphen");

        let mut fallback = |text: &str| {
            // A glyph from a fallback font that is wider than a cell.
            let count = text.chars().count();
            (0..=count).map(|ix| px(12. * ix as f32)).collect()
        };
        assert!(!cells.is_cell('Ω', &mut fallback));
    }

    #[test]
    fn shaped_windows_must_sit_on_the_cell_grid() {
        let on_grid = |text: &str| {
            text.char_indices()
                .enumerate()
                .map(|(column, (byte, _))| (byte, px(8. * column as f32)))
                .collect::<Vec<_>>()
        };
        let text = "SELECT čaj FROM t";
        let columns = text.chars().count() as f32;
        assert!(glyphs_on_grid(
            text,
            px(8.),
            on_grid(text),
            px(8. * columns)
        ));

        // A bold face one tenth of a pixel wider drifts off the grid.
        let wider: Vec<_> = text
            .char_indices()
            .enumerate()
            .map(|(column, (byte, _))| (byte, px(8.1 * column as f32)))
            .collect();
        assert!(!glyphs_on_grid(text, px(8.), wider, px(8.1 * columns)));
        // Right glyph positions but a different total width.
        assert!(!glyphs_on_grid(
            text,
            px(8.),
            on_grid(text),
            px(8. * columns + 2.)
        ));
        // Glyphs out of byte order, or inside a multi-byte character.
        let mut reversed = on_grid(text);
        reversed.swap(0, 1);
        assert!(!glyphs_on_grid(text, px(8.), reversed, px(8. * columns)));
        assert!(!glyphs_on_grid("č", px(8.), [(1, px(0.))], px(8.)));
    }

    #[test]
    fn ascii_lines_map_columns_to_bytes_directly() {
        let index = CellIndex::build("abc def".into(), px(10.), |_| true).unwrap();
        assert_eq!(index.columns(), 7);
        assert_eq!(index.width(), px(70.));
        assert_eq!(index.x_for_byte(3), px(30.));
        assert_eq!(index.byte_for_column(4), 4);
        assert_eq!(index.closest_byte_for_x(px(44.)), 4);
        assert_eq!(index.closest_byte_for_x(px(46.)), 5);
        assert_eq!(index.closest_byte_for_x(px(1000.)), 7);
        assert!(CellIndex::build("a\tb".into(), px(10.), |_| true).is_none());
    }

    #[test]
    fn non_ascii_lines_round_trip_through_checkpoints() {
        let text: String = "žluťoučký kůň úpěl ďábelské ódy "
            .chars()
            .cycle()
            .take(1000)
            .collect();
        let index = CellIndex::build(text.clone().into(), px(8.), |_| true).unwrap();
        assert_eq!(index.columns(), 1000);
        for (column, (byte, _)) in text.char_indices().enumerate() {
            assert_eq!(index.byte_for_column(column), byte);
            assert_eq!(index.column_for_byte(byte), column);
            assert_eq!(index.x_for_byte(byte), px(8. * column as f32));
        }
        assert_eq!(index.byte_for_column(1000), text.len());
        assert_eq!(index.column_for_byte(text.len()), 1000);
        assert!(CellIndex::build("a\u{0301}".into(), px(8.), |c| c != '\u{0301}').is_none());
    }
}
