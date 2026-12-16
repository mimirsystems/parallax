#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::*;

    #[test]
    fn a_value_color_colors_only_the_row_added_last() {
        let tooltip = Tooltip::new(point(px(0.), px(0.)), gpui::size(px(100.), px(100.)))
            .value_color(gpui::red())
            .row(gpui::blue(), "Open", "1")
            .row(gpui::blue(), "Close", "2")
            .value_color(gpui::green());
        let colors: Vec<_> = tooltip.rows.iter().map(|row| row.value_color).collect();
        assert_eq!(colors, vec![None, Some(gpui::green())]);
    }

    #[test]
    fn a_plain_row_has_no_swatch_and_takes_a_value_color() {
        let tooltip = Tooltip::new(point(px(0.), px(0.)), gpui::size(px(100.), px(100.)))
            .row(gpui::blue(), "Call", "1")
            .plain_row("Total", "3")
            .value_color(gpui::red());
        let rows: Vec<_> = tooltip
            .rows
            .iter()
            .map(|row| (row.color, row.value_color))
            .collect();
        assert_eq!(
            rows,
            vec![(Some(gpui::blue()), None), (None, Some(gpui::red()))]
        );
    }

    #[test]
    fn plain_rows_keep_a_swatch_slot_only_beside_series_rows() {
        let tooltip = || Tooltip::new(point(px(0.), px(0.)), gpui::size(px(100.), px(100.)));
        let mixed = tooltip()
            .row(gpui::blue(), "Call", "1")
            .plain_row("Total", "3");
        let plain = tooltip().plain_row("Total", "3").plain_row("Ratio", "0.5");
        assert!(has_swatches(&mixed.rows));
        assert!(!has_swatches(&plain.rows));
    }
}
