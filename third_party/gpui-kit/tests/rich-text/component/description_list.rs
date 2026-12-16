#[cfg(test)]
mod tests {
    use super::DescriptionItem;

    #[test]
    fn test_group_item_rows() {
        let items = vec![
            DescriptionItem::new("test1"),
            DescriptionItem::new("test2").span(2),
            DescriptionItem::new("test3"),
            DescriptionItem::new("test4"),
            DescriptionItem::new("test5"),
            DescriptionItem::new("test6").span(3),
            DescriptionItem::new("test7"),
        ];
        let rows = super::DescriptionList::group_item_rows(items, 3);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].len(), 2);
        assert_eq!(rows[1].len(), 3);
        assert_eq!(rows[2].len(), 1);
        assert_eq!(rows[3].len(), 1);
    }

    #[test]
    fn test_group_item_rows_clamps_a_span_wider_than_the_columns() {
        // A span wider than the column count must not open an empty row in
        // front of the item: it fills its row instead.
        let items = vec![
            DescriptionItem::new("wide").span(4),
            DescriptionItem::new("next"),
        ];
        let rows = super::DescriptionList::group_item_rows(items, 3);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| !row.is_empty()));
        assert_eq!(rows[0][0]._span(), Some(3));
        assert_eq!(rows[1][0]._span(), Some(1));
    }
}
