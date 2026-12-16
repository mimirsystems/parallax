#[cfg(test)]
mod tests {
    use super::*;

    /// One entry per display row: `Some(fold row)` for text, `None` for a
    /// spacer row — the projection built row by row, the slow obvious way.
    fn dense_projection(fold_row_count: usize, spacers: &[(usize, usize)]) -> Vec<Option<usize>> {
        let mut rows = Vec::new();
        for fold_row in 0..=fold_row_count {
            for &(before, count) in spacers {
                if before == fold_row {
                    rows.extend(std::iter::repeat_n(None, count));
                }
            }
            if fold_row < fold_row_count {
                rows.push(Some(fold_row));
            }
        }
        rows
    }

    /// Lines of one, three, one, two and one rows; line 3 hidden by a fold.
    fn lines() -> Vec<Option<Range<usize>>> {
        vec![
            Some(0..1),
            Some(1..4),
            Some(4..5),
            None,
            Some(5..7),
            Some(7..8),
        ]
    }

    fn map(spacers: &[Spacer]) -> SpacerMap {
        let lines = lines();
        let mut map = SpacerMap::default();
        map.rebuild(spacers, |line| lines.get(line).cloned().flatten());
        map
    }

    #[test]
    fn spacer_runs_match_the_dense_projection() {
        let spacers = [
            Spacer::above(0, 2),
            Spacer::below(1, 1),
            Spacer::above(2, 3),
            Spacer::below(3, 4),
            Spacer::below(5, 2),
            Spacer::below(6, 9),
            Spacer::above(4, 0),
        ];
        let map = map(&spacers);
        // Line 3 is hidden and line 6 does not exist; a spacer of no rows is none.
        let dense = dense_projection(8, &[(0, 2), (4, 1), (4, 3), (8, 2)]);
        assert_eq!(map.row_count(), 8);

        for (display_row, expected) in dense.iter().enumerate() {
            match (map.display_row(display_row), expected) {
                (DisplayRow::Text(fold_row), Some(expected)) => {
                    assert_eq!(fold_row, *expected, "display row {display_row}");
                    assert_eq!(map.fold_row_to_display_row(fold_row), display_row);
                }
                (DisplayRow::Spacer(_), None) => {}
                (shown, expected) => {
                    panic!("display row {display_row}: {shown:?}, expected {expected:?}")
                }
            }
        }
        assert_eq!(
            map.display_row(dense.len()),
            DisplayRow::Text(8),
            "past the end is past the last fold row"
        );
    }

    #[test]
    fn the_rows_below_a_line_come_before_the_rows_above_the_next() {
        let map = map(&[Spacer::above(2, 3), Spacer::below(1, 1)]);
        let runs: Vec<_> = map
            .runs_beside(0..6)
            .map(|(start, run)| (start, run.line))
            .collect();
        assert_eq!(runs, vec![(4, 1), (5, 2)]);
        assert_eq!(map.rows_beside(1), (0, 1));
        assert_eq!(map.rows_beside(2), (3, 0));
        assert_eq!(map.rows_beside(4), (0, 0));
    }

    #[test]
    fn a_line_with_spacers_on_both_sides_counts_both() {
        let background = gpui::red();
        let map = map(&[
            Spacer::below(4, 2).with_background(background),
            Spacer::above(4, 1),
        ]);
        assert_eq!(map.rows_beside(4), (1, 2));
        let runs: Vec<_> = map
            .runs_beside(4..5)
            .map(|(start, run)| (start, run.above, run.background))
            .collect();
        assert_eq!(runs, vec![(5, true, None), (8, false, Some(background))]);
        // The line's two rows stand between its spacers.
        assert_eq!(map.fold_row_to_display_row(5), 6);
        assert_eq!(map.fold_row_to_display_row(6), 7);
        assert_eq!(map.display_row(8), DisplayRow::Spacer(1));
        assert_eq!(map.display_row(10), DisplayRow::Text(7));
    }
}
