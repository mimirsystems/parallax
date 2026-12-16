#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Context, Render, Styled as _, TestAppContext, VisualTestContext, canvas, size};

    use super::*;

    const CANDLES: usize = 30;

    type Chart = CandlestickChart<usize, SharedString, f64>;

    fn chart(x_reads: Rc<Cell<usize>>) -> Chart {
        CandlestickChart::new(0..CANDLES)
            .x(move |i| {
                x_reads.set(x_reads.get() + 1);
                SharedString::from(i.to_string())
            })
            .open(|i| *i as f64)
            .high(|i| *i as f64 + 2.)
            .low(|i| *i as f64 - 1.)
            .close(|i| *i as f64 + 1.)
            .appear(false)
    }

    /// Counts the reads of the chart's x and of its tooltip title.
    struct Candles {
        x_reads: Rc<Cell<usize>>,
        titles: Rc<Cell<usize>>,
    }

    impl Render for Candles {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let titles = self.titles.clone();
            chart(self.x_reads.clone()).tooltip_title(move |i| {
                titles.set(titles.get() + 1);
                SharedString::from(i.to_string())
            })
        }
    }

    /// Hovering a candle shows its tooltip without another pass over the
    /// data: the hit test, the highlight band and the candles share one scale.
    #[gpui::test]
    fn hover_lays_the_x_scale_out_once_a_frame(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            // Hover shows and hides at once, so no frame is caught mid-fade.
            gpui_base::Theme::global_mut(cx).plot = gpui_base::PlotTheme::new();
        });
        let x_reads = Rc::new(Cell::new(0));
        let titles = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| Candles {
            x_reads: x_reads.clone(),
            titles: titles.clone(),
        });
        let reads_in_a_frame = |cx: &mut VisualTestContext| {
            let before = x_reads.get();
            cx.update(crate::test_redraw);
            x_reads.get() - before
        };

        cx.simulate_mouse_move(point(px(-10.), px(-10.)), None, Default::default());
        let still = reads_in_a_frame(cx);
        assert_eq!(titles.get(), 0, "nothing is hovered");

        cx.simulate_mouse_move(point(px(200.), px(100.)), None, Default::default());
        let titles_before = titles.get();
        let hovered = reads_in_a_frame(cx);
        assert_eq!(titles.get() - titles_before, 1, "a candle's tooltip shows");
        assert_eq!(
            hovered,
            still + 2,
            "hover reads x only for the hovered datum's tick and fallback title, not another scale"
        );
    }

    /// `prepaint` starts an empty slot without traversing the data, a retried
    /// `prepaint` clears any earlier scale, and `paint` consumes the slot.
    #[gpui::test]
    fn frame_x_scale_is_lazy_in_prepaint_and_consumed_by_paint(cx: &mut TestAppContext) {
        struct Harness {
            ran: Rc<Cell<bool>>,
        }
        impl Render for Harness {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let ran = self.ran.clone();
                canvas(
                    move |bounds, window, cx| {
                        let reads = Rc::new(Cell::new(0));
                        let mut chart = chart(reads.clone()).x_axis(false).grid(false);

                        chart.prepaint(bounds, window, cx);
                        assert_eq!(reads.get(), 0, "prepaint alone does not traverse the data");
                        assert!(
                            chart
                                .frame_x_scale
                                .as_ref()
                                .is_some_and(|(_, scale)| scale.get().is_none())
                        );

                        let state = chart
                            .tooltip_state(point(px(150.), px(40.)), bounds, cx)
                            .expect("cursor is over the plot");
                        assert_eq!(reads.get(), CANDLES + 1);
                        let _ = chart
                            .tooltip(&state, point(px(150.), px(40.)), bounds, window, cx)
                            .expect("tooltip builds from the shared scale");
                        assert_eq!(reads.get(), CANDLES + 2, "tooltip reuses the cached scale");

                        // A retried prepaint resets the slot without traversing the data.
                        reads.set(0);
                        chart.prepaint(bounds, window, cx);
                        assert_eq!(reads.get(), 0);
                        (chart, reads)
                    },
                    move |bounds, (mut chart, reads), window, cx| {
                        chart.paint(bounds, window, cx);
                        assert_eq!(reads.get(), CANDLES * 2, "paint lays out once and draws");
                        assert!(chart.frame_x_scale.is_none(), "paint consumes the slot");
                        ran.set(true);
                    },
                )
                .size(px(300.))
            }
        }

        cx.update(crate::init);
        let ran = Rc::new(Cell::new(false));
        let (_, cx) = cx.add_window_view(|_, _| Harness { ran: ran.clone() });
        cx.update(crate::test_redraw);
        assert!(ran.get());
    }

    /// A scale prepared at one width never answers for another, so hit testing
    /// and painting at a new width match a chart that was never prepared.
    #[gpui::test]
    fn a_prepared_x_scale_serves_only_its_width(cx: &mut TestAppContext) {
        struct Harness {
            ran: Rc<Cell<bool>>,
        }
        impl Render for Harness {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let ran = self.ran.clone();
                canvas(
                    move |_, window, cx| {
                        let unused = || Rc::new(Cell::new(0));
                        let narrow = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));
                        let wide = Bounds::new(point(px(0.), px(0.)), size(px(300.), px(100.)));
                        let cursor = point(px(90.), px(10.));
                        let mut prepared = chart(unused());
                        prepared.prepaint(narrow, window, cx);
                        let hit = |chart: &Chart, bounds| {
                            chart
                                .tooltip_state(cursor, bounds, cx)
                                .map(|state| (state.index, state.cross_line))
                        };

                        // Lay the narrow scale out first, so a stale one would be at hand.
                        let at_narrow = hit(&prepared, narrow);
                        let at_wide = hit(&prepared, wide);
                        assert_ne!(at_narrow, at_wide);
                        assert_eq!(at_wide, hit(&chart(unused()), wide));
                        (prepared, wide)
                    },
                    move |_, (mut prepared, wide), window, cx| {
                        prepared.paint(wide, window, cx);
                        assert!(prepared.frame_x_scale.is_none());
                        ran.set(true);
                    },
                )
                .size(px(300.))
            }
        }

        cx.update(crate::init);
        let ran = Rc::new(Cell::new(false));
        let (_, cx) = cx.add_window_view(|_, _| Harness { ran: ran.clone() });
        cx.update(crate::test_redraw);
        assert!(ran.get());
    }
}
