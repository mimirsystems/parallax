#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_cover_the_viewport_with_a_margin_and_snap_to_bands() {
        let window = window_columns(&(px(0.)..px(800.)), px(8.), 70_000);
        assert_eq!(window, 0..256);
        let window = window_columns(&(px(80_000.)..px(80_800.)), px(8.), 70_000);
        assert!(window.start <= 10_000 - WINDOW_MARGIN_COLUMNS);
        assert!(window.end >= 10_100 + WINDOW_MARGIN_COLUMNS);
        assert_eq!(window.start % WINDOW_QUANTUM_COLUMNS, 0);
        assert_eq!(window.end % WINDOW_QUANTUM_COLUMNS, 0);
        // A short scroll inside the band keeps the same window.
        let nudged = window_columns(&(px(80_040.)..px(80_840.)), px(8.), 70_000);
        assert_eq!(window, nudged);
        // Clamped to the line.
        assert_eq!(window_columns(&(px(0.)..px(800.)), px(8.), 50), 0..50);
    }
}
