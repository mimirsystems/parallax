#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use gpui::{
        App, AppContext as _, Axis, Context, InputEvent as _, InteractiveElement as _, IntoElement,
        Modifiers, MouseButton, ParentElement as _, Pixels, Render, Styled as _, TestAppContext,
        VisualTestContext, Window, div, point, prelude::FluentBuilder as _, px, size,
    };

    use super::{
        ResizableState, ResizeHandleContext, ResizeHandleState, h_resizable, resizable_panel,
        v_resizable,
    };

    struct MixedSizingHarness {
        width: Pixels,
    }

    impl Render for MixedSizingHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).h(px(100.)).child(
                h_resizable("mixed-sizing")
                    .child(
                        resizable_panel()
                            .size(px(240.))
                            .child(div().size_full().debug_selector(|| "fixed-sidebar".into())),
                    )
                    .child(
                        resizable_panel().child(
                            div()
                                .size_full()
                                .debug_selector(|| "flexible-content".into()),
                        ),
                    ),
            )
        }
    }

    #[gpui::test]
    fn mixed_sizing_is_stable_between_resize_and_followup_frame(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| MixedSizingHarness { width: px(800.) });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
        });
        let before = cx.debug_bounds("fixed-sidebar").unwrap().size.width;

        view.update(cx, |view, cx| {
            view.width = px(1200.);
            cx.notify();
        });
        cx.run_until_parked();
        let settled_frame = cx.debug_bounds("fixed-sidebar").unwrap().size.width;
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let followup_frame = cx.debug_bounds("fixed-sidebar").unwrap().size.width;

        // Resizable panels preserve their proportional sizing across a
        // container resize; the important invariant is that applying the
        // state on the follow-up frame does not move the divider again.
        assert_ne!(settled_frame, before);
        assert_eq!(followup_frame, settled_frame);
    }

    struct FixedPanelHarness {
        width: Pixels,
        fixed: bool,
        state: gpui::Entity<ResizableState>,
    }

    impl Render for FixedPanelHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).h(px(100.)).child(
                h_resizable("fixed-panel")
                    .with_state(&self.state)
                    .child(
                        resizable_panel()
                            .size(px(240.))
                            .size_range(px(100.)..px(480.))
                            .when(self.fixed, |panel| panel.fixed())
                            .child(div().size_full().debug_selector(|| "fp-sidebar".into())),
                    )
                    .child(
                        resizable_panel()
                            .size(px(400.))
                            .child(div().size_full().debug_selector(|| "fp-main".into())),
                    )
                    .child(
                        resizable_panel()
                            .child(div().size_full().debug_selector(|| "fp-aside".into())),
                    ),
            )
        }
    }

    /// A fixed panel keeps its size when the container resizes, the other
    /// panels share the rest in their proportions, and a container briefly
    /// too small for the fixed panel does not lose those proportions. A drag
    /// on another handle does not take space from it either.
    #[gpui::test]
    fn fixed_panel_keeps_its_size_across_a_container_resize(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (view, cx) = cx.add_window_view({
            let state = state.clone();
            move |_, _| FixedPanelHarness {
                width: px(840.),
                fixed: true,
                state,
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
        });
        let widths = |cx: &mut VisualTestContext| {
            ["fp-sidebar", "fp-main", "fp-aside"].map(|selector| {
                cx.debug_bounds(selector)
                    .expect("every panel must lay out")
                    .size
                    .width
            })
        };
        assert_eq!(widths(cx), [px(240.), px(400.), px(200.)]);

        for (width, expected) in [
            (px(1140.), Some([px(240.), px(600.), px(300.)])),
            (px(200.), None),
            (px(600.), Some([px(240.), px(240.), px(120.)])),
        ] {
            view.update(cx, |view, cx| {
                view.width = width;
                cx.notify();
            });
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(widths(cx)[0], px(240.), "{width:?}");
            if let Some(expected) = expected {
                assert_eq!(widths(cx), expected, "{width:?}");
            }
        }

        // Dragging the main panel below its minimum takes the rest from the
        // panel after it, not from the fixed sidebar before it.
        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.resize_panel(1, px(50.), window, cx));
            window.draw(cx).clear(cx);
        });
        assert_eq!(widths(cx), [px(240.), px(100.), px(260.)]);

        // Its own handle still resizes the fixed sidebar, and it keeps the
        // new width when the container resizes again.
        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.resize_panel(0, px(300.), window, cx));
            window.draw(cx).clear(cx);
        });
        assert_eq!(widths(cx), [px(300.), px(100.), px(200.)]);
        view.update(cx, |view, cx| {
            view.width = px(900.);
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(widths(cx)[0], px(300.));
    }

    /// A panel made fixed after its first frame, while its bounds stay the
    /// same, keeps its size on the next container resize.
    #[gpui::test]
    fn panel_made_fixed_in_place_keeps_its_size_across_a_container_resize(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (view, cx) = cx.add_window_view(move |_, _| FixedPanelHarness {
            width: px(840.),
            fixed: false,
            state,
        });
        let draw = |cx: &mut VisualTestContext, update: fn(&mut FixedPanelHarness)| {
            view.update(cx, |view, cx| {
                update(view);
                cx.notify();
            });
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx, |_| {});
        draw(cx, |view| view.fixed = true);
        draw(cx, |view| view.width = px(1140.));

        let sidebar = cx
            .debug_bounds("fp-sidebar")
            .expect("the sidebar must lay out");
        assert_eq!(sidebar.size.width, px(240.));
    }

    struct CallerStateHarness {
        width: Pixels,
        state: gpui::Entity<ResizableState>,
    }

    impl Render for CallerStateHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(self.width).h(px(100.)).child(
                h_resizable("caller-state")
                    .with_state(&self.state)
                    .child(
                        resizable_panel()
                            .size(px(240.))
                            .child(div().size_full().debug_selector(|| "cs-sidebar".into())),
                    )
                    .child(resizable_panel().child(div().size_full())),
            )
        }
    }

    /// A group whose state the caller owns (`with_state`, as the dock does)
    /// has no `use_keyed_state` observer behind it, so the settling frame has
    /// to be scheduled by the deferred notify rather than by that observer.
    #[gpui::test]
    fn caller_owned_state_settles_on_the_same_frame(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (view, cx) = cx.add_window_view(move |_, _| CallerStateHarness {
            width: px(800.),
            state,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
        });

        view.update(cx, |view, cx| {
            view.width = px(1200.);
            cx.notify();
        });
        cx.run_until_parked();
        let settled = cx.debug_bounds("cs-sidebar").unwrap().size.width;
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let followup = cx.debug_bounds("cs-sidebar").unwrap().size.width;

        assert_eq!(followup, settled, "settling frame must not be pending");
    }

    struct ResizableHarness {
        state: gpui::Entity<ResizableState>,
        resizes: Rc<Cell<usize>>,
    }

    impl Render for ResizableHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(400.)).h(px(100.)).child(
                h_resizable("resizable")
                    .with_state(&self.state)
                    .on_resize({
                        let resizes = self.resizes.clone();
                        move |_, _, _| resizes.set(resizes.get() + 1)
                    })
                    .child(
                        resizable_panel()
                            .size(px(150.))
                            .child(div().size_full().debug_selector(|| "first-panel".into())),
                    )
                    .child(
                        resizable_panel()
                            .size(px(250.))
                            .child(div().size_full().debug_selector(|| "second-panel".into())),
                    ),
            )
        }
    }

    fn harness(
        cx: &mut TestAppContext,
    ) -> (
        &mut VisualTestContext,
        gpui::Entity<ResizableState>,
        Rc<Cell<usize>>,
    ) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let resizes = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let state = state.clone();
            let resizes = resizes.clone();
            move |_, _| ResizableHarness { state, resizes }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, state, resizes)
    }

    /// A view reading a [`ResizableState`], counting its renders.
    #[cfg(feature = "gpui-fast")]
    struct StateReader {
        state: gpui::Entity<ResizableState>,
        renders: Rc<Cell<usize>>,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for StateReader {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let _ = self.state.read(cx).sizes.len();
            div()
        }
    }

    /// Panels beside a [`StateReader`] of their state.
    #[cfg(feature = "gpui-fast")]
    struct ReaderBesidePanels {
        state: gpui::Entity<ResizableState>,
        reader: gpui::Entity<StateReader>,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for ReaderBesidePanels {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(800.))
                .h(px(100.))
                .child(self.reader.clone())
                .child(
                    h_resizable("reader-panels")
                        .with_state(&self.state)
                        .child(resizable_panel().size(px(240.)).child(div().size_full()))
                        .child(resizable_panel().child(div().size_full())),
                )
        }
    }

    /// Drawing panels again at the bounds they had changes nothing in their
    /// state: a view reading it, beside them in a view drawn again, is not
    /// built again for it.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn redrawing_panels_where_they_were_leaves_their_readers_retained(cx: &mut TestAppContext) {
        let renders = Rc::new(Cell::new(0));
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (view, cx) = cx.add_window_view({
            let state = state.clone();
            let renders = renders.clone();
            move |_, cx| ReaderBesidePanels {
                state: state.clone(),
                reader: cx.new(|_| StateReader { state, renders }),
            }
        });
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
        let before = renders.get();
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
        assert_eq!(renders.get(), before, "the reader rendered again");
    }

    /// A panel laid out at exactly the minimum panel size has been
    /// measured: the minimum is also the placeholder of a panel that has
    /// never been laid out, so the two used to be indistinguishable. The
    /// panel then looked fresh on every frame: its bounds were re-adopted
    /// as its preference and the state was marked changed each time,
    /// rebuilding every view that read it.
    #[gpui::test]
    fn a_panel_measured_at_the_minimum_reports_no_change_for_the_same_bounds(
        cx: &mut TestAppContext,
    ) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.bounds.size = size(px(100.), px(100.));
                state.sync_panels_count(Axis::Horizontal, 1, cx);
                let bounds = gpui::Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(100.), px(100.)),
                };
                let size_range = px(100.)..Pixels::MAX;

                // The first measure is adopted: the placeholder is not a size.
                assert!(state.panel_size_changes(0, bounds, &size_range, false));
                state.update_panel_size(0, bounds, size_range.clone(), false, cx);
                assert_eq!(state.panels[0].size, Some(px(100.)));

                // The same bounds on the next frame change nothing, also
                // though the panel is exactly at the minimum.
                assert!(
                    !state.panel_size_changes(0, bounds, &size_range, false),
                    "a measured panel at the minimum reported a change again"
                );
            });
        });
    }

    #[gpui::test]
    fn dynamic_panel_lifecycle_is_owned_by_resizable_state(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));

        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.bounds.size = size(px(400.), px(100.));
                state.panels.push(Default::default());
                state.sizes.push(px(400.));
                state.insert_panel(Some(px(200.)), None, cx);
                assert_eq!(state.sizes(), &vec![px(200.), px(200.)]);

                state.reset_panel(0, cx);
                assert_eq!(state.sizes(), &vec![px(200.), px(200.)]);

                state.remove_panel(0, cx);
                assert_eq!(state.sizes(), &vec![px(400.)]);

                state.clear();
                assert!(state.sizes().is_empty());
            });
        });
    }

    #[gpui::test]
    fn group_measures_panels_and_programmatic_resize_uses_drag_rules(cx: &mut TestAppContext) {
        let (cx, state, _) = harness(cx);
        let first = cx.debug_bounds("first-panel").unwrap();
        let second = cx.debug_bounds("second-panel").unwrap();
        assert_eq!(first.size.width + second.size.width, px(400.));

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.resize_panel(0, px(220.), window, cx);
            });
            window.draw(cx).clear(cx);
        });

        state.read_with(cx, |state, _| {
            assert_eq!(state.sizes(), &vec![px(220.), px(180.)]);
        });
    }

    #[gpui::test]
    fn resizing_uses_measured_sizes_and_respects_both_limits(cx: &mut TestAppContext) {
        let (cx, state, _) = harness(cx);
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                let first = state.panels[0].bounds.size.width;
                let second = state.panels[1].bounds.size.width;
                state.sizes[0] = first - px(20.);
                state.panels[0].size_range.start = first - px(30.);
                state.panels[1].size_range.end = second + px(10.);
                state.resize_panel_at_handle(0, first - px(50.), window, cx);
                assert_eq!(state.sizes.as_slice(), &[first - px(10.), second + px(10.)]);

                state.panels[1].size_range.end = second + px(60.);
                state.resize_panel_at_handle(0, first - px(50.), window, cx);
                assert_eq!(state.sizes.as_slice(), &[first - px(30.), second + px(30.)]);
            });
        });
    }

    #[gpui::test]
    fn hiding_a_panel_preserves_its_slot_and_preferred_size(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                // Wide enough for the panel inserted below, so revealing the
                // hidden one does not have to shrink anything to fit.
                state.bounds.size = size(px(700.), px(100.));
                state.sync_panels_count(Axis::Horizontal, 3, cx);
                state.adopt_sizes(&[Some(px(200.)); 3], cx);

                state.sync_panel_visibility([true, false, true].into_iter(), cx);
                assert_eq!(state.sizes.as_slice(), &[px(200.), px(0.), px(200.)]);
                assert_eq!(state.next_visible_panel(0), Some(2));
                assert_eq!(state.previous_visible_panel(2), Some(0));

                state.insert_panel(Some(px(100.)), None, cx);
                state.sync_panel_visibility([true; 4].into_iter(), cx);
                assert_eq!(state.sizes[1], px(200.));
                assert_eq!(state.next_visible_panel(0), Some(1));
            });
        });
    }

    #[gpui::test]
    fn revealing_a_panel_restores_the_split_after_the_container_was_measured(
        cx: &mut TestAppContext,
    ) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.sync_panels_count(Axis::Vertical, 2, cx);
                state.adopt_sizes(&[Some(px(405.)), Some(px(405.))], cx);

                // The second panel starts hidden, so the first one fills the
                // container when it is measured for the first time.
                state.sync_panel_visibility([true, false].into_iter(), cx);
                state.bounds.size = size(px(300.), px(810.));
                state.adjust_to_container_size(cx);
                assert_eq!(state.sizes.as_slice(), &[px(810.), px(0.)]);
                assert_eq!(state.panels[0].size, Some(px(405.)));

                // Revealing it brings back the split it was given, instead of
                // leaving it no room next to the stretched first panel.
                state.sync_panel_visibility([true, true].into_iter(), cx);
                assert_eq!(state.sizes.as_slice(), &[px(405.), px(405.)]);
            });
        });
    }

    #[gpui::test]
    fn saving_while_a_panel_is_hidden_writes_the_split_it_will_return_to(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.sync_panels_count(Axis::Vertical, 2, cx);
                state.adopt_sizes(&[Some(px(405.)), Some(px(405.))], cx);
                state.sync_panel_visibility([true, false].into_iter(), cx);
                state.bounds.size = size(px(300.), px(810.));
                state.adjust_to_container_size(cx);
                assert_eq!(state.sizes.as_slice(), &[px(810.), px(0.)]);

                // The stretched first panel is not what a reload should restore.
                assert_eq!(state.layout_sizes(), vec![px(405.), px(405.)]);

                state.sync_panel_visibility([true, true].into_iter(), cx);
                assert_eq!(state.layout_sizes(), vec![px(405.), px(405.)]);
            });
        });
    }

    #[gpui::test]
    fn revealing_a_panel_fits_a_split_saved_from_stretched_sizes(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                // A layout saved while the second panel was hidden recorded the
                // first one at the full height of the container.
                state.sync_panels_count(Axis::Vertical, 2, cx);
                state.adopt_sizes(&[Some(px(810.)), Some(px(405.))], cx);
                state.sync_panel_visibility([true, false].into_iter(), cx);
                state.bounds.size = size(px(300.), px(810.));
                state.adjust_to_container_size(cx);

                // Revealing the second panel keeps the saved proportions but
                // fits them into the container, so it is not pushed out of view.
                state.sync_panel_visibility([true, true].into_iter(), cx);
                assert_eq!(state.sizes.as_slice(), &[px(540.), px(270.)]);
                assert_eq!(state.layout_sizes(), vec![px(540.), px(270.)]);
            });
        });
    }

    /// Three panels whose middle one can be hidden, at 200, 300 and 400px
    /// while all of them show. Over a hidden middle's space the first one
    /// grows with the last, up to the last's maximum, or, fixed, leaves all of
    /// it to the last.
    struct HiddenMiddleHarness {
        state: gpui::Entity<ResizableState>,
        first_fixed: bool,
        last_max: Pixels,
        middle_visible: bool,
    }

    impl Render for HiddenMiddleHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(900.)).h(px(100.)).child(
                h_resizable("hidden-middle")
                    .with_state(&self.state)
                    .child(
                        resizable_panel()
                            .size(px(200.))
                            .when(self.first_fixed, |panel| panel.fixed())
                            .child(div().size_full().debug_selector(|| "hm-first".into())),
                    )
                    .child(
                        resizable_panel()
                            .size(px(300.))
                            .visible(self.middle_visible)
                            .child(div().size_full().debug_selector(|| "hm-middle".into())),
                    )
                    .child(
                        resizable_panel()
                            .size_range(px(100.)..self.last_max)
                            .child(div().size_full().debug_selector(|| "hm-last".into())),
                    ),
            )
        }
    }

    fn hidden_middle(
        cx: &mut TestAppContext,
        first_fixed: bool,
        last_max: Pixels,
    ) -> (
        &mut VisualTestContext,
        gpui::Entity<HiddenMiddleHarness>,
        gpui::Entity<ResizableState>,
    ) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (view, cx) = cx.add_window_view({
            let state = state.clone();
            move |_, _| HiddenMiddleHarness {
                state,
                first_fixed,
                last_max,
                middle_visible: true,
            }
        });
        redraw(cx);
        redraw(cx);
        (cx, view, state)
    }

    fn redraw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn show_middle(
        view: &gpui::Entity<HiddenMiddleHarness>,
        visible: bool,
        cx: &mut VisualTestContext,
    ) {
        view.update(cx, |view, cx| {
            view.middle_visible = visible;
            cx.notify();
        });
        redraw(cx);
        redraw(cx);
    }

    fn widths<const N: usize>(
        cx: &mut VisualTestContext,
        selectors: [&'static str; N],
    ) -> [Pixels; N] {
        selectors.map(|selector| {
            cx.debug_bounds(selector)
                .expect("every shown panel must lay out")
                .size
                .width
        })
    }

    /// Press the handle at `edge`, move the pointer through `to` with no
    /// paint in between, and let go.
    fn drag_edge(cx: &mut VisualTestContext, edge: Pixels, to: &[Pixels]) {
        let at = |x: Pixels| point(x, px(50.));
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui::MouseDownEvent {
                    position: at(edge - px(2.)),
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            for &x in to {
                window.dispatch_event(
                    gpui::MouseMoveEvent {
                        position: at(x),
                        pressed_button: Some(MouseButton::Left),
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            window.dispatch_event(
                gpui::MouseUpEvent {
                    position: at(to.last().copied().unwrap_or(edge)),
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
        });
        redraw(cx);
    }

    /// While a panel is hidden, the panels beside it stand in for its space.
    /// A drag between them moves their preferred sizes by what it moved them,
    /// not to their stretched sizes, so the hidden panel comes back at its
    /// width, and they at theirs moved by the drags.
    #[gpui::test]
    fn dragging_while_a_panel_is_hidden_leaves_it_its_width(cx: &mut TestAppContext) {
        // The first and the last panel with the middle hidden, after the first
        // grows by 50px, then shrinks by 100px.
        for (first_fixed, grown, shrunk) in [
            (false, [px(400.), px(500.)], [px(300.), px(600.)]),
            (true, [px(250.), px(650.)], [px(150.), px(750.)]),
        ] {
            let (cx, view, _) = hidden_middle(cx, first_fixed, Pixels::MAX);
            show_middle(&view, false, cx);

            // Two moves before the next paint, then a drag after it.
            let edge = cx.debug_bounds("hm-last").unwrap().left();
            drag_edge(cx, edge, &[edge + px(20.), edge + px(50.)]);
            assert_eq!(
                widths(cx, ["hm-first", "hm-last"]),
                grown,
                "fixed: {first_fixed}"
            );
            drag_edge(cx, grown[0], &[grown[0] - px(100.)]);
            assert_eq!(
                widths(cx, ["hm-first", "hm-last"]),
                shrunk,
                "fixed: {first_fixed}"
            );

            show_middle(&view, true, cx);
            assert_eq!(
                widths(cx, ["hm-first", "hm-middle", "hm-last"]),
                [px(150.), px(300.), px(450.)],
                "fixed: {first_fixed}"
            );
        }
    }

    /// A drag while a panel is hidden lays the panels out where it put them,
    /// also where a limit holds one, and flex over the hidden panel's space
    /// would not put them there from their preferred sizes.
    #[gpui::test]
    fn dragging_while_a_panel_is_hidden_follows_the_pointer_at_a_limit(cx: &mut TestAppContext) {
        // Down to its minimum, the last panel gives the first more than its
        // own stretch over the hidden middle's space. Its preference stops at
        // its minimum, and leaves the middle less room.
        {
            let (cx, view, state) = hidden_middle(cx, false, Pixels::MAX);
            show_middle(&view, false, cx);
            let edge = cx.debug_bounds("hm-last").unwrap().left();
            drag_edge(cx, edge, &[px(700.)]);
            assert_eq!(widths(cx, ["hm-first", "hm-last"]), [px(700.), px(200.)]);
            state.read_with(cx, |state, _| {
                assert_eq!(state.layout_sizes(), vec![px(550.), px(300.), px(100.)]);
            });
        }

        // At its maximum, the last panel leaves the rest of the middle's
        // space to the first.
        let (cx, view, _) = hidden_middle(cx, false, px(500.));
        show_middle(&view, false, cx);
        let edge = cx.debug_bounds("hm-last").unwrap().left();
        drag_edge(cx, edge, &[edge + px(20.)]);
        assert_eq!(widths(cx, ["hm-first", "hm-last"]), [px(420.), px(480.)]);
        show_middle(&view, true, cx);
        assert_eq!(
            widths(cx, ["hm-first", "hm-middle", "hm-last"]),
            [px(220.), px(300.), px(380.)]
        );

        // Hidden again, the panels stretch from their preferred sizes, not
        // from where the drag laid them out.
        show_middle(&view, false, cx);
        assert_eq!(widths(cx, ["hm-first", "hm-last"]), [px(400.), px(500.)]);
    }

    /// A panel alone in standing in for a hidden one fills the same space
    /// whatever its preferred size, so a new preference, as the dock adopts
    /// one, leaves its bounds where they were. A drag after it moves the new
    /// preference, and a split adopted after the drag is laid out as adopted.
    #[gpui::test]
    fn dragging_while_a_panel_is_hidden_moves_the_preference_last_adopted(cx: &mut TestAppContext) {
        let (cx, view, state) = hidden_middle(cx, true, Pixels::MAX);
        show_middle(&view, false, cx);
        let adopt = |cx: &mut VisualTestContext| {
            state.update(cx, |state, cx| {
                state.adopt_sizes(&[Some(px(200.)), Some(px(300.)), Some(px(350.))], cx);
            });
            redraw(cx);
        };
        adopt(cx);

        let edge = cx.debug_bounds("hm-last").unwrap().left();
        drag_edge(cx, edge, &[edge + px(50.)]);
        state.read_with(cx, |state, _| {
            assert_eq!(state.layout_sizes(), vec![px(250.), px(300.), px(300.)]);
        });

        adopt(cx);
        assert_eq!(widths(cx, ["hm-first", "hm-last"]), [px(200.), px(700.)]);
    }

    #[gpui::test]
    fn dragging_the_handle_resizes_and_emits_once(cx: &mut TestAppContext) {
        let (cx, state, resizes) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();
        assert!(!state.read_with(cx, |state, _| state.is_resizing()));

        cx.simulate_mouse_down(
            point(boundary - px(2.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(boundary + px(10.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(px(220.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        assert!(state.read_with(cx, |state, _| state.is_resizing()));
        cx.simulate_mouse_up(
            point(px(220.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );

        state.read_with(cx, |state, _| {
            assert_eq!(state.sizes(), &vec![px(220.), px(180.)]);
            assert!(!state.is_resizing());
        });
        assert_eq!(resizes.get(), 1);
    }

    #[gpui::test]
    fn dragging_before_the_next_paint_resizes_and_emits_once(cx: &mut TestAppContext) {
        let (cx, state, resizes) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();

        // Dispatch the whole gesture in one update. The simulation helpers
        // allow a paint between events and hide stale listener state.
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui::MouseDownEvent {
                    position: point(boundary - px(2.), px(50.)),
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            for x in [boundary + px(10.), px(220.)] {
                window.dispatch_event(
                    gpui::MouseMoveEvent {
                        position: point(x, px(50.)),
                        pressed_button: Some(MouseButton::Left),
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            assert_eq!(state.read(cx).resizing_panel_ix, Some(0));
            assert_eq!(state.read(cx).sizes(), &vec![px(220.), px(180.)]);
            assert_eq!(resizes.get(), 0);

            // Repeated release and subsequent movement must not reuse the
            // active index from the gesture that just finished.
            for _ in 0..2 {
                window.dispatch_event(
                    gpui::MouseUpEvent {
                        position: point(px(220.), px(50.)),
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            window.dispatch_event(
                gpui::MouseMoveEvent {
                    position: point(px(260.), px(50.)),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(state.read(cx).resizing_panel_ix, None);
            assert_eq!(state.read(cx).sizes(), &vec![px(220.), px(180.)]);
            assert_eq!(resizes.get(), 1);
        });
    }

    #[gpui::test]
    fn cancelled_drag_does_not_reuse_the_painted_index(cx: &mut TestAppContext) {
        let (cx, state, resizes) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();
        cx.simulate_mouse_down(
            point(boundary - px(2.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(boundary + px(10.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.update(|window, cx| {
            assert_eq!(state.read(cx).resizing_panel_ix, Some(0));
            window.draw(cx).clear(cx);
            state.update(cx, |state, cx| state.resize_panel(0, px(210.), window, cx));
            cx.stop_active_drag(window);
            assert_eq!(state.read(cx).resizing_panel_ix, None);

            // Cancel after painting the active index, then deliver queued
            // events without replacing that frame's listeners.
            window.dispatch_event(
                gpui::MouseMoveEvent {
                    position: point(px(260.), px(50.)),
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui::MouseUpEvent {
                    position: point(px(260.), px(50.)),
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(state.read(cx).sizes(), &vec![px(210.), px(190.)]);
            assert_eq!(state.read(cx).resizing_panel_ix, None);
            assert_eq!(resizes.get(), 0);
        });
    }

    #[gpui::test]
    fn clearing_mid_drag_stops_resizing(cx: &mut TestAppContext) {
        let (cx, state, _) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();
        cx.simulate_mouse_down(
            point(boundary - px(2.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(boundary + px(10.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        assert!(state.read_with(cx, |state, _| state.is_resizing()));

        state.update(cx, |state, _| state.clear());
        assert!(!state.read_with(cx, |state, _| state.is_resizing()));
    }

    #[gpui::test]
    fn losing_the_button_or_leaving_the_window_ends_the_drag(cx: &mut TestAppContext) {
        for exit in [false, true] {
            let (cx, state, resizes) = harness(cx);
            let edge = cx.debug_bounds("second-panel").unwrap().left();
            let at = |x| point(x, px(50.));
            cx.simulate_mouse_down(at(edge - px(2.)), MouseButton::Left, Modifiers::default());
            cx.simulate_mouse_move(at(px(220.)), Some(MouseButton::Left), Modifiers::default());
            redraw(cx);
            assert!(cx.update(|_, cx| cx.has_active_drag()));
            assert_eq!(
                widths(cx, ["first-panel", "second-panel"]),
                [px(220.), px(180.)]
            );

            if exit {
                cx.simulate_event(gpui::MouseExitEvent::default());
            } else {
                cx.simulate_mouse_move(at(px(260.)), None, Modifiers::default());
            }
            redraw(cx);
            assert!(!cx.update(|_, cx| cx.has_active_drag()));
            state.read_with(cx, |state, _| {
                assert!(!state.is_resizing());
                assert_eq!(state.sizes(), &vec![px(220.), px(180.)]);
            });
            assert_eq!(resizes.get(), 1);
        }
    }

    #[gpui::test]
    fn stopping_the_drag_ends_resizing(cx: &mut TestAppContext) {
        let (cx, state, resizes) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();
        cx.simulate_mouse_down(
            point(boundary - px(2.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(px(220.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        assert!(state.read_with(cx, |state, _| state.is_resizing()));

        // No mouse up follows a cancelled drag.
        cx.update(|window, cx| {
            cx.stop_active_drag(window);
            window.draw(cx).clear(cx);
        });
        let sizes = state.read_with(cx, |state, _| {
            assert!(!state.is_resizing());
            state.sizes().clone()
        });
        assert_eq!(resizes.get(), 1);

        // Moving the mouse afterwards no longer resizes.
        cx.simulate_mouse_move(
            point(px(260.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        assert_eq!(state.read_with(cx, |state, _| state.sizes().clone()), sizes);
        assert_eq!(resizes.get(), 1);
    }

    /// Reports every state its divider is rendered in, so a drag can be watched
    /// from outside the handle.
    ///
    /// `covered` lays an occluding overlay over the whole group after it, the
    /// way a sheet's backdrop or a toast would sit over a dock.
    struct HandleStateHarness {
        seen: Rc<RefCell<Vec<ResizeHandleState>>>,
        covered: bool,
    }

    impl Render for HandleStateHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let seen = self.seen.clone();
            div()
                .relative()
                .w(px(400.))
                .h(px(100.))
                .child(
                    h_resizable("handle-state")
                        .with_handle_appearance(Rc::new(
                            move |handle: &ResizeHandleContext, _: &mut Window, _: &mut App| {
                                let mut seen = seen.borrow_mut();
                                if seen.last() != Some(&handle.state()) {
                                    seen.push(handle.state());
                                }
                                // Nothing painted: this renderer is here to watch.
                                None
                            },
                        ))
                        .child(resizable_panel().size(px(150.)).child(div().size_full()))
                        .child(
                            resizable_panel()
                                .size(px(250.))
                                .child(div().size_full().debug_selector(|| "hs-second".into())),
                        ),
                )
                .when(self.covered, |this| {
                    this.child(div().absolute().inset_0().occlude())
                })
        }
    }

    /// A handle under something else does not answer the pointer.
    ///
    /// The listeners used to test the pointer against the handle's bounds,
    /// which read true through anything painted over it: a divider under a
    /// sheet's backdrop lit up as the pointer crossed where it lay, and a
    /// press there counted as a press on the handle. They ask the hitbox now,
    /// and an occluding element in front of it answers for it.
    #[gpui::test]
    fn a_covered_handle_stays_idle(cx: &mut TestAppContext) {
        let seen: Rc<RefCell<Vec<ResizeHandleState>>> = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let seen = seen.clone();
            move |_, _| HandleStateHarness {
                seen,
                covered: true,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let boundary = cx.debug_bounds("hs-second").unwrap().left();
        let on_handle = point(boundary - px(2.), px(50.));
        let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

        cx.simulate_mouse_move(on_handle, None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(on_handle, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_up(on_handle, MouseButton::Left, Modifiers::default());
        draw(cx);

        assert_eq!(*seen.borrow(), vec![ResizeHandleState::Idle]);
    }

    #[gpui::test]
    fn a_handle_reports_the_press_and_the_drag_to_its_renderer(cx: &mut TestAppContext) {
        let seen: Rc<RefCell<Vec<ResizeHandleState>>> = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let seen = seen.clone();
            move |_, _| HandleStateHarness {
                seen,
                covered: false,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let boundary = cx.debug_bounds("hs-second").unwrap().left();
        let on_handle = point(boundary - px(2.), px(50.));
        let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

        cx.simulate_mouse_move(on_handle, None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(on_handle, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(
            point(px(260.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_up(
            point(px(390.), px(90.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);

        // Every one of these frames used to render `Idle`: the listeners wrote
        // their progress into a copy of the handle's state, so no renderer ever
        // saw a press, and `is_active` never once read true.
        assert_eq!(
            *seen.borrow(),
            vec![
                ResizeHandleState::Idle,
                ResizeHandleState::Hovered,
                ResizeHandleState::Pressed,
                ResizeHandleState::Dragging,
                ResizeHandleState::Idle,
            ]
        );
    }

    struct SizedGroupHarness;

    impl Render for SizedGroupHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(400.))
                .h(px(100.))
                .child(
                    h_resizable("sized-resizable").size(px(40.)).child(
                        resizable_panel()
                            .child(div().size_full().debug_selector(|| "sized-panel".into())),
                    ),
                )
        }
    }

    #[gpui::test]
    fn a_group_size_binds_the_cross_axis(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SizedGroupHarness);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let panel = cx.debug_bounds("sized-panel").unwrap();
        assert_eq!(panel.size.width, px(400.));
        assert_eq!(panel.size.height, px(40.));
    }

    #[gpui::test]
    fn initial_drag_move_resizes_horizontal_panel_immediately(cx: &mut TestAppContext) {
        let (cx, state, resizes) = harness(cx);
        let boundary = cx.debug_bounds("second-panel").unwrap().left();
        let initial_sizes = state.read_with(cx, |state, _| state.sizes().clone());
        assert_eq!(initial_sizes, vec![px(150.), px(250.)]);

        // Press on the handle, then cross the drag threshold in a single move.
        // Without applying the pointer position inside `on_drag`, the panel would
        // remain at its initial size until a second move event arrived.
        cx.simulate_mouse_down(
            point(boundary - px(2.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(px(210.), px(50.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );

        state.read_with(cx, |state, _| {
            assert!(state.is_resizing());
            assert_eq!(state.sizes(), &vec![px(210.), px(190.)]);
        });
        assert_eq!(resizes.get(), 0);

        cx.simulate_mouse_up(
            point(px(210.), px(50.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert_eq!(resizes.get(), 1);
    }

    struct VerticalDragHarness {
        state: gpui::Entity<ResizableState>,
    }

    impl Render for VerticalDragHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(100.)).h(px(400.)).child(
                v_resizable("vertical-initial-drag")
                    .with_state(&self.state)
                    .child(
                        resizable_panel()
                            .size(px(150.))
                            .child(div().size_full().debug_selector(|| "v-first-panel".into())),
                    )
                    .child(
                        resizable_panel()
                            .size(px(250.))
                            .child(div().size_full().debug_selector(|| "v-second-panel".into())),
                    ),
            )
        }
    }

    #[gpui::test]
    fn initial_drag_move_resizes_vertical_panel_immediately(cx: &mut TestAppContext) {
        let state = cx.update(|cx| cx.new(|_| ResizableState::default()));
        let (_, cx) = cx.add_window_view({
            let state = state.clone();
            move |_, _| VerticalDragHarness { state }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
        });

        let boundary = cx.debug_bounds("v-second-panel").unwrap().top();
        cx.simulate_mouse_down(
            point(px(50.), boundary - px(2.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(px(50.), px(220.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );

        state.read_with(cx, |state, _| {
            assert!(state.is_resizing());
            assert_eq!(state.sizes(), &vec![px(220.), px(180.)]);
        });
    }
}
