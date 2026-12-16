#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Position;
    use gpui::px;

    #[test]
    fn selection_keeps_its_public_range_api() {
        fn assert_eq<T: Eq>() {}

        assert_eq::<Selection>();
        let selection = Selection::new(2, 5);
        assert_eq!(selection, Selection { start: 2, end: 5 });
        assert_eq!(Range::<usize>::from(selection), 2..5);
    }

    #[test]
    fn test_line_column_from_to() {
        assert_eq!(
            Position::new(1, 2),
            Position {
                line: 1,
                character: 2
            }
        );
    }

    #[test]
    fn test_cursor_offset_reversed() {
        let mut sel = CursorSelection::new(CursorId::new(0), 5, 10);
        assert_eq!(sel.cursor_offset(), 10);
        sel.reversed = true;
        assert_eq!(sel.cursor_offset(), 5);
    }

    #[test]
    fn test_place_at() {
        let mut sel = CursorSelection::new(CursorId::new(0), 5, 10);
        sel.reversed = true;
        sel.place_at(7, Some((px(12.), 3)));
        assert_eq!(sel.start, 7);
        assert_eq!(sel.end, 7);
        assert!(sel.is_collapsed());
        assert!(!sel.reversed);
        assert_eq!(sel.column_anchor, Some((px(12.), 3)));
    }

    #[test]
    fn test_selections_never_empty() {
        let selections = Selections::new();
        assert_eq!(selections.len(), 1);
        assert_eq!(selections.active().id, CursorId::new(0));

        let default = Selections::default();
        assert_eq!(default.len(), 1);
    }

    #[test]
    fn test_selections_active_mut() {
        let mut selections = Selections::new();
        selections.active_mut().place_at(4, None);
        assert_eq!(selections.active().cursor_offset(), 4);
    }

    #[test]
    fn test_selections_merge_overlapping() {
        let mut selections = Selections::new();

        let id1 = selections.generate_id();
        let id2 = selections.generate_id();
        let id3 = selections.generate_id();

        // id1 is the active selection (index 0).
        selections.replace_all(vec![
            CursorSelection::new(id1, 0, 10),
            CursorSelection::new(id2, 5, 15), // Overlaps with the first.
            CursorSelection::new(id3, 20, 30), // Non-overlapping.
        ]);

        selections.merge_overlapping();

        // After merge: (0, 15) and (20, 30).
        assert_eq!(selections.len(), 2);
        // The active selection stays at index 0 and carries its id.
        assert_eq!(selections.active().id, id1);
        assert_eq!(
            (selections.active().start, selections.active().end),
            (0, 15)
        );

        let ranges: Vec<_> = selections.iter().map(|s| (s.start, s.end)).collect();
        assert!(ranges.contains(&(0, 15)));
        assert!(ranges.contains(&(20, 30)));
    }

    #[test]
    fn merging_preserves_the_active_selection_direction() {
        let mut selections = Selections::new();
        let active_id = selections.generate_id();
        let other_id = selections.generate_id();
        let mut active = CursorSelection::new(active_id, 5, 15);
        active.reversed = true;
        let other = CursorSelection::new(other_id, 0, 10);
        selections.replace_all(vec![active, other]);

        selections.merge_overlapping();

        assert_eq!(selections.active().id, active_id);
        assert!(selections.active().reversed);
    }
}
