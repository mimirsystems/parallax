#[cfg(test)]
mod tests {
    use gpui::{
        AppContext as _, Context, Entity, Render, TestAppContext, VisualTestContext, Window, div,
        px,
    };

    use super::*;
    use crate::{
        FocusableExt as _,
        table::{Column, TableState},
    };

    struct RowsDelegate;

    impl TableDelegate for RowsDelegate {
        fn columns_count(&self, _: &App) -> usize {
            1
        }
        fn rows_count(&self, _: &App) -> usize {
            3
        }
        fn column(&self, _: usize, _: &App) -> Column {
            Column::new("name", "Name")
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

    struct FocusRingHarness {
        state: Entity<TableState<RowsDelegate>>,
        focus_ring: bool,
    }

    impl Render for FocusRingHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.))
                .h(px(160.))
                .child(DataTable::new(&self.state).focus_ring(self.focus_ring))
        }
    }

    /// Focuses the table and moves the selection with the keyboard, the way
    /// a user arriving with up/down sees the ring.
    fn keyboard_focused_table(cx: &mut TestAppContext, focus_ring: bool) -> &mut VisualTestContext {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(move |window, cx| FocusRingHarness {
            state: cx.new(|cx| TableState::new(RowsDelegate, window, cx)),
            focus_ring,
        });
        let state = view.read_with(cx, |view, _| view.state.clone());
        cx.update(|window, cx| {
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes("down");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx
    }

    #[gpui::test]
    fn tab_scrolls_a_table_into_view(cx: &mut TestAppContext) {
        use crate::scroll::ScrollableElement as _;
        struct Form(Entity<TableState<RowsDelegate>>);
        impl Render for Form {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                crate::v_flex()
                    .w(px(240.))
                    .h(px(200.))
                    .overflow_y_scrollbar()
                    .child(div().h(px(320.)).flex_none())
                    .child(
                        div()
                            .debug_selector(|| "frame".into())
                            .h(px(160.))
                            .flex_none()
                            .child(DataTable::new(&self.0)),
                    )
                    .child(div().h(px(100.)).flex_none())
            }
        }
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let state = cx.new(|cx| TableState::new(RowsDelegate, window, cx));
            let view = cx.new(|_| Form(state));
            crate::Root::new(view, window, cx)
        });
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        assert_eq!(cx.debug_bounds("frame").unwrap().top(), px(320.));
        cx.simulate_keystrokes("tab");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("frame").unwrap().bottom(), px(200.));
    }

    #[gpui::test]
    fn test_data_table_builder(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| FocusRingHarness {
            state: cx.new(|cx| TableState::new(RowsDelegate, window, cx)),
            focus_ring: true,
        });
        let state = view.read_with(cx, |view, _| view.state.clone());
        assert!(DataTable::new(&state).is_focus_ring_enabled());

        let table = DataTable::new(&state)
            .stripe(true)
            .bordered(false)
            .scroll_bounce(false)
            .header_row_height(px(32.))
            .fixed_cols_border(false)
            .scrollbar_visible(false, true)
            .scrollbar_mode(ScrollbarMode::Always)
            .with_size(Size::Small)
            .focus_ring(false);
        assert!(table.options.stripe);
        assert!(!table.options.bordered);
        assert_eq!(table.options.scroll_bounce, Some(false));
        assert_eq!(table.options.header_row_height, Some(px(32.)));
        assert!(!table.options.fixed_cols_border);
        assert!(!table.options.scrollbar_visible.right);
        assert!(table.options.scrollbar_visible.bottom);
        assert_eq!(table.options.scrollbar_mode, Some(ScrollbarMode::Always));
        assert_eq!(table.options.size, Size::Small);
        assert!(!table.is_focus_ring_enabled());
        assert!(table.focus_ring(true).is_focus_ring_enabled());
    }

    #[gpui::test]
    fn data_table_draws_the_focus_ring_by_default(cx: &mut TestAppContext) {
        let cx = keyboard_focused_table(cx, true);
        assert!(
            cx.debug_bounds("focus-ring").is_some(),
            "a keyboard-focused table draws its focus ring"
        );
    }

    #[gpui::test]
    fn data_table_focus_ring_can_be_turned_off(cx: &mut TestAppContext) {
        let cx = keyboard_focused_table(cx, false);
        assert!(
            cx.debug_bounds("focus-ring").is_none(),
            "`focus_ring(false)` must not draw a ring"
        );
    }
}
