#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{
        App, Entity, IntoElement as _, Modifiers, MouseButton, TestAppContext, VisualTestContext,
        Window, point, px, size,
    };

    use std::cell::Cell;

    use gpui_base::dock::DockAreaRenderer;

    use gpui_base::PANEL_MIN_SIZE;

    use crate::dock::{
        CLOSED_BOTTOM_STRIP, DockArea, DockLayout, DockPlacement, DockSkin,
        test_support::{MeasuredProbe, SizedProbe},
    };

    /// A renderer that draws no chrome at all: every hook at its trait default.
    ///
    /// This is the position every renderer that is not `DockSkin` starts from,
    /// including the one gpui-shell installs so a script can draw the chrome
    /// itself, and the shape of what it gets is base's promise.
    struct ChromelessDockSkin;

    impl DockAreaRenderer for ChromelessDockSkin {
        fn tab_group_renderer(&self) -> Rc<dyn gpui_base::dock::TabGroupRenderer> {
            Rc::new(ChromelessTabs)
        }
    }

    struct ChromelessTabs;
    impl gpui_base::dock::TabGroupRenderer for ChromelessTabs {
        // The one hook with no default, because a group with no tab bar has no
        // way to choose between its panels. Drawn as nothing, so the height it
        // leaves the content is the whole group.
        fn render_tab_bar(
            &self,
            _: &gpui_base::dock::TabGroupContext,
            _: &mut Window,
            _: &mut App,
        ) -> gpui::AnyElement {
            gpui::Empty.into_any_element()
        }
    }

    /// A dock's box is base's, not its renderer's.
    ///
    /// This is the regression. The extent lived in `DockSkin::render_dock`, so
    /// it was reachable only through that one renderer, and `render_dock`'s
    /// trait default hands the content straight back. A dock that never states
    /// its extent is not a column beside the centre: it takes whatever the row
    /// gives it and the panes inside shrink to their content. Nothing failed,
    /// and nothing said why.
    #[gpui::test]
    fn a_dock_is_its_own_width_under_a_renderer_that_draws_no_chrome(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let measured = Rc::new(Cell::new(gpui::Size::default()));
        let probe = measured.clone();
        let centre = Rc::new(Cell::new(gpui::Size::default()));
        let centre_probe = centre.clone();
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("test", None, window, cx).with_renderer(Rc::new(ChromelessDockSkin))
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(SizedProbe::new(centre_probe, cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Right,
                    DockLayout::tabs().panel(SizedProbe::new(probe, cx)),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Right, px(200.), window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                if !area.is_dock_open(DockPlacement::Right) {
                    area.toggle_dock(DockPlacement::Right, window, cx);
                }
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let dock = measured.get().width;
        assert_eq!(
            dock,
            px(200.),
            "the right dock has to be its own width, not the area's: got {dock:?}"
        );
        // The other half of the same fault: a dock area that is not a row puts
        // the centre above the dock at the area's full width instead of beside
        // it at what the dock leaves.
        let middle = centre.get().width;
        assert_eq!(
            middle,
            px(600.),
            "the centre has to be what the docks leave: got {middle:?}"
        );
        // This renderer draws no tab bar, so a group that fills its slot leaves
        // its panel the whole 600. A tab group frame without a column and a
        // fill gives it nothing: the panel is positioned absolutely inside the
        // content region and contributes no height of its own, so the region
        // resolves to zero and the group is a strip of tabs.
        let tall = centre.get().height;
        assert_eq!(
            tall,
            px(600.),
            "a group has to fill its slot, or its panel gets no height: got {tall:?}"
        );
    }

    fn area_with_side_docks(cx: &mut TestAppContext) -> (Entity<DockArea>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("test", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Left,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Right,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
            });
        });
        cx.run_until_parked();
        (area, cx)
    }

    /// Every dock's handle once shared the literal element id
    /// `"resize-handle"`, so GPUI silently handed them one element state —
    /// including the pending-mouse-down that starts a drag. Pressing the left
    /// handle then let the right dock's drag listener (painted later, so
    /// dispatched first) claim the drag, and one pixel of movement threw the
    /// right dock to nearly the full area width.
    #[gpui::test]
    fn dragging_the_left_handle_resizes_only_the_left_dock(cx: &mut TestAppContext) {
        let (area, cx) = area_with_side_docks(cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        // The left dock is 200px wide, so its handle sits at x ∈ [198, 199).
        cx.simulate_mouse_down(
            point(px(198.5), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        // Past the drag threshold: the drag starts and claims a dock.
        cx.simulate_mouse_move(
            point(px(204.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        // The move the claimed dock resizes to.
        cx.simulate_mouse_move(
            point(px(240.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_up(
            point(px(240.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();

        let (left, right) = cx.update(|_, cx| {
            let area = area.read(cx);
            (
                area.dock_size(DockPlacement::Left),
                area.dock_size(DockPlacement::Right),
            )
        });
        assert_eq!(
            right,
            Some(px(200.)),
            "the right dock must not move when the left handle is dragged"
        );
        assert_eq!(left, Some(px(240.)), "the left dock follows the pointer");
    }
    fn count_layout_changes(
        area: &Entity<DockArea>,
        cx: &mut VisualTestContext,
    ) -> Rc<Cell<usize>> {
        let events = Rc::new(Cell::new(0));
        let observed = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(area, move |_, event: &crate::dock::DockEvent, _| {
                if matches!(event, crate::dock::DockEvent::LayoutChanged) {
                    observed.set(observed.get() + 1);
                }
            })
            .detach();
        });
        events
    }

    fn drag_left_handle(cx: &mut VisualTestContext, xs: &[f32]) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        // The left dock is 200px wide, so its handle sits at x ∈ [198, 199).
        cx.simulate_mouse_down(
            point(px(198.5), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        // Past the drag threshold: the drag starts and claims the dock.
        cx.simulate_mouse_move(
            point(px(204.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        for x in xs {
            cx.simulate_mouse_move(
                point(px(*x), px(300.)),
                MouseButton::Left,
                Modifiers::none(),
            );
        }
    }

    /// The skin used to report every release, so a click on the handle asked
    /// the application to save a layout nothing had changed.
    #[gpui::test]
    fn a_dock_resize_reports_a_layout_change_only_when_it_changes_one(cx: &mut TestAppContext) {
        let (area, cx) = area_with_side_docks(cx);
        let events = count_layout_changes(&area, cx);
        let release = |cx: &mut VisualTestContext, x: f32| {
            cx.simulate_mouse_up(point(px(x), px(300.)), MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
        };

        drag_left_handle(cx, &[240., 200.]);
        release(cx, 200.);
        assert_eq!(events.get(), 0, "released where it started");

        drag_left_handle(cx, &[240.]);
        release(cx, 240.);
        assert_eq!(events.get(), 1);
    }

    /// A release outside the window never arrives, and the dock kept following
    /// a pointer that had no button down.
    #[gpui::test]
    fn a_move_without_the_button_ends_a_dock_resize(cx: &mut TestAppContext) {
        let (area, cx) = area_with_side_docks(cx);
        let events = count_layout_changes(&area, cx);

        drag_left_handle(cx, &[240.]);
        for x in [260., 300.] {
            cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::none());
        }
        cx.run_until_parked();

        assert_eq!(
            cx.update(|_, cx| area.read(cx).dock_size(DockPlacement::Left)),
            Some(px(240.)),
            "the dock stays where the button was last down"
        );
        assert_eq!(
            events.get(),
            1,
            "the missed release still settles the resize"
        );
    }

    #[gpui::test]
    fn dragging_the_bottom_dock_closed_and_open_reports_each_toggle(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("test", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        let events = Rc::new(std::cell::RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Bottom,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
            });
            let events = events.clone();
            cx.subscribe(&area, move |_, event: &crate::dock::DockToggleEvent, _| {
                events
                    .borrow_mut()
                    .push((event.placement(), event.is_open()));
            })
            .detach();
        });
        cx.run_until_parked();

        let drag = |cx: &mut VisualTestContext, ys: &[f32]| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let (first, rest) = ys.split_first().unwrap();
            cx.simulate_mouse_down(
                point(px(400.), px(*first)),
                MouseButton::Left,
                Modifiers::none(),
            );
            for y in rest {
                cx.simulate_mouse_move(
                    point(px(400.), px(*y)),
                    MouseButton::Left,
                    Modifiers::none(),
                );
            }
            cx.simulate_mouse_up(
                point(px(400.), px(*ys.last().unwrap())),
                MouseButton::Left,
                Modifiers::none(),
            );
            cx.run_until_parked();
        };

        // A resize that keeps the dock open is not a toggle.
        drag(cx, &[400.5, 380., 350.]);
        assert!(events.borrow().is_empty(), "a plain resize is not reported");

        // Same handle, same strip geometry as the snapping test below.
        drag(cx, &[350.5, 356., 580., 540.]);
        drag(cx, &[571.5, 565., 520.]);
        assert_eq!(
            *events.borrow(),
            vec![
                (DockPlacement::Bottom, false),
                (DockPlacement::Bottom, true)
            ]
        );
    }

    #[gpui::test]
    fn dragging_the_bottom_handle_below_the_minimum_snaps_to_the_nearer_end(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("test", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Bottom,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
            });
        });
        cx.run_until_parked();

        let drag = |cx: &mut VisualTestContext, ys: &[f32]| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let (first, rest) = ys.split_first().unwrap();
            cx.simulate_mouse_down(
                point(px(400.), px(*first)),
                MouseButton::Left,
                Modifiers::none(),
            );
            for y in rest {
                cx.simulate_mouse_move(
                    point(px(400.), px(*y)),
                    MouseButton::Left,
                    Modifiers::none(),
                );
            }
            cx.simulate_mouse_up(
                point(px(400.), px(*ys.last().unwrap())),
                MouseButton::Left,
                Modifiers::none(),
            );
            cx.run_until_parked();
        };
        let bottom = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let area = area.read(cx);
                (
                    area.is_dock_open(DockPlacement::Bottom),
                    area.dock_size(DockPlacement::Bottom),
                )
            })
        };

        // From the 200px dock's handle at y ∈ [400, 401), through the closed
        // strip and back, released 60px tall: nearer the strip than the
        // minimum, so it closes.
        drag(cx, &[400.5, 406., 580., 540.]);
        assert!(!bottom(cx).0, "released nearer the strip, the dock closes");

        // From the closed strip's handle at y ∈ [571, 572), released 80px
        // tall: nearer the minimum, so it opens at the minimum.
        drag(cx, &[571.5, 565., 520.]);
        assert_eq!(
            bottom(cx),
            (true, Some(PANEL_MIN_SIZE)),
            "released nearer the minimum, the dock opens at the minimum"
        );
    }

    /// #3856: an application with its own toggle hides the collapsed tab bar,
    /// and a closed bottom dock then gives the centre its whole height.
    #[gpui::test]
    fn a_closed_bottom_dock_takes_no_space_without_its_tab_bar(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let this = DockSkin::new(cx);
            skin = Some(this.clone());
            DockArea::new("test", None, window, cx).with_renderer(this)
        });
        let skin = skin.unwrap();
        cx.simulate_resize(size(px(800.), px(600.)));
        let center = Rc::new(std::cell::Cell::new(px(0.)));
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(MeasuredProbe::new(center.clone(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Bottom,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.toggle_dock(DockPlacement::Bottom, window, cx);
            });
        });
        let draw = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        draw(cx);
        assert!(!cx.update(|_, cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
        let with_strip = center.get();

        assert!(skin.is_collapsed_tab_bar_visible());
        cx.update(|_, cx| skin.set_collapsed_tab_bar_visible(false, cx));
        draw(cx);
        assert_eq!(center.get() - with_strip, CLOSED_BOTTOM_STRIP);
    }

    /// Dragging a bottom dock with its collapsed tab bar hidden all the way to
    /// the bottom edge hits 0px mid-drag. The resize tracker must stay mounted
    /// across frames so the user can drag back up in the same gesture, and
    /// releasing at 0px must settle cleanly so `toggle_dock` can reopen it.
    #[gpui::test]
    fn dragging_a_zero_strip_bottom_dock_to_the_bottom_recovers(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let this = DockSkin::new(cx);
            skin = Some(this.clone());
            DockArea::new("test", None, window, cx).with_renderer(this)
        });
        let skin = skin.unwrap();
        cx.simulate_resize(size(px(800.), px(600.)));
        let center = Rc::new(std::cell::Cell::new(px(0.)));
        cx.update(|window, cx| {
            skin.set_collapsed_tab_bar_visible(false, cx);
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs().panel(MeasuredProbe::new(center.clone(), cx)),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Bottom,
                    DockLayout::tabs().panel(MeasuredProbe::new(Rc::default(), cx)),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
            });
        });

        let draw = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        let drag_step = |cx: &mut VisualTestContext, y: f32| {
            cx.simulate_mouse_move(point(px(400.), px(y)), MouseButton::Left, Modifiers::none());
            draw(cx);
        };

        draw(cx);
        let open_center_height = center.get();

        // 1. Drag to the bottom edge (0px), render a frame there, then drag
        // back up in the same gesture.
        cx.simulate_mouse_down(
            point(px(400.), px(400.5)),
            MouseButton::Left,
            Modifiers::none(),
        );
        drag_step(cx, 406.);
        drag_step(cx, 600.);
        assert!(
            center.get() > open_center_height,
            "the dock shows 0px mid-drag; only the release closes it"
        );
        drag_step(cx, 450.);
        cx.simulate_mouse_up(
            point(px(400.), px(450.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(cx);
        assert!(cx.update(|_, cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
        assert_eq!(
            cx.update(|_, cx| area.read(cx).dock_size(DockPlacement::Bottom)),
            Some(px(150.))
        );

        // 2. Drag to the bottom edge (0px), render a frame, then release.
        // Reopening via `toggle_dock` must restore the dock's visible height.
        cx.simulate_mouse_down(
            point(px(400.), px(450.5)),
            MouseButton::Left,
            Modifiers::none(),
        );
        drag_step(cx, 456.);
        drag_step(cx, 600.);
        cx.simulate_mouse_up(
            point(px(400.), px(600.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(cx);
        assert!(!cx.update(|_, cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
        assert!(center.get() > open_center_height);

        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.toggle_dock(DockPlacement::Bottom, window, cx);
            });
        });
        draw(cx);
        assert!(cx.update(|_, cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
        assert_eq!(
            cx.update(|_, cx| area.read(cx).dock_size(DockPlacement::Bottom)),
            Some(px(150.))
        );
        assert!(
            center.get() < px(600.),
            "reopened bottom dock must actually occupy its saved height"
        );
    }
}
