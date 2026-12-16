#[cfg(test)]
mod tests {
    use super::{RowGuides, row_guides};

    fn counts(
        rows: &[Option<usize>],
        above: Option<usize>,
        below: Option<usize>,
        width: usize,
    ) -> Vec<usize> {
        row_guides(rows, above, below, width, None)
            .iter()
            .map(|g| g.count)
            .collect()
    }

    fn active(guides: &[RowGuides]) -> Vec<Option<usize>> {
        guides.iter().map(|g| g.active).collect()
    }

    #[test]
    fn one_guide_per_indentation_level() {
        let rows = [Some(0), Some(4), Some(8), Some(4), Some(0)];
        assert_eq!(counts(&rows, None, None, 4), vec![0, 1, 2, 1, 0]);
    }

    #[test]
    fn follows_the_tab_size() {
        let rows = [Some(0), Some(2), Some(4), Some(6)];
        assert_eq!(counts(&rows, None, None, 2), vec![0, 1, 2, 3]);
        assert_eq!(counts(&rows, None, None, 4), vec![0, 1, 1, 2]);
    }

    #[test]
    fn blank_lines_inside_a_block_keep_their_guides() {
        let rows = [Some(0), Some(8), None, None, Some(8), Some(0)];
        assert_eq!(counts(&rows, None, None, 4), vec![0, 2, 2, 2, 2, 0]);
    }

    #[test]
    fn blank_lines_at_a_block_end_stay_one_level_inside() {
        let rows = [Some(4), Some(8), None, Some(4)];
        assert_eq!(counts(&rows, None, None, 4), vec![1, 2, 2, 1]);
        let rows = [Some(0), Some(12), None, Some(0)];
        assert_eq!(counts(&rows, None, None, 4), vec![0, 3, 1, 0]);
    }

    #[test]
    fn blank_line_after_an_opener_keeps_the_guide() {
        // class X {
        //
        //     fn a() {}
        // }
        let rows = [Some(0), None, Some(4), Some(0)];
        assert_eq!(counts(&rows, None, None, 4), vec![0, 1, 1, 0]);
    }

    #[test]
    fn blank_line_before_a_closer_keeps_the_guide() {
        let rows = [Some(0), Some(4), None, Some(0)];
        assert_eq!(counts(&rows, None, None, 4), vec![0, 1, 1, 0]);
    }

    #[test]
    fn blank_rows_at_the_viewport_edges_use_the_context() {
        let rows = [None, Some(8), None];
        assert_eq!(counts(&rows, Some(8), Some(4), 4), vec![2, 2, 2]);
        assert_eq!(counts(&rows, Some(8), Some(0), 4), vec![2, 2, 1]);
        assert_eq!(counts(&rows, None, None, 4), vec![1, 2, 1]);
    }

    #[test]
    fn zero_width_draws_nothing() {
        let rows = [Some(4), Some(8)];
        assert_eq!(counts(&rows, None, None, 0), vec![0, 0]);
    }

    #[test]
    fn no_cursor_highlights_nothing() {
        let rows = [Some(0), Some(4), Some(8), Some(4), Some(0)];
        assert_eq!(
            active(&row_guides(&rows, None, None, 4, None)),
            vec![None; 5]
        );
    }

    #[test]
    fn cursor_inside_a_block_highlights_its_innermost_guide() {
        // fn a() {
        //     if x {
        //         y      <- cursor
        //
        //         z
        //     }
        // }
        let rows = [Some(0), Some(4), Some(8), None, Some(8), Some(4), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(2));
        assert_eq!(
            active(&guides),
            vec![None, None, Some(1), Some(1), Some(1), None, None]
        );
    }

    #[test]
    fn cursor_on_a_block_opener_highlights_the_block_below() {
        let rows = [Some(0), Some(4), Some(8), Some(4), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(0));
        assert_eq!(active(&guides), vec![None, Some(0), Some(0), Some(0), None]);
    }

    #[test]
    fn cursor_on_a_block_closer_highlights_the_block_above() {
        let rows = [Some(0), Some(4), Some(8), Some(4), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(4));
        assert_eq!(active(&guides), vec![None, Some(0), Some(0), Some(0), None]);
    }

    #[test]
    fn cursor_on_a_blank_line_highlights_its_block() {
        let rows = [Some(0), Some(4), None, Some(4), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(2));
        assert_eq!(active(&guides), vec![None, Some(0), Some(0), Some(0), None]);
    }

    #[test]
    fn blank_lines_next_to_an_opener_or_closer_keep_the_highlight() {
        let rows = [Some(0), None, Some(4), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(0));
        assert_eq!(active(&guides), vec![None, Some(0), Some(0), None]);
        let rows = [Some(0), Some(4), None, Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(3));
        assert_eq!(active(&guides), vec![None, Some(0), Some(0), None]);
    }

    #[test]
    fn cursor_at_the_top_level_highlights_nothing() {
        let rows = [Some(0), Some(0)];
        let guides = row_guides(&rows, None, None, 4, Some(1));
        assert_eq!(active(&guides), vec![None, None]);
    }

    #[test]
    fn an_active_block_reaching_past_the_viewport_stays_on_visible_rows() {
        let rows = [Some(4), Some(4)];
        let guides = row_guides(&rows, Some(4), Some(4), 4, Some(1));
        assert_eq!(active(&guides), vec![Some(0), Some(0)]);
    }
}
