#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scale_ordinal() {
        let scale = ScaleOrdinal::new(vec!["a", "b", "c", "d", "e"], vec![10, 20, 30]);

        assert_eq!(scale.map(&"a"), Some(10));
        assert_eq!(scale.map(&"b"), Some(20));
        assert_eq!(scale.map(&"c"), Some(30));
        assert_eq!(scale.map(&"d"), Some(10));
        assert_eq!(scale.map(&"e"), Some(20));
        assert_eq!(scale.map(&"f"), None);
    }

    #[test]
    fn test_scale_ordinal_unknown() {
        let scale = ScaleOrdinal::new(vec!["a", "b", "c"], vec![10, 20, 30]).unknown(0);

        assert_eq!(scale.map(&"a"), Some(10));
        assert_eq!(scale.map(&"f"), Some(0));
    }

    #[test]
    fn test_scale_ordinal_colors() {
        let keys = vec!["a", "b", "c", "d"];
        let colors = vec!["#1f77b4", "#ff7f0e", "#2ca02c"];

        let scale = ScaleOrdinal::new(keys, colors);

        assert_eq!(scale.map(&"a"), Some("#1f77b4"));
        assert_eq!(scale.map(&"b"), Some("#ff7f0e"));
        assert_eq!(scale.map(&"c"), Some("#2ca02c"));
        // Should cycle back to the first color
        assert_eq!(scale.map(&"d"), Some("#1f77b4"));
    }
}
