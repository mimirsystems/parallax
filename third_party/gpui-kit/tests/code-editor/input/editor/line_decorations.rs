#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{AppContext as _, TestAppContext, hsla};

    use super::*;
    use crate::input::EditorState;

    struct EveryNth {
        every: usize,
        color: Hsla,
        asked: RefCell<Vec<Range<usize>>>,
    }

    impl EveryNth {
        fn new(every: usize, color: Hsla) -> Rc<Self> {
            Rc::new(Self {
                every,
                color,
                asked: RefCell::default(),
            })
        }
    }

    impl LineDecorationProvider for EveryNth {
        fn line_decorations(&self, rows: Range<usize>, _: &App) -> Vec<LineDecoration> {
            self.asked.borrow_mut().push(rows.clone());
            (rows.start.saturating_sub(1)..rows.end + 1)
                .filter(|row| row % self.every == 0)
                .map(|row| LineDecoration::new(row).with_background(self.color))
                .collect()
        }
    }

    fn editor(cx: &mut TestAppContext) -> gpui::Entity<EditorState> {
        cx.update(crate::init);
        let window = cx.add_empty_window();
        window.update(|window, cx| cx.new(|cx| EditorState::new(window, cx)))
    }

    fn red() -> Hsla {
        hsla(0., 0.5, 0.5, 0.2)
    }

    fn green() -> Hsla {
        hsla(0.3, 0.5, 0.5, 0.2)
    }

    #[test]
    fn a_decoration_is_built_from_its_parts() {
        let color = hsla(0.3, 0.5, 0.5, 0.2);
        let decoration = LineDecoration::new(7);
        assert_eq!(decoration.row(), 7);
        assert_eq!(decoration.background(), None);
        assert_eq!(decoration.gutter_icon(), None);

        let decoration = decoration
            .with_background(color)
            .with_gutter_icon("icons/plus.svg", red());
        assert_eq!(decoration.background(), Some(color));
        assert_eq!(
            decoration.gutter_icon(),
            Some((&SharedString::from("icons/plus.svg"), red()))
        );
    }

    #[gpui::test]
    fn line_decoration_collection_round_trips(cx: &mut TestAppContext) {
        let editor = editor(cx);
        let provider = EveryNth::new(1, green());

        let collection = editor.update(cx, |state, cx| {
            assert!(state.extras.line_decorations.entries.is_empty());
            state.create_line_decorations_collection(provider.clone(), cx)
        });
        cx.read(|cx| assert!(collection.has_provider(cx)));

        cx.update(|cx| collection.clear(cx));
        cx.read(|cx| {
            assert!(!collection.has_provider(cx));
            let state = editor.read(cx);
            assert!(state.extras.line_decorations.query(0..4, cx).is_empty());
        });

        cx.update(|cx| collection.clone().set_provider(provider.clone(), cx));
        cx.read(|cx| {
            assert!(collection.has_provider(cx));
            let state = editor.read(cx);
            assert_eq!(state.extras.line_decorations.query(0..2, cx).len(), 2);
        });

        cx.update(|cx| {
            collection.dispose(cx);
            collection.set_provider(provider.clone(), cx);
        });
        cx.read(|cx| {
            assert!(!collection.has_provider(cx));
            let state = editor.read(cx);
            assert!(state.extras.line_decorations.query(0..4, cx).is_empty());
        });
    }

    #[gpui::test]
    fn collections_are_independent_and_asked_in_creation_order(cx: &mut TestAppContext) {
        let editor = editor(cx);
        let removed = EveryNth::new(2, red());
        let added = EveryNth::new(3, green());

        let (first, second) = editor.update(cx, |state, cx| {
            (
                state.create_line_decorations_collection(removed.clone(), cx),
                state.create_line_decorations_collection(added.clone(), cx),
            )
        });

        let query = |cx: &mut TestAppContext, rows: Range<usize>| {
            cx.read(|cx| {
                editor
                    .read(cx)
                    .extras
                    .line_decorations
                    .query(rows, cx)
                    .into_iter()
                    .map(|decoration| (decoration.row(), decoration.background().unwrap()))
                    .collect::<Vec<_>>()
            })
        };

        assert_eq!(
            query(cx, 1..7),
            vec![
                (2, red()),
                (4, red()),
                (6, red()),
                (3, green()),
                (6, green()),
            ]
        );
        assert_eq!(*removed.asked.borrow(), vec![1..7]);
        assert_eq!(*added.asked.borrow(), vec![1..7]);

        assert!(query(cx, 3..3).is_empty());
        assert_eq!(removed.asked.borrow().len(), 1);

        cx.update(|cx| first.dispose(cx));
        assert_eq!(query(cx, 0..4), vec![(0, green()), (3, green())]);
        cx.read(|cx| assert!(second.has_provider(cx)));

        let third = editor.update(cx, |state, cx| {
            state.create_line_decorations_collection(removed.clone(), cx)
        });
        assert_ne!(third.id, first.id);
        cx.read(|cx| assert!(!first.has_provider(cx)));
    }

    #[gpui::test]
    fn a_dropped_editor_makes_its_collections_no_ops(cx: &mut TestAppContext) {
        let editor = editor(cx);
        let collection = editor.update(cx, |state, cx| {
            state.create_line_decorations_collection(EveryNth::new(1, red()), cx)
        });
        drop(editor);
        cx.run_until_parked();

        cx.update(|cx| {
            collection.set_provider(EveryNth::new(1, green()), cx);
            collection.clear(cx);
            collection.dispose(cx);
            assert!(!collection.has_provider(cx));
        });
    }
}
