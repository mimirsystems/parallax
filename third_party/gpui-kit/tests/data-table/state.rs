#[cfg(test)]
mod tests {
    use gpui::{AnyView, App, Entity, StyleRefinement, TestAppContext};

    use super::*;

    #[gpui::test]
    fn th_bg_paints_the_full_header_cell(cx: &mut TestAppContext) {
        use gpui::{Background, rgb};

        struct HeaderBackgrounds;

        impl TableDelegate for HeaderBackgrounds {
            fn columns_count(&self, _: &App) -> usize {
                3
            }

            fn rows_count(&self, _: &App) -> usize {
                1
            }

            fn column(&self, index: usize, _: &App) -> Column {
                let column = Column::new(format!("column-{index}"), format!("Column {index}"))
                    .width(px(110.))
                    .sortable();
                if index == 0 {
                    column.fixed_left()
                } else {
                    column
                }
            }

            fn th_bg(&self, index: usize, _: &App) -> Option<Background> {
                match index {
                    0 => Some(rgb(0x224466).into()),
                    1 => Some(rgb(0x663322).into()),
                    _ => None,
                }
            }

            fn render_td(
                &mut self,
                _: usize,
                _: usize,
                _: &mut Window,
                _: &mut Context<TableState<Self>>,
            ) -> impl IntoElement {
                div()
            }
        }

        struct HeaderTable(Entity<TableState<HeaderBackgrounds>>);

        impl Render for HeaderTable {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                // A bordered table rounds the scrolling header, and GPUI Fast
                // paints a rounded clip's content into a clip group that
                // `painted_quads` does not list.
                div()
                    .w(px(380.))
                    .h(px(140.))
                    .child(DataTable::new(&self.0).bordered(false))
            }
        }

        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            HeaderTable(cx.new(|cx| TableState::new(HeaderBackgrounds, window, cx)))
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let table = view.read(cx).0.read(cx);
            for index in 0..2 {
                let color = table.delegate.th_bg(index, cx).unwrap();
                let bounds = table.col_groups[index].bounds.scale(window.scale_factor());
                let fills: Vec<_> = window
                    .painted_quads()
                    .iter()
                    .filter(|quad| quad.background == color)
                    .map(|quad| quad.bounds)
                    .collect();
                assert_eq!(fills, [bounds], "full background of column {index}");
            }
        });
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn shift_sort_keeps_priority_after_columns_move(cx: &mut TestAppContext) {
        use gpui::Modifiers;

        struct SortDelegate {
            keys: Vec<&'static str>,
            order: Vec<(SharedString, ColumnSort)>,
        }

        impl TableDelegate for SortDelegate {
            fn columns_count(&self, _: &App) -> usize {
                self.keys.len()
            }
            fn rows_count(&self, _: &App) -> usize {
                1
            }
            fn column(&self, col: usize, _: &App) -> Column {
                Column::new(self.keys[col], self.keys[col])
                    .width(px(115.))
                    .sortable()
            }
            fn move_column(
                &mut self,
                from: usize,
                to: usize,
                _: &mut Window,
                _: &mut Context<TableState<Self>>,
            ) {
                let key = self.keys.remove(from);
                self.keys.insert(to, key);
            }
            fn perform_multi_sort(
                &mut self,
                columns: &[(SharedString, ColumnSort)],
                _: &mut Window,
                _: &mut Context<TableState<Self>>,
            ) {
                self.order = columns.to_vec();
            }
            fn render_td(
                &mut self,
                _: usize,
                _: usize,
                _: &mut Window,
                _: &mut Context<TableState<Self>>,
            ) -> impl IntoElement {
                div()
            }
        }

        struct SortTable(Entity<TableState<SortDelegate>>);
        impl Render for SortTable {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(px(380.)).h(px(180.)).child(DataTable::new(&self.0))
            }
        }

        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            SortTable(cx.new(|cx| {
                let delegate = SortDelegate {
                    keys: vec!["region", "price", "name"],
                    order: Vec::new(),
                };
                TableState::new(delegate, window, cx).multi_sort(true)
            }))
        });
        let table = view.read_with(cx, |view, _| view.0.clone());
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        let click_sort = |cx: &mut gpui::VisualTestContext, column: usize, modifiers| {
            let center = cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                gpui_base::test_support::find(window, &[], &("icon-sort", column).into())
                    .unwrap()
                    .bounds()
                    .center()
            });
            cx.simulate_click(center, modifiers);
        };

        click_sort(cx, 0, Modifiers::default());
        click_sort(cx, 1, shift);
        use ColumnSort::{Ascending, Descending};
        table.read_with(cx, |table, _| {
            assert_eq!(
                table.delegate.order,
                [("region".into(), Descending), ("price".into(), Descending)],
            );
        });

        cx.update(|window, cx| table.update(cx, |table, cx| table.move_column(1, 0, window, cx)));
        click_sort(cx, 0, shift);
        table.read_with(cx, |table, _| {
            assert_eq!(
                table.delegate.order,
                [("region".into(), Descending), ("price".into(), Ascending)],
            );
        });

        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_keystrokes("shift-enter");
        table.read_with(cx, |table, _| {
            assert_eq!(table.delegate.order, [("region".into(), Descending)]);
        });
        click_sort(cx, 2, Modifiers::default());
        table.read_with(cx, |table, _| {
            assert_eq!(table.delegate.order, [("name".into(), Descending)]);
        });
    }

    struct WidthsDelegate;

    struct BounceDelegate;

    impl TableDelegate for BounceDelegate {
        fn columns_count(&self, _: &App) -> usize {
            1
        }
        fn rows_count(&self, _: &App) -> usize {
            40
        }
        fn column(&self, _: usize, _: &App) -> Column {
            Column::new("value", "Value")
        }
        fn render_td(
            &mut self,
            row: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(row.to_string())
        }
    }

    struct BounceTable(Entity<TableState<BounceDelegate>>);

    impl Render for BounceTable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.))
                .h(px(200.))
                .child(DataTable::new(&self.0).scroll_bounce(true))
        }
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn frozen_rows_stay_visible_and_scroll_to_row_takes_table_indices(cx: &mut TestAppContext) {
        use gpui_base::test_support::find;

        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            BounceTable(cx.new(|cx| TableState::new(BounceDelegate, window, cx).frozen_rows(2)))
        });
        let table = view.read_with(cx, |view, _| view.0.clone());
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        let row = |cx: &mut gpui::VisualTestContext, index: usize| {
            cx.update(|window, _| find(window, &[], &("row", index).into()))
        };
        draw(cx);
        draw(cx);
        let pinned = row(cx, 1).unwrap();
        assert!(pinned.visible());
        assert_eq!(
            table.read_with(cx, |table, cx| table.frozen_row_count(cx)),
            2
        );

        cx.simulate_event(gpui::ScrollEvent {
            position: pinned.bounds().center(),
            delta: gpui::ScrollDelta::Lines(point(0., -3.)),
            ..Default::default()
        });
        draw(cx);
        assert_eq!(row(cx, 1).unwrap().bounds(), pinned.bounds());
        assert!(table.read_with(cx, |table, _| table.visible_range().rows().start) > 2);

        cx.update(|_, cx| table.update(cx, |table, cx| table.scroll_to_row(12, cx)));
        draw(cx);
        assert_eq!(
            table.read_with(cx, |table, _| table.visible_range().rows().start),
            12
        );
        assert!(row(cx, 12).unwrap().visible());
        assert_eq!(row(cx, 1).unwrap().bounds(), pinned.bounds());

        cx.update(|_, cx| table.update(cx, |table, cx| table.set_frozen_rows(100, cx)));
        draw(cx);
        let frozen = table.read_with(cx, |table, cx| table.frozen_row_count(cx));
        assert!(frozen >= 2 && frozen < 40);
        cx.update(|_, cx| table.update(cx, |table, cx| table.scroll_to_row(39, cx)));
        draw(cx);
        assert!(table.read_with(cx, |table, _| table.visible_range().rows().contains(&39)));
    }

    #[gpui::test]
    fn scroll_bounce_table_keeps_headers_fixed_and_accepts_new_wheel_input(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            BounceTable(cx.new(|cx| TableState::new(BounceDelegate, window, cx)))
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let state = view.read_with(cx, |view, _| view.0.clone());
        let header = state.read_with(cx, |state, _| state.col_groups[0].bounds);
        let wheel = |cx: &mut gpui::VisualTestContext, dy| {
            cx.simulate_event(gpui::ScrollEvent {
                position: gpui::point(px(100.), px(100.)),
                delta: gpui::ScrollDelta::Lines(gpui::point(0., dy)),
                ..Default::default()
            });
        };
        for (dy, phase) in [
            (-10000., gpui::TouchPhase::Started),
            (0., gpui::TouchPhase::Ended),
        ] {
            cx.simulate_event(gpui::ScrollEvent {
                position: gpui::point(px(100.), px(100.)),
                delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(dy))),
                touch_phase: phase,
                ..Default::default()
            });
        }
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let end = state.read_with(cx, |state, _| {
            state
                .vertical_scroll_handle
                .0
                .borrow()
                .base_handle
                .offset()
                .y
        });
        assert!(end < px(0.));
        cx.executor().advance_clock(Duration::from_millis(200));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            state.read_with(cx, |state, _| state.col_groups[0].bounds),
            header
        );
        wheel(cx, 2.);
        assert!(
            state.read_with(cx, |state, _| state
                .vertical_scroll_handle
                .0
                .borrow()
                .base_handle
                .offset()
                .y)
                > end
        );
    }

    #[gpui::test]
    fn programmatic_selection_keeps_the_viewport_but_keyboard_reveals(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            BounceTable(cx.new(|cx| TableState::new(BounceDelegate, window, cx)))
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let state = view.read_with(cx, |view, _| view.0.clone());
        let offset = |cx: &mut gpui::VisualTestContext| {
            state.read_with(cx, |state, _| {
                state
                    .vertical_scroll_handle
                    .0
                    .borrow()
                    .base_handle
                    .offset()
                    .y
            })
        };

        // Select row 0, then scroll far away from it.
        state.update(cx, |state, cx| state.set_selected_row(0, cx));
        state.update(cx, |state, cx| state.scroll_to_row(39, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let scrolled = offset(cx);
        assert!(scrolled < px(0.));

        // A refresh re-asserts the selection on another off-screen row.
        state.update(cx, |state, cx| state.set_selected_row(2, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(offset(cx), scrolled);
        state.update(cx, |state, cx| state.set_selected_cell(1, 0, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(offset(cx), scrolled);
        state.update(cx, |state, cx| {
            state.set_selection(TableSelection::Row(3), cx)
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(offset(cx), scrolled);

        // Keyboard navigation still brings the selection into view.
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.action_select_next(&SelectDown, window, cx)
            })
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            state.read_with(cx, |state, _| state.selected_row()),
            Some(4)
        );
        assert!(offset(cx) > scrolled);
    }

    struct ThreeRowsDelegate;

    impl TableDelegate for ThreeRowsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            1
        }
        fn rows_count(&self, _: &App) -> usize {
            3
        }
        fn column(&self, _: usize, _: &App) -> Column {
            Column::new("value", "Value")
        }
        fn render_td(
            &mut self,
            row: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(row.to_string())
        }
    }

    /// Holds the table, and counts how often it is drawn.
    struct StripedPanel {
        table: Entity<TableState<ThreeRowsDelegate>>,
        renders: usize,
    }

    impl Render for StripedPanel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            div()
                .size_full()
                .child(DataTable::new(&self.table).stripe(true))
        }
    }

    /// Draws the panel as a cached view, the way `TabPanel` draws a dock panel.
    struct CachedPanel(Entity<StripedPanel>);

    impl Render for CachedPanel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.))
                .h(px(400.))
                .child(AnyView::from(self.0.clone()).cached(StyleRefinement::default().size_full()))
        }
    }

    /// The filler rows a striped table adds below its last row must not make
    /// it scroll, and so notify, every time it is drawn. That kept a cached
    /// view holding the table from ever being reused.
    #[gpui::test]
    fn striped_table_with_few_rows_lets_a_cached_view_be_reused(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let table = cx.new(|cx| TableState::new(ThreeRowsDelegate, window, cx));
            CachedPanel(cx.new(|_| StripedPanel { table, renders: 0 }))
        });
        let panel = view.read_with(cx, |view, _| view.0.clone());
        let table = panel.read_with(cx, |panel, _| panel.table.clone());
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx);
        // Drawn again now that it knows its height, with the filler rows.
        table.update(cx, |_, cx| cx.notify());
        draw(cx);
        let renders = panel.read_with(cx, |panel, _| panel.renders);
        draw(cx);
        draw(cx);
        assert_eq!(panel.read_with(cx, |panel, _| panel.renders), renders);
    }

    impl TableDelegate for WidthsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            6
        }

        fn rows_count(&self, _: &App) -> usize {
            0
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            match col_ix {
                0 => Column::new("narrow", "Narrow")
                    .min_width(px(80.))
                    .width(px(40.)),
                1 => Column::new("wide", "Wide")
                    .max_width(px(120.))
                    .width(px(300.)),
                // `width` alone below the default `min_width` of 20px.
                2 => Column::new("tiny", "Tiny").width(px(10.)),
                // The default resize protection does not limit initial width.
                3 => Column::new("wide_default", "Wide Default").width(px(2000.)),
                // Applications can explicitly allow wider resize ranges.
                4 => Column::new("wide_explicit", "Wide Explicit")
                    .max_width(px(2400.))
                    .width(px(2000.)),
                // `min_width` above `max_width` must not panic.
                _ => Column::new("inverted", "Inverted")
                    .min_width(px(200.))
                    .max_width(px(100.)),
            }
        }

        fn render_td(
            &mut self,
            _: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn column_resize_bounds_preserve_initial_widths(cx: &mut TestAppContext) {
        cx.skip_drawing();
        let window = cx.add_window(|window, cx| TableState::new(WidthsDelegate, window, cx));

        window
            .update(cx, |table, window, cx| {
                let widths = |table: &TableState<WidthsDelegate>| {
                    table
                        .col_groups
                        .iter()
                        .map(|col_group| col_group.width)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    widths(table),
                    [px(40.), px(300.), px(10.), px(2000.), px(2000.), px(100.)]
                );

                for ix in 0..table.col_groups.len() {
                    table.resize_cols(ix, px(10000.), window, cx);
                }
                assert_eq!(
                    widths(table),
                    [
                        px(1200.),
                        px(120.),
                        px(1200.),
                        px(1200.),
                        px(2400.),
                        px(100.)
                    ]
                );

                for ix in 0..table.col_groups.len() {
                    table.resize_cols(ix, px(-100.), window, cx);
                }
                assert_eq!(
                    widths(table),
                    [px(80.), px(20.), px(20.), px(20.), px(20.), px(100.)]
                );
            })
            .unwrap();
    }

    struct EmptyRowsDelegate;

    impl TableDelegate for EmptyRowsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            1
        }

        fn rows_count(&self, _: &App) -> usize {
            0
        }

        fn column(&self, _: usize, _: &App) -> Column {
            Column::new("value", "Value")
        }

        fn render_td(
            &mut self,
            _: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div()
        }
    }

    struct GroupedWidthsDelegate;

    impl TableDelegate for GroupedWidthsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            4
        }

        fn rows_count(&self, _: &App) -> usize {
            1
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            Column::new(format!("col-{col_ix}"), format!("Col {col_ix}"))
                .width([100., 200., 300., 400.][col_ix])
        }

        fn group_headers(&self, _: &App) -> Option<Vec<Vec<ColumnGroup>>> {
            Some(vec![vec![
                ColumnGroup::new("First", 2),
                ColumnGroup::new("Second", 2),
            ]])
        }

        fn render_td(
            &mut self,
            _: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div()
        }
    }

    /// A group header cell is as wide as the columns it spans. Moving a column
    /// reorders `col_groups`, so the layout that holds those widths has to be
    /// rebuilt as well, or the group headers keep the old spans.
    #[gpui::test]
    fn moving_a_column_rebuilds_the_group_header_layout(cx: &mut TestAppContext) {
        cx.skip_drawing();
        let window = cx.add_window(|window, cx| TableState::new(GroupedWidthsDelegate, window, cx));
        window
            .update(cx, |table, window, cx| {
                let group_widths = |table: &TableState<GroupedWidthsDelegate>| {
                    table.header_layout[0]
                        .iter()
                        .map(|cell| cell.width)
                        .collect::<Vec<_>>()
                };
                assert_eq!(group_widths(table), vec![px(300.), px(700.)]);

                table.move_column(0, 2, window, cx);

                assert_eq!(
                    table.col_origins,
                    vec![px(0.), px(200.), px(500.), px(600.), px(1000.)]
                );
                assert_eq!(group_widths(table), vec![px(500.), px(500.)]);
            })
            .unwrap();
    }

    /// Page keys move the selection within the rows; an empty table has none,
    /// so they must leave the selection alone, as arrow navigation does.
    #[gpui::test]
    fn page_navigation_keeps_an_empty_table_unselected(cx: &mut TestAppContext) {
        use std::{cell::RefCell, rc::Rc};

        cx.skip_drawing();
        let window = cx.add_window(|window, cx| TableState::new(EmptyRowsDelegate, window, cx));
        let selected_rows = Rc::new(RefCell::new(Vec::new()));

        window
            .update(cx, |table, window, cx| {
                let selected_rows = selected_rows.clone();
                let _subscription = cx.subscribe_self(move |_, event: &TableEvent, _| {
                    if let TableEvent::SelectRow(row_ix) = event {
                        selected_rows.borrow_mut().push(*row_ix);
                    }
                });

                table.action_select_page_up(&SelectPageUp, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::None,
                    "PageUp must not select a row that does not exist"
                );

                table.action_select_page_down(&SelectPageDown, window, cx);
                assert_eq!(table.selection(), TableSelection::None);
            })
            .unwrap();

        assert!(
            selected_rows.borrow().is_empty(),
            "an empty table must not emit SelectRow, got rows {:?}",
            selected_rows.borrow()
        );
    }

    #[test]
    fn table_cell_id_packs_row_and_col_without_collisions() {
        assert_eq!(table_cell_id(0, 0), ElementId::from(("table-cell", 0u64)));
        assert_eq!(
            table_cell_id(3, 1),
            ElementId::from(("table-cell", (3u64 << 32) | 1u64))
        );
        assert_ne!(table_cell_id(1, 2), table_cell_id(2, 1));
        assert_ne!(table_cell_id(0, 1), table_cell_id(1, 0));
        assert_ne!(table_cell_id(2, 0), table_cell_id(2, 1));
        assert_eq!(
            table_cell_id(u32::MAX as usize, u32::MAX as usize),
            ElementId::from(("table-cell", u64::MAX))
        );
        #[cfg(target_pointer_width = "64")]
        {
            let big = (u32::MAX as usize) + 1;
            assert_eq!(
                table_cell_id(big, 0),
                ElementId::from(format!("table-cell-{}:0", big))
            );
            assert_ne!(table_cell_id(big, 0), table_cell_id(0, big));
        }
    }

    #[test]
    fn visible_scrollable_col_range_handles_empty_single_scrolled_and_zero_viewport() {
        let origins_from_widths = |widths: &[f32]| -> Vec<Pixels> {
            let mut origins = Vec::with_capacity(widths.len() + 1);
            let mut acc = px(0.);
            origins.push(acc);
            for &w in widths {
                acc += px(w);
                origins.push(acc);
            }
            origins
        };

        // Empty columns.
        assert_eq!(
            visible_scrollable_col_range(&[px(0.)], 0..0, px(0.), px(400.)),
            0..0
        );

        // Zero or negative viewport renders nothing instead of all columns.
        let ten_cols = origins_from_widths(&[100.; 10]);
        assert_eq!(
            visible_scrollable_col_range(&ten_cols, 0..10, px(0.), px(0.)),
            0..0
        );
        assert_eq!(
            visible_scrollable_col_range(&ten_cols, 0..10, px(0.), px(-20.)),
            0..0
        );

        // Single scrollable column fitting inside viewport (with and without fixed prefix).
        let one_col = origins_from_widths(&[180.]);
        assert_eq!(
            visible_scrollable_col_range(&one_col, 0..1, px(0.), px(640.)),
            0..1
        );
        let fixed_plus_one = origins_from_widths(&[180., 180.]);
        assert_eq!(
            visible_scrollable_col_range(&fixed_plus_one, 1..2, px(0.), px(460.)),
            0..1
        );

        // Unscrolled: viewport 0..300 reaches the end of col 2 (`past_end = 3`),
        // matching `VirtualList::visible_range`'s `(past_end + 2).min(count)` = 5.
        assert_eq!(
            visible_scrollable_col_range(&ten_cols, 0..10, px(0.), px(300.)),
            0..5
        );

        // Scrolled mid-way with 1 left-fixed and 1 right-fixed column (8 scrollable cols).
        // Scrollable widths are 100px each; viewport 250..550 spans rel cols 2..=5 + 1 overdraw -> 2..7.
        assert_eq!(
            visible_scrollable_col_range(&ten_cols, 1..9, px(250.), px(300.)),
            2..7
        );

        // Scrolled to end: clamps cleanly to scrollable count.
        assert_eq!(
            visible_scrollable_col_range(&ten_cols, 1..9, px(500.), px(300.)),
            5..8
        );
    }

    struct WideScrollDelegate;

    impl TableDelegate for WideScrollDelegate {
        fn columns_count(&self, _: &App) -> usize {
            10
        }

        fn rows_count(&self, _: &App) -> usize {
            3
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            Column::new(format!("col-{col_ix}"), format!("Col {col_ix}")).width(px(100.))
        }

        fn render_td(
            &mut self,
            row: usize,
            col: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(format!("{row}:{col}"))
        }
    }

    struct WideScrollTable(Entity<TableState<WideScrollDelegate>>);

    impl Render for WideScrollTable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).h(px(200.)).child(DataTable::new(&self.0))
        }
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn frozen_rows_follow_horizontal_scroll(cx: &mut TestAppContext) {
        use gpui_base::test_support::find;

        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            WideScrollTable(
                cx.new(|cx| TableState::new(WideScrollDelegate, window, cx).frozen_rows(1)),
            )
        });
        let table = view.read_with(cx, |view, _| view.0.clone());
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx);
        draw(cx);
        cx.update(|_, cx| table.update(cx, |table, cx| table.scroll_to_col(8, cx)));
        draw(cx);
        draw(cx);
        cx.update(|window, cx| {
            let header = table.read(cx).col_groups[8].bounds;
            for row in [0, 1] {
                let cell = find(window, &[], &table_cell_id(row, 8)).unwrap();
                assert!(cell.visible());
                assert_eq!(cell.bounds().origin.x, header.origin.x);
            }
        });
    }

    struct FixedLeftScrollDelegate;

    impl TableDelegate for FixedLeftScrollDelegate {
        fn columns_count(&self, _: &App) -> usize {
            10
        }

        fn rows_count(&self, _: &App) -> usize {
            3
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            let column =
                Column::new(format!("col-{col_ix}"), format!("Col {col_ix}")).width(px(100.));
            if col_ix < 2 {
                column.fixed_left()
            } else {
                column
            }
        }

        fn render_td(
            &mut self,
            row: usize,
            col: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(format!("{row}:{col}"))
        }
    }

    struct FixedLeftScrollTable(Entity<TableState<FixedLeftScrollDelegate>>);

    impl Render for FixedLeftScrollTable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).h(px(200.)).child(DataTable::new(&self.0))
        }
    }

    /// A left-fixed column is always in view, so scrolling to it keeps the
    /// horizontal offset, exactly like a right-fixed column.
    #[gpui::test]
    fn scroll_to_a_left_fixed_column_keeps_the_horizontal_offset(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            FixedLeftScrollTable(cx.new(|cx| TableState::new(FixedLeftScrollDelegate, window, cx)))
        });
        let table = view.read_with(cx, |view, _| view.0.clone());
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx);
        draw(cx);

        cx.update(|_, cx| table.update(cx, |table, cx| table.scroll_to_col(8, cx)));
        draw(cx);
        let scrolled = cx.update(|_, cx| table.read(cx).horizontal_scroll_handle.offset().x);
        assert!(
            scrolled < px(0.),
            "expected a scrolled table, got {scrolled:?}"
        );

        cx.update(|_, cx| table.update(cx, |table, cx| table.scroll_to_col(0, cx)));
        draw(cx);
        assert_eq!(
            cx.update(|_, cx| table.read(cx).horizontal_scroll_handle.offset().x),
            scrolled,
            "scrolling to a left-fixed column must not move the offset"
        );
    }

    #[gpui::test]
    fn deferred_scroll_to_col_applies_on_first_layout(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let table = cx.new(|cx| TableState::new(WideScrollDelegate, window, cx));
            // Call `scroll_to_col` before the first frame has laid out the viewport.
            table.update(cx, |table, cx| table.scroll_to_col(8, cx));
            assert_eq!(table.read(cx).pending_scroll_to_col, Some(8));
            assert_eq!(table.read(cx).horizontal_scroll_handle.offset().x, px(0.));
            WideScrollTable(table)
        });
        let table = view.read_with(cx, |view, _| view.0.clone());

        // Ensure a frame has laid out the viewport and consumed `pending_scroll_to_col`.
        cx.update(|window, cx| window.draw(cx).clear(cx));

        assert_eq!(
            table.read_with(cx, |state, _| state.pending_scroll_to_col),
            None
        );
        let (offset_x, visible_cols) = table.read_with(cx, |state, _| {
            (
                state.horizontal_scroll_handle.offset().x,
                state.visible_range().cols().clone(),
            )
        });
        assert!(
            offset_x < px(0.),
            "expected negative offset, got {offset_x:?}"
        );
        assert!(
            visible_cols.contains(&8),
            "expected column 8 in visible range, got {visible_cols:?}"
        );
    }

    struct SelectableColumnsDelegate;

    impl TableDelegate for SelectableColumnsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            2
        }
        fn rows_count(&self, _: &App) -> usize {
            3
        }
        fn column(&self, col_ix: usize, _: &App) -> Column {
            let column =
                Column::new(format!("col-{col_ix}"), format!("Col {col_ix}")).width(px(120.));
            if col_ix == 1 {
                column.selectable(false)
            } else {
                column
            }
        }
        fn render_td(
            &mut self,
            row: usize,
            col: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(format!("{row}:{col}"))
        }
    }

    /// A column that opts out of selection keeps its cells out of the
    /// selection when they are clicked, as `Column::selectable` documents.
    /// Columns that did not opt out still select normally.
    #[gpui::test]
    fn clicking_a_cell_in_a_non_selectable_column_keeps_the_selection(cx: &mut TestAppContext) {
        use gpui::{Modifiers, MouseClickEvent, MouseUpEvent};

        cx.skip_drawing();
        let window = cx.add_window(|window, cx| {
            TableState::new(SelectableColumnsDelegate, window, cx).cell_selectable(true)
        });

        window
            .update(cx, |table, window, cx| {
                let click_cell =
                    |table: &mut TableState<SelectableColumnsDelegate>,
                     row: usize,
                     col: usize,
                     window: &mut Window,
                     cx: &mut Context<TableState<SelectableColumnsDelegate>>| {
                        let position = point(px(10.), px(10.));
                        let click = ClickEvent::Mouse(MouseClickEvent {
                            down: MouseDownEvent {
                                button: MouseButton::Left,
                                position,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                                first_mouse: false,
                            },
                            up: MouseUpEvent {
                                button: MouseButton::Left,
                                position,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                            },
                        });
                        table.on_cell_click(&click, row, col, window, cx);
                    };

                click_cell(table, 0, 1, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::None,
                    "a non-selectable column must not select its cells"
                );

                click_cell(table, 0, 0, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 0),
                    "a selectable column still selects its cells"
                );
            })
            .unwrap();
    }

    struct MixedSelectableColumnsDelegate;

    impl TableDelegate for MixedSelectableColumnsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            3
        }
        fn rows_count(&self, _: &App) -> usize {
            2
        }
        fn column(&self, col_ix: usize, _: &App) -> Column {
            Column::new(format!("col-{col_ix}"), format!("Col {col_ix}"))
                .width(px(120.))
                .selectable(col_ix != 1)
        }
        fn render_td(
            &mut self,
            row: usize,
            col: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div().child(format!("{row}:{col}"))
        }
    }

    /// Keyboard navigation holds the same contract as clicks: the selected
    /// cell never lands on a `Column::selectable(false)` column, it skips over
    /// one to the next selectable column, and it wraps when loop selection is
    /// on.
    #[gpui::test]
    fn keyboard_navigation_skips_non_selectable_columns(cx: &mut TestAppContext) {
        cx.skip_drawing();
        let window = cx.add_window(|window, cx| {
            TableState::new(MixedSelectableColumnsDelegate, window, cx)
                .cell_selectable(true)
                .loop_selection(true)
        });

        window
            .update(cx, |table, window, cx| {
                table.set_selected_cell(0, 0, cx);

                table.action_select_next_col(&SelectNextColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 2),
                    "Right skips the non-selectable column"
                );

                table.action_select_next_col(&SelectNextColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 0),
                    "Right wraps around the end"
                );

                table.action_select_prev_col(&SelectPrevColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 2),
                    "Left wraps around the start"
                );

                table.action_select_prev_col(&SelectPrevColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 0),
                    "Left skips the non-selectable column"
                );

                table.action_select_last_column(&SelectLast, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 2),
                    "End lands on a selectable column"
                );

                table.action_select_first_column(&SelectFirst, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Cell(0, 0),
                    "Home lands on a selectable column"
                );

                table.set_selected_col(0, cx);
                table.action_select_next_col(&SelectNextColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::Column(2),
                    "column selection skips the non-selectable column"
                );
            })
            .unwrap();
    }
    struct GroupedFixedDelegate;

    impl TableDelegate for GroupedFixedDelegate {
        fn columns_count(&self, _: &App) -> usize {
            4
        }

        fn rows_count(&self, _: &App) -> usize {
            1
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            let column =
                Column::new(format!("col-{col_ix}"), format!("Col {col_ix}")).width(px(100.));
            if col_ix == 0 {
                column.fixed_left()
            } else {
                column
            }
        }

        fn group_headers(&self, _: &App) -> Option<Vec<Vec<ColumnGroup>>> {
            // The first group spans the fixed column and the first scrollable
            // one, so it crosses the fixed header boundary.
            Some(vec![vec![
                ColumnGroup::new("First", 2),
                ColumnGroup::new("Second", 2),
            ]])
        }

        fn render_td(
            &mut self,
            _: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div()
        }
    }

    /// A group header spanning a fixed-column boundary is split between the
    /// fixed header section and the scrolling one. Each section must stay as
    /// wide as its own columns, or every column after it shifts away from the
    /// body cells below.
    #[gpui::test]
    fn a_group_across_a_fixed_boundary_keeps_header_columns_aligned(cx: &mut TestAppContext) {
        struct GroupedFixedTable(Entity<TableState<GroupedFixedDelegate>>);

        impl Render for GroupedFixedTable {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(400.))
                    .h(px(200.))
                    .child(DataTable::new(&self.0).bordered(false))
            }
        }

        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            GroupedFixedTable(cx.new(|cx| TableState::new(GroupedFixedDelegate, window, cx)))
        });
        let table = view.read_with(cx, |view, _| view.0.clone());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let table = table.read(cx);
            assert_eq!(
                table.fixed_head_cols_bounds.size.width,
                px(100.),
                "the fixed section holds one 100px column"
            );
            for ix in 0..table.col_groups.len() {
                assert_eq!(
                    table.col_groups[ix].bounds.left(),
                    table.col_groups[0].bounds.left() + table.col_origins[ix],
                    "header column {ix} must sit above its column"
                );
            }
        });
    }

    struct KeyboardColumnsDelegate;

    impl TableDelegate for KeyboardColumnsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            2
        }

        fn rows_count(&self, _: &App) -> usize {
            2
        }

        fn column(&self, col_ix: usize, _: &App) -> Column {
            Column::new(format!("col-{col_ix}"), format!("Col {col_ix}"))
        }

        fn render_td(
            &mut self,
            _: usize,
            _: usize,
            _: &mut Window,
            _: &mut Context<TableState<Self>>,
        ) -> impl IntoElement {
            div()
        }
    }

    /// `col_selectable(false)` takes the column out of the selection, as it
    /// already does for a header click, so the column keys must not select or
    /// move one. Row navigation is not column selection and keeps working.
    #[gpui::test]
    fn keyboard_column_navigation_honors_col_selectable(cx: &mut TestAppContext) {
        cx.skip_drawing();
        let window = cx.add_window(|window, cx| {
            TableState::new(KeyboardColumnsDelegate, window, cx).col_selectable(false)
        });

        window
            .update(cx, |table, window, cx| {
                table.action_select_next_col(&SelectNextColumn, window, cx);
                assert_eq!(
                    table.selection(),
                    TableSelection::None,
                    "Right must not select a column when col_selectable is off"
                );

                table.set_selected_col(1, cx);
                table.action_select_prev_col(&SelectPrevColumn, window, cx);
                assert_eq!(
                    table.selected_col(),
                    Some(1),
                    "Left must not move the column selection"
                );
                table.action_select_first_column(&SelectFirst, window, cx);
                assert_eq!(
                    table.selected_col(),
                    Some(1),
                    "Home must not move the column selection"
                );
                table.action_select_last_column(&SelectLast, window, cx);
                assert_eq!(
                    table.selected_col(),
                    Some(1),
                    "End must not move the column selection"
                );

                // Row selection is not column selection and still works.
                table.clear_selection(cx);
                table.action_select_first_column(&SelectFirst, window, cx);
                assert_eq!(table.selected_row(), Some(0));
                table.action_select_last_column(&SelectLast, window, cx);
                assert_eq!(table.selected_row(), Some(1));
            })
            .unwrap();
    }
}
