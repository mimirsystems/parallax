#[cfg(test)]
mod tests {
    use super::*;

    use gpui::{
        Context, ParentElement as _, TestAppContext, VisualTestContext, prelude::FluentBuilder as _,
    };

    struct VirtualListHarness {
        axis: Axis,
        item_sizes: Rc<Vec<Size<Pixels>>>,
        scroll_handle: VirtualListScrollHandle,
        visible_ranges: Rc<RefCell<Vec<Range<usize>>>>,
    }

    impl Render for VirtualListHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let item_sizes = self.item_sizes.clone();
            let visible_ranges = self.visible_ranges.clone();
            virtual_list(
                cx.entity(),
                "virtual-list-test",
                self.axis,
                self.item_sizes.clone(),
                move |_, visible_range, _, _| {
                    visible_ranges.borrow_mut().push(visible_range.clone());
                    visible_range
                        .map(|ix| div().w(item_sizes[ix].width).h(item_sizes[ix].height))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll_handle)
            .w(px(60.))
            .h(px(60.))
        }
    }

    fn exercise_axis(cx: &mut TestAppContext, axis: Axis) {
        let item_size = match axis {
            Axis::Horizontal => size(px(20.), px(10.)),
            Axis::Vertical => size(px(10.), px(20.)),
        };
        let item_sizes = Rc::new(vec![item_size; 20]);
        let scroll_handle = VirtualListScrollHandle::new();
        let visible_ranges = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let item_sizes = item_sizes.clone();
            let scroll_handle = scroll_handle.clone();
            let visible_ranges = visible_ranges.clone();
            move |_, _| VirtualListHarness {
                axis,
                item_sizes,
                scroll_handle,
                visible_ranges,
            }
        });

        cx.update(|window, cx| window.draw(cx).clear(cx));
        let initial_range = visible_ranges.borrow().last().cloned().unwrap();
        assert_eq!(initial_range.start, 0);
        assert!(initial_range.end < item_sizes.len());

        scroll_handle.scroll_to_item(12, ScrollStrategy::Top);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let scrolled_range = visible_ranges.borrow().last().cloned().unwrap();
        assert!(scrolled_range.contains(&12));
        match axis {
            Axis::Horizontal => assert!(scroll_handle.offset().x < px(0.)),
            Axis::Vertical => assert!(scroll_handle.offset().y < px(0.)),
        }
    }

    fn layout(sizes: &[f32]) -> (Vec<Pixels>, Vec<Pixels>) {
        let sizes: Vec<Pixels> = sizes.iter().map(|size| px(*size)).collect();
        let origins = sizes
            .iter()
            .scan(px(0.), |cumulative, size| {
                let origin = *cumulative;
                *cumulative += *size;
                Some(origin)
            })
            .collect();
        (origins, sizes)
    }

    #[test]
    fn visible_range_starts_at_the_first_item_crossing_the_viewport() {
        let (origins, sizes) = layout(&[20.; 10]);
        assert_eq!(visible_range(&origins, &sizes, px(0.)..px(60.)), 0..4);
        assert_eq!(visible_range(&origins, &sizes, px(50.)..px(110.)), 2..7);
    }

    #[test]
    fn visible_range_overdraws_one_item_past_the_viewport_but_not_past_the_end() {
        let (origins, sizes) = layout(&[20.; 10]);
        assert_eq!(visible_range(&origins, &sizes, px(150.)..px(210.)), 7..10);
        assert_eq!(visible_range(&origins, &sizes, px(0.)..px(500.)), 0..10);
    }

    #[test]
    fn visible_range_handles_uneven_sizes() {
        let (origins, sizes) = layout(&[10., 30., 5., 50.]);
        assert_eq!(visible_range(&origins, &sizes, px(12.)..px(44.)), 1..4);
        assert_eq!(visible_range(&origins, &sizes, px(45.)..px(50.)), 3..4);
    }

    #[test]
    fn visible_range_is_empty_without_items_or_past_the_content() {
        let (origins, sizes) = layout(&[]);
        assert_eq!(visible_range(&origins, &sizes, px(0.)..px(60.)), 0..0);
        let (origins, sizes) = layout(&[20.; 10]);
        assert!(visible_range(&origins, &sizes, px(300.)..px(360.)).is_empty());
    }

    #[gpui::test]
    fn vertical_visible_range_and_deferred_scroll_are_preserved(cx: &mut TestAppContext) {
        exercise_axis(cx, Axis::Vertical);
    }

    #[gpui::test]
    fn scroll_to_bottom_lands_on_the_last_item_drawn_next(cx: &mut TestAppContext) {
        let visible_ranges = Rc::new(RefCell::new(Vec::new()));
        let scroll_handle = VirtualListScrollHandle::new();
        // Before the first frame the handle has not seen any items yet.
        scroll_handle.scroll_to_bottom();
        let (view, cx) = cx.add_window_view({
            let visible_ranges = visible_ranges.clone();
            let scroll_handle = scroll_handle.clone();
            move |_, _| VirtualListHarness {
                axis: Axis::Vertical,
                item_sizes: Rc::new(vec![size(px(10.), px(20.)); 20]),
                scroll_handle,
                visible_ranges,
            }
        });

        cx.update(|window, cx| window.draw(cx).clear(cx));
        let range = visible_ranges.borrow().last().cloned().unwrap();
        assert!(range.contains(&19), "last item visible, got {range:?}");

        // Append items and scroll before they are drawn.
        cx.update(|window, cx| {
            view.update(cx, |harness, cx| {
                harness.item_sizes = Rc::new(vec![size(px(10.), px(20.)); 30]);
                harness.scroll_handle.scroll_to_bottom();
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        let range = visible_ranges.borrow().last().cloned().unwrap();
        assert!(
            range.contains(&29),
            "appended last item visible, got {range:?}"
        );
    }

    #[gpui::test]
    fn horizontal_visible_range_and_deferred_scroll_are_preserved(cx: &mut TestAppContext) {
        exercise_axis(cx, Axis::Horizontal);
    }

    /// Three 30 by 10 items, laid out along `axis` with `gap` between them.
    struct GeometryHarness {
        axis: Axis,
        gap: Pixels,
    }

    impl Render for GeometryHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            virtual_list(
                cx.entity(),
                "virtual-list-geometry",
                self.axis,
                Rc::new(vec![size(px(30.), px(10.)); 3]),
                |_, visible_range, _, _| {
                    visible_range
                        .map(|ix| {
                            div()
                                .w(px(30.))
                                .h(px(10.))
                                .debug_selector(move || format!("geometry-item-{ix}"))
                        })
                        .collect::<Vec<_>>()
                },
            )
            .gap(self.gap)
            .w(px(120.))
            .h(px(100.))
        }
    }

    /// Where the second item sits relative to the first.
    fn second_item_offset(cx: &mut VisualTestContext) -> Point<Pixels> {
        let first = cx.debug_bounds("geometry-item-0").unwrap().origin;
        let second = cx.debug_bounds("geometry-item-1").unwrap().origin;
        second - first
    }

    /// Three items with fractional heights and gap.
    struct FractionalHarness;

    impl Render for FractionalHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            virtual_list(
                cx.entity(),
                "virtual-list-geometry",
                Axis::Vertical,
                Rc::new(vec![size(px(30.), px(10.3)); 3]),
                |_, visible_range, _, _| {
                    visible_range
                        .map(|ix| {
                            div()
                                .w(px(30.))
                                .h(px(10.3))
                                .debug_selector(move || format!("geometry-item-{ix}"))
                        })
                        .collect::<Vec<_>>()
                },
            )
            .gap(px(0.4))
            .w(px(120.))
            .h(px(100.))
        }
    }

    #[gpui::test]
    fn fractional_item_sizes_are_snapped_to_device_pixels(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| FractionalHarness);
        for scale_factor in [2., 1.5] {
            cx.simulate_scale_factor_change(scale_factor);
            let expected = cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                window.pixel_snap(px(10.3)) + window.pixel_snap(px(0.4))
            });
            let offset = second_item_offset(cx).y;
            assert_eq!(offset, expected, "at scale factor {scale_factor}");
            assert_eq!(f32::from(offset * scale_factor).fract(), 0.);
            let first = cx.debug_bounds("geometry-item-0").unwrap().origin;
            let third = cx.debug_bounds("geometry-item-2").unwrap().origin;
            assert_eq!(third.y - first.y, offset * 2., "rows are evenly spaced");
        }
    }

    #[gpui::test]
    fn changing_the_gap_moves_the_items(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| GeometryHarness {
            axis: Axis::Vertical,
            gap: px(0.),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(second_item_offset(cx), point(px(0.), px(10.)));

        cx.update(|window, cx| {
            view.update(cx, |harness, cx| {
                harness.gap = px(20.);
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        assert_eq!(second_item_offset(cx), point(px(0.), px(30.)));
    }

    #[gpui::test]
    fn changing_the_axis_moves_the_items(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| GeometryHarness {
            axis: Axis::Vertical,
            gap: px(0.),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(second_item_offset(cx), point(px(0.), px(10.)));

        cx.update(|window, cx| {
            view.update(cx, |harness, cx| {
                harness.axis = Axis::Horizontal;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        assert_eq!(second_item_offset(cx), point(px(30.), px(0.)));
    }

    /// Ten 10px rows with `gap` between them, in a 120 by 100 viewport.
    struct GapHarness {
        gap: Pixels,
        scroll_handle: VirtualListScrollHandle,
    }

    impl Render for GapHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            virtual_list(
                cx.entity(),
                "virtual-list-gap",
                Axis::Vertical,
                Rc::new(vec![size(px(30.), px(10.)); 10]),
                |_, visible_range, _, _| {
                    visible_range
                        .map(|ix| {
                            div()
                                .w(px(30.))
                                .h(px(10.))
                                .debug_selector(move || format!("gap-item-{ix}"))
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll_handle)
            .gap(self.gap)
            .w(px(120.))
            .h(px(100.))
        }
    }

    #[gpui::test]
    fn scroll_to_item_aligns_the_item_not_the_gap_after_it(cx: &mut TestAppContext) {
        let scroll_handle = VirtualListScrollHandle::new();
        let (view, cx) = cx.add_window_view({
            let scroll_handle = scroll_handle.clone();
            move |_, _| GapHarness {
                gap: px(20.),
                scroll_handle,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        // Bottom puts the item bottom edge on the viewport bottom, not the
        // bottom of the gap that follows it.
        cx.update(|window, cx| {
            view.update(cx, |_, cx| {
                scroll_handle.scroll_to_item(5, ScrollStrategy::Bottom);
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        assert_eq!(cx.debug_bounds("gap-item-5").unwrap().bottom(), px(100.));

        // Center puts the item middle on the viewport middle.
        cx.update(|window, cx| {
            view.update(cx, |_, cx| {
                scroll_handle.scroll_to_item(5, ScrollStrategy::Center);
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        assert_eq!(cx.debug_bounds("gap-item-5").unwrap().center().y, px(50.));
    }

    #[gpui::test]
    fn a_horizontal_list_infers_its_height_from_its_items(cx: &mut TestAppContext) {
        struct InferHarness;

        impl Render for InferHarness {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .w(px(120.))
                    .child(
                        virtual_list(
                            cx.entity(),
                            "virtual-list-infer",
                            Axis::Horizontal,
                            Rc::new(vec![size(px(30.), px(10.)); 3]),
                            |_, visible_range, _, _| {
                                visible_range
                                    .map(|_| div().w(px(30.)).h(px(10.)))
                                    .collect::<Vec<_>>()
                            },
                        )
                        .with_sizing_behavior(ListSizingBehavior::Infer)
                        .w(px(120.))
                        .h_auto()
                        .flex_none(),
                    )
                    .child(div().size(px(1.)).debug_selector(|| "after-list".into()))
            }
        }

        let (_, cx) = cx.add_window_view(|_, _| InferHarness);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        // The list is as tall as its items, not as wide as itself.
        assert_eq!(cx.debug_bounds("after-list").unwrap().top(), px(10.));
    }

    #[gpui::test]
    fn empty_list_draws_without_requesting_items(cx: &mut TestAppContext) {
        let visible_ranges = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let visible_ranges = visible_ranges.clone();
            move |_, _| VirtualListHarness {
                axis: Axis::Vertical,
                item_sizes: Rc::new(Vec::new()),
                scroll_handle: VirtualListScrollHandle::new(),
                visible_ranges,
            }
        });

        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(visible_ranges.borrow().is_empty());
    }

    /// A 100px list 100px down a 300px page in a `ScrollBounce`, as
    /// `Scrollable` builds it; `own_bounce` wraps the list in a bounce of its
    /// own, as `List` and `Command` do, and makes both bounce on every
    /// platform (bounce is off by default on Linux and Windows).
    struct PageHarness {
        page: ScrollHandle,
        list: VirtualListScrollHandle,
        axis: Axis,
        own_bounce: bool,
        /// The list fills the page's viewport, with more content below.
        fills_page: bool,
    }

    impl Render for PageHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let list = virtual_list(
                cx.entity(),
                "page-list",
                self.axis,
                Rc::new(vec![size(px(20.), px(20.)); 40]),
                |_, range, _, _| {
                    range
                        .map(|_| div().w(px(20.)).h(px(20.)))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.list)
            .w(px(if self.fills_page { 200. } else { 100. }))
            .h(px(if self.fills_page { 300. } else { 100. }));
            let list = if self.own_bounce {
                crate::ScrollBounce::new("list-bounce", &self.list, list)
                    .enabled(true)
                    .into_any_element()
            } else {
                list.into_any_element()
            };
            crate::ScrollBounce::new(
                "page",
                &self.page,
                div()
                    .id("page-viewport")
                    .w(px(200.))
                    .h(px(300.))
                    .overflow_y_scroll()
                    .track_scroll(&self.page)
                    .when(!self.fills_page, |page| {
                        page.child(div().h(px(100.)).w_full())
                    })
                    .child(list)
                    .child(div().h(px(600.)).w_full()),
            )
            .enabled(self.own_bounce || crate::ScrollBounce::enabled_by_default())
        }
    }

    fn wheel_over_list(
        axis: Axis,
        own_bounce: bool,
        fills_page: bool,
        delta: Point<f32>,
        cx: &mut TestAppContext,
    ) -> (ScrollHandle, VirtualListScrollHandle) {
        let page = ScrollHandle::new();
        let list = VirtualListScrollHandle::new();
        let (_, cx) = cx.add_window_view({
            let (page, list) = (page.clone(), list.clone());
            move |_, _| PageHarness {
                page,
                list,
                axis,
                own_bounce,
                fills_page,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(50.), px(150.)),
            delta: gpui::ScrollDelta::Lines(delta),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (page, list)
    }

    #[gpui::test]
    fn the_wheel_over_a_list_in_a_scrolling_page_scrolls_only_the_list(cx: &mut TestAppContext) {
        let (page, list) = wheel_over_list(Axis::Vertical, false, false, point(0., -2.), cx);
        assert!(list.offset().y < px(0.), "the list scrolls");
        assert_eq!(page.offset().y, px(0.), "the page does not");
    }

    #[gpui::test]
    fn the_wheel_at_the_list_end_scrolls_the_page(cx: &mut TestAppContext) {
        let page = ScrollHandle::new();
        let list = VirtualListScrollHandle::new();
        let (_, cx) = cx.add_window_view({
            let (page, list) = (page.clone(), list.clone());
            move |_, _| PageHarness {
                page,
                list,
                axis: Axis::Vertical,
                own_bounce: false,
                fills_page: false,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let end = -list.max_offset().y;
        list.set_offset(point(px(0.), end));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(50.), px(150.)),
            delta: gpui::ScrollDelta::Lines(point(0., -2.)),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(list.offset().y, end, "the list stays at its end");
        assert!(page.offset().y < px(0.), "the page scrolls");
    }

    #[gpui::test]
    fn a_trackpad_past_a_bouncing_list_edge_still_moves_something(cx: &mut TestAppContext) {
        let page = ScrollHandle::new();
        let list = VirtualListScrollHandle::new();
        let (_, cx) = cx.add_window_view({
            let (page, list) = (page.clone(), list.clone());
            move |_, _| PageHarness {
                page,
                list,
                axis: Axis::Vertical,
                own_bounce: true,
                fills_page: false,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let list_origin = list.bounds().origin.y;
        let page_origin = page.bounds().origin.y;
        for phase in [gpui::TouchPhase::Started, gpui::TouchPhase::Moved] {
            cx.simulate_event(gpui::ScrollEvent {
                position: point(px(50.), px(150.)),
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(30.))),
                touch_phase: phase,
                ..Default::default()
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        // Both are at their top: the page around the list stretches.
        assert_eq!(list.offset().y, px(0.));
        assert!(page.bounds().origin.y > page_origin, "the page stretches");
        assert_eq!(
            list.bounds().origin.y - page.bounds().origin.y,
            list_origin - page_origin,
            "the list does not stretch inside the page"
        );
    }

    #[gpui::test]
    fn a_list_in_its_own_bounce_scrolls_once(cx: &mut TestAppContext) {
        let (page, list) = wheel_over_list(Axis::Vertical, true, false, point(0., -2.), cx);
        assert!(list.offset().y < px(0.), "the list's bounce scrolls it");
        assert_eq!(page.offset().y, px(0.), "the page does not");
    }

    #[gpui::test]
    fn a_vertical_wheel_over_a_horizontal_list_scrolls_the_page(cx: &mut TestAppContext) {
        let (page, list) = wheel_over_list(Axis::Horizontal, false, false, point(0., -2.), cx);
        assert_eq!(list.offset().x, px(0.));
        assert!(page.offset().y < px(0.), "the page scrolls");
    }

    #[gpui::test]
    fn a_list_filling_the_page_viewport_still_takes_the_wheel(cx: &mut TestAppContext) {
        let (page, list) = wheel_over_list(Axis::Vertical, false, true, point(0., -2.), cx);
        assert!(list.offset().y < px(0.), "the list scrolls");
        assert_eq!(page.offset().y, px(0.), "the page does not");
    }
}
