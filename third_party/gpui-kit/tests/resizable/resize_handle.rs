#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use gpui::{
        AnyElement, App, AppContext as _, Axis, Bounds, Context, DragMoveEvent, Empty, FocusHandle,
        InteractiveElement as _, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
        ParentElement as _, Pixels, Render, StatefulInteractiveElement as _, Styled as _,
        TestAppContext, VisualTestContext, Window, deferred, div, hsla, point,
        prelude::FluentBuilder as _, px,
    };

    use super::{
        HandleEdge, ResizeHandleContext, ResizeHandleState, SharedHandleState, handle_color,
        resize_handle,
    };
    use crate::{ElementExt as _, InteractiveElementExt as _, ResizableTheme, Theme};

    /// What a hugging handle's renderer was told and drew, and where the
    /// drawing landed in the frame: under which mask, and before or after a
    /// popover the application deferred from a panel drawn ahead of the dock.
    #[derive(Default)]
    struct Probe {
        edge: Cell<Option<Option<HandleEdge>>>,
        line: Cell<Option<Bounds<Pixels>>>,
        mask: Cell<Option<Bounds<Pixels>>>,
        /// Ticked by every prepaint hook below, in the order the frame reaches
        /// them.
        prepaints: Cell<usize>,
        line_prepainted: Cell<Option<usize>>,
        popover_prepainted: Cell<Option<usize>>,
    }

    impl Probe {
        fn tick(&self) -> usize {
            let n = self.prepaints.get();
            self.prepaints.set(n + 1);
            n
        }
    }

    /// A hairline filling the handle's content box, the way a styled divider
    /// rests.
    fn hairline(axis: Axis, probe: Rc<Probe>) -> AnyElement {
        div()
            .flex_none()
            .map(|line| match axis {
                Axis::Horizontal => line.w(px(1.)).h_full(),
                Axis::Vertical => line.h(px(1.)).w_full(),
            })
            .on_prepaint(move |bounds, window, _| {
                probe.line.set(Some(bounds));
                probe.mask.set(Some(window.content_mask().bounds));
                probe.line_prepainted.set(Some(probe.tick()));
            })
            .into_any_element()
    }

    /// A drag payload for a handle nobody drags in these tests.
    struct NoDrag;

    impl Render for NoDrag {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    struct HandleView(Rc<Cell<ResizeHandleState>>);

    impl Render for HandleView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let state = self.0.clone();
            div().relative().size_full().child(
                // Isolate the handle's own invalidations. GPUI's drag listener
                // also refreshes the window on press and release.
                resize_handle::<(), NoDrag>("edge", Axis::Horizontal)
                    .inside(HandleEdge::Trailing)
                    .with_appearance(Rc::new(move |handle, _, _| {
                        state.set(handle.state());
                        Some(div().size_full().into_any_element())
                    })),
            )
        }
    }

    struct Sibling(Rc<Cell<usize>>);

    impl Render for Sibling {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div().size_full()
        }
    }

    struct CachedPair {
        handle: gpui::AnyView,
        sibling: gpui::AnyView,
    }

    impl Render for CachedPair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let style = gpui::StyleRefinement::default().w(px(200.)).h(px(100.));
            div()
                .flex()
                .child(self.handle.clone().cached(style.clone()))
                .child(self.sibling.clone().cached(style))
        }
    }

    #[gpui::test]
    fn handle_state_changes_leave_a_cached_sibling_alone(cx: &mut TestAppContext) {
        use ResizeHandleState::{Hovered, Idle, Pressed};

        let state = Rc::new(Cell::new(Idle));
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, cx| CachedPair {
            handle: cx.new(|_| HandleView(state.clone())).into(),
            sibling: cx.new(|_| Sibling(renders.clone())).into(),
        });
        let draw = |cx: &mut VisualTestContext, expected| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(state.get(), expected);
            renders.replace(0)
        };
        let edge = point(px(198.), px(50.));
        let outside = point(px(250.), px(50.));
        assert!(draw(cx, Idle) > 0);
        assert_eq!(draw(cx, Idle), 0);

        cx.simulate_mouse_move(edge, None, Modifiers::default());
        let enter = draw(cx, Hovered);
        cx.simulate_mouse_move(outside, None, Modifiers::default());
        let leave = draw(cx, Idle);
        cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
        let press = draw(cx, Pressed);
        cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::default());
        let release = draw(cx, Idle);
        assert_eq!([enter, leave, press, release], [0; 4]);

        // A lost button or a window exit can end a press without a mouse up.
        cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
        assert_eq!(draw(cx, Pressed), 0);
        cx.simulate_mouse_move(outside, None, Modifiers::default());
        assert_eq!(draw(cx, Idle), 0);
        cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
        assert_eq!(draw(cx, Pressed), 0);
        cx.simulate_event(gpui::MouseExitEvent::default());
        assert_eq!(draw(cx, Idle), 0);
    }

    /// A dock-shaped box: 200px along the axis, clipped to itself the way
    /// `dock_frame` is, sitting between two 100px neighbours so both of its
    /// edges are seams. The handle hugs one of them.
    ///
    /// The first neighbour floats a popover across both seams, deferred at the
    /// default priority the way an application's own `deferred(anchored())`
    /// is -- a panel drawn before the dock, opening something over it.
    struct HuggingHarness {
        axis: Axis,
        edge: HandleEdge,
        probe: Rc<Probe>,
    }

    impl Render for HuggingHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let axis = self.axis;
            let probe = self.probe.clone();
            let neighbour = || match axis {
                Axis::Horizontal => div().w(px(100.)).h_full(),
                Axis::Vertical => div().h(px(100.)).w_full(),
            };
            let popover = div()
                .absolute()
                .map(|popover| match axis {
                    Axis::Horizontal => popover.top_0().left(px(50.)).w(px(300.)).h_full(),
                    Axis::Vertical => popover.left_0().top(px(50.)).h(px(300.)).w_full(),
                })
                .on_prepaint({
                    let probe = probe.clone();
                    move |_, _, _| probe.popover_prepainted.set(Some(probe.tick()))
                });
            div()
                .flex()
                .map(|row| match axis {
                    Axis::Horizontal => row.flex_row().w(px(400.)).h(px(100.)),
                    Axis::Vertical => row.flex_col().h(px(400.)).w(px(100.)),
                })
                .child(neighbour().child(deferred(popover)))
                .child(
                    div()
                        .relative()
                        .overflow_hidden()
                        .map(|dock| match axis {
                            Axis::Horizontal => dock.w(px(200.)).h_full(),
                            Axis::Vertical => dock.h(px(200.)).w_full(),
                        })
                        .child(
                            resize_handle::<(), NoDrag>("hugging", axis)
                                .inside(self.edge)
                                .with_appearance(Rc::new(
                                    move |handle: &ResizeHandleContext,
                                          _: &mut Window,
                                          _: &mut App| {
                                        probe.edge.set(Some(handle.edge()));
                                        Some(hairline(handle.axis(), probe.clone()))
                                    },
                                )),
                        ),
                )
                .child(neighbour())
        }
    }

    fn draw_hugging(cx: &mut TestAppContext, axis: Axis, edge: HandleEdge) -> Rc<Probe> {
        let probe = Rc::new(Probe::default());
        let (_, cx) = cx.add_window_view({
            let probe = probe.clone();
            move |_, _| HuggingHarness { axis, edge, probe }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        probe
    }

    /// The seam a hugging handle marks, along its axis.
    ///
    /// The dock spans 100..300 in the harness, so its leading seam is at 100
    /// and its trailing one at 300.
    fn seam(edge: HandleEdge) -> Pixels {
        match edge {
            HandleEdge::Leading => px(100.),
            HandleEdge::Trailing => px(300.),
        }
    }

    fn along(axis: Axis, bounds: Bounds<Pixels>) -> (Pixels, Pixels) {
        match axis {
            Axis::Horizontal => (bounds.left(), bounds.right()),
            Axis::Vertical => (bounds.top(), bounds.bottom()),
        }
    }

    /// A hugging handle's hairline is the container's outermost pixel.
    ///
    /// This is the regression. The line was set one pixel in from the
    /// boundary, to make room for an indicator to overhang it, and along the
    /// whole seam that pixel of the dock showed past the line on one side of
    /// the area and opened a gap before it on the other.
    #[gpui::test]
    fn a_hugging_handle_draws_its_line_on_the_seam(cx: &mut TestAppContext) {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            for edge in [HandleEdge::Leading, HandleEdge::Trailing] {
                let probe = draw_hugging(cx, axis, edge);
                let line = probe.line.get().expect("the renderer was asked to draw");
                let (start, end) = along(axis, line);
                let expected = match edge {
                    HandleEdge::Leading => (seam(edge), seam(edge) + px(1.)),
                    HandleEdge::Trailing => (seam(edge) - px(1.), seam(edge)),
                };
                assert_eq!(
                    (start, end),
                    expected,
                    "{axis:?} {edge:?}: the hairline has to be the pixel against the seam"
                );
            }
        }
    }

    /// A hugging handle's appearance is painted in tree order, under its
    /// container's mask -- beneath whatever the application floats over the
    /// panels around it.
    ///
    /// This is the regression. The appearance was deferred so that an
    /// indicator centred on the hairline would keep the pixel overhanging the
    /// container, and a deferred element paints after the whole tree at a
    /// priority no lower than the default. A popover an application defers
    /// from a panel drawn before the dock -- at that default priority, as
    /// `deferred(anchored())` is -- was painted first, and the dock's divider
    /// ran straight through it.
    #[gpui::test]
    fn a_hugging_handle_paints_beneath_a_popover_deferred_before_it(cx: &mut TestAppContext) {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            for edge in [HandleEdge::Leading, HandleEdge::Trailing] {
                let probe = draw_hugging(cx, axis, edge);
                let line = probe
                    .line_prepainted
                    .get()
                    .expect("the line was prepainted");
                let popover = probe
                    .popover_prepainted
                    .get()
                    .expect("the popover was prepainted");
                assert!(
                    line < popover,
                    "{axis:?} {edge:?}: the line (prepaint #{line}) has to go down before \
                     the popover (#{popover}), or it is painted over it"
                );

                // The dock spans 100..300 along the axis; a deferred line would
                // have been prepainted under the window's mask instead.
                let mask = probe.mask.get().expect("the line was prepainted");
                assert_eq!(
                    along(axis, mask),
                    (px(100.), px(300.)),
                    "{axis:?} {edge:?}: the line is painted under its container's clip"
                );
            }
        }
    }

    /// A renderer is told which edge the handle hugs, so it can keep what it
    /// centres on the line clear of the container's clip itself.
    #[gpui::test]
    fn a_renderer_is_told_the_edge_a_handle_hugs(cx: &mut TestAppContext) {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            for edge in [HandleEdge::Leading, HandleEdge::Trailing] {
                let probe = draw_hugging(cx, axis, edge);
                assert_eq!(probe.edge.get(), Some(Some(edge)), "{axis:?} {edge:?}");
            }
        }
    }

    #[test]
    fn a_listener_writes_its_progress_back_into_the_stored_state() {
        let stored = SharedHandleState::default();
        // What `paint` hands each mouse listener.
        let listener = stored.clone();

        assert!(listener.set(ResizeHandleState::Pressed));

        // The regression this pins down: the state used to be a bare `Cell`,
        // which clones by value, so a listener wrote into a copy that died
        // with the event and the handle never left `Idle`.
        assert_eq!(stored.get(), ResizeHandleState::Pressed);
        assert!(stored.get().is_active());
    }

    #[test]
    fn setting_the_state_it_already_has_asks_for_no_repaint() {
        let state = SharedHandleState::default();

        assert!(state.set(ResizeHandleState::Hovered));
        assert!(!state.set(ResizeHandleState::Hovered));
    }

    #[test]
    fn only_a_held_handle_is_active() {
        assert!(!ResizeHandleState::Idle.is_active());
        assert!(!ResizeHandleState::Hovered.is_active());
        assert!(ResizeHandleState::Pressed.is_active());
        assert!(ResizeHandleState::Dragging.is_active());
    }

    #[gpui::test]
    fn an_unprojected_handle_resolves_from_the_theme_tokens(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let border = hsla(0., 0., 0.5, 1.0);
            let ring = hsla(0.6, 0.5, 0.5, 1.0);
            let theme = Theme::global_mut(cx);
            theme.tokens.colors.border = border;
            theme.tokens.colors.ring = ring;
            theme.resizable = ResizableTheme::default();

            let theme = Theme::global(cx);
            assert_eq!(handle_color(&theme, false), border);
            assert_eq!(handle_color(&theme, true), ring);
            // The point of the change: the default used to be transparent, so
            // a divider with nothing projected onto it was not drawn at all.
            assert_ne!(handle_color(&theme, false), gpui::Hsla::default());
        });
    }

    #[gpui::test]
    fn a_projected_handle_still_wins(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let projected = hsla(0.3, 0.4, 0.5, 1.0);
            let active = hsla(0.9, 0.4, 0.5, 1.0);
            let theme = Theme::global_mut(cx);
            theme.tokens.colors.border = hsla(0., 0., 0.5, 1.0);
            theme.resizable = ResizableTheme {
                handle: Some(projected),
                active_handle: Some(active),
            };

            let theme = Theme::global(cx);
            assert_eq!(handle_color(&theme, false), projected);
            assert_eq!(handle_color(&theme, true), active);
        });
    }

    /// The payload a caller drags a handle with.
    #[derive(Clone)]
    struct Resize;

    impl Render for Resize {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// What the listeners a caller put on a handle, and on its container, heard.
    #[derive(Default)]
    struct Heard {
        container_hovered: Cell<Option<bool>>,
        handle_hovered: Cell<Option<bool>>,
        double_clicks: Cell<usize>,
        drag_moves: RefCell<Vec<Pixels>>,
        /// Every state the appearance was drawn in, repeats collapsed.
        states: RefCell<Vec<ResizeHandleState>>,
    }

    /// A 200px container whose trailing edge a handle hugs, listened to the way
    /// an application's own sidebar would be.
    struct CallerHarness {
        heard: Rc<Heard>,
    }

    impl Render for CallerHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let heard = self.heard.clone();
            div().w(px(400.)).h(px(100.)).child(
                div()
                    .id("container")
                    .relative()
                    .w(px(200.))
                    .h_full()
                    .on_hover({
                        let heard = heard.clone();
                        move |hovered: &bool, _, _| heard.container_hovered.set(Some(*hovered))
                    })
                    .on_drag_move({
                        let heard = heard.clone();
                        move |event: &DragMoveEvent<Resize>, _, _| {
                            heard.drag_moves.borrow_mut().push(event.event.position.x)
                        }
                    })
                    .child(
                        resize_handle("edge", Axis::Horizontal)
                            .inside(HandleEdge::Trailing)
                            .with_appearance(Rc::new({
                                let heard = heard.clone();
                                move |handle: &ResizeHandleContext, _: &mut Window, _: &mut App| {
                                    let mut states = heard.states.borrow_mut();
                                    if states.last() != Some(&handle.state()) {
                                        states.push(handle.state());
                                    }
                                    None
                                }
                            }))
                            .on_hover({
                                let heard = heard.clone();
                                move |hovered: &bool, _, _| heard.handle_hovered.set(Some(*hovered))
                            })
                            .on_double_click(move |_, _, _| {
                                heard.double_clicks.set(heard.double_clicks.get() + 1)
                            })
                            .on_drag(Resize, |drag, _, _, cx| cx.new(|_| drag.clone())),
                    ),
            )
        }
    }

    /// Listeners a caller attaches to a handle reach the band, and leave the
    /// progression base reports to the appearance as it was.
    #[gpui::test]
    fn a_callers_listeners_reach_the_band(cx: &mut TestAppContext) {
        let heard = Rc::new(Heard::default());
        let (_, cx) = cx.add_window_view({
            let heard = heard.clone();
            move |_, _| CallerHarness { heard }
        });
        let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));
        let press = |cx: &mut VisualTestContext, click_count| {
            cx.simulate_event(MouseDownEvent {
                position: point(px(198.), px(50.)),
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
                first_mouse: false,
            });
        };
        let release = |cx: &mut VisualTestContext, x, click_count| {
            cx.simulate_event(MouseUpEvent {
                position: point(x, px(50.)),
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
            });
        };
        draw(cx);

        // The container spans 0..200, and the band hugs its last five pixels.
        cx.simulate_mouse_move(point(px(100.), px(50.)), None, Modifiers::default());
        draw(cx);
        assert_eq!(heard.container_hovered.get(), Some(true));

        cx.simulate_mouse_move(point(px(198.), px(50.)), None, Modifiers::default());
        draw(cx);
        assert_eq!(heard.handle_hovered.get(), Some(true));
        // The band occludes, so its own container stops reading as hovered.
        assert_eq!(heard.container_hovered.get(), Some(false));

        for click_count in [1, 2] {
            press(cx, click_count);
            draw(cx);
            release(cx, px(198.), click_count);
            draw(cx);
        }
        assert_eq!(heard.double_clicks.get(), 1);

        press(cx, 1);
        draw(cx);
        for x in [px(190.), px(120.)] {
            cx.simulate_mouse_move(
                point(x, px(50.)),
                Some(MouseButton::Left),
                Modifiers::default(),
            );
            draw(cx);
        }
        release(cx, px(120.), 1);
        draw(cx);

        // The drag carries `Resize` itself. When it carried an `Rc<Resize>`,
        // the container's `on_drag_move::<Resize>` never heard a thing.
        assert_eq!(heard.drag_moves.borrow().last(), Some(&px(120.)));
        // A drag is no click, let alone a double one.
        assert_eq!(heard.double_clicks.get(), 1);
        assert_eq!(
            *heard.states.borrow(),
            vec![
                ResizeHandleState::Idle,
                ResizeHandleState::Hovered,
                ResizeHandleState::Pressed,
                ResizeHandleState::Hovered,
                ResizeHandleState::Pressed,
                ResizeHandleState::Hovered,
                ResizeHandleState::Pressed,
                ResizeHandleState::Dragging,
                ResizeHandleState::Idle,
            ]
        );
    }

    struct FocusHarness {
        workbench_focus: FocusHandle,
        left_panel_focus: FocusHandle,
        right_panel_focus: FocusHandle,
        overlay_focus: FocusHandle,
        show_overlay: Rc<Cell<bool>>,
    }

    impl Render for FocusHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut workbench = div()
                .id("focus-workbench")
                .relative()
                .size_full()
                .track_focus(&self.workbench_focus)
                .child(
                    div()
                        .id("focus-layout")
                        .flex()
                        .flex_row()
                        .w(px(400.))
                        .h(px(100.))
                        .child(
                            div()
                                .id("left-panel")
                                .debug_selector(|| "left-panel".into())
                                .w(px(100.))
                                .h_full()
                                .track_focus(&self.left_panel_focus),
                        )
                        .child(
                            div()
                                .id("resize-dock")
                                .debug_selector(|| "focus-resize-dock".into())
                                .relative()
                                .w(px(200.))
                                .h_full()
                                .child(
                                    resize_handle::<(), NoDrag>(
                                        "focus-resize-handle",
                                        Axis::Horizontal,
                                    )
                                    .inside(HandleEdge::Leading),
                                ),
                        )
                        .child(
                            div()
                                .id("right-panel")
                                .w(px(100.))
                                .h_full()
                                .track_focus(&self.right_panel_focus),
                        ),
                );

            if self.show_overlay.get() {
                workbench = workbench.child(
                    div()
                        .id("focus-overlay")
                        .debug_selector(|| "focus-overlay".into())
                        .occlude()
                        .absolute()
                        .top_0()
                        .left(px(50.))
                        .w(px(300.))
                        .h(px(100.))
                        .track_focus(&self.overlay_focus),
                );
            }

            workbench
        }
    }

    #[gpui::test]
    fn resize_handle_focus_guard_respects_top_hitbox_and_adjacent_controls(
        cx: &mut TestAppContext,
    ) {
        let (workbench_focus, left_panel_focus, right_panel_focus, overlay_focus) =
            cx.update(|cx| {
                (
                    cx.focus_handle(),
                    cx.focus_handle(),
                    cx.focus_handle(),
                    cx.focus_handle(),
                )
            });
        let show_overlay = Rc::new(Cell::new(false));
        let (view, cx) = cx.add_window_view({
            let show_overlay = show_overlay.clone();
            let workbench_focus = workbench_focus.clone();
            let left_panel_focus = left_panel_focus.clone();
            let right_panel_focus = right_panel_focus.clone();
            let overlay_focus = overlay_focus.clone();
            move |_, _| FocusHarness {
                workbench_focus,
                left_panel_focus,
                right_panel_focus,
                overlay_focus,
                show_overlay,
            }
        });

        cx.update(|window, app| window.draw(app).clear(app));
        let left_bounds = cx.debug_bounds("left-panel").expect("left panel bounds");
        let dock_bounds = cx
            .debug_bounds("focus-resize-dock")
            .expect("resize dock bounds");
        let handle_point = point(dock_bounds.left() + px(0.5), dock_bounds.center().y);

        cx.update(|window, app| window.focus(&right_panel_focus, app));
        cx.update(|window, app| window.draw(app).clear(app));
        cx.simulate_mouse_down(handle_point, MouseButton::Left, Modifiers::default());
        assert!(
            cx.update(|window, _| right_panel_focus.is_focused(window)),
            "left-clicking a resize handle must preserve the focused panel"
        );
        assert!(cx.update(|window, _| window.default_prevented()));
        cx.simulate_mouse_up(handle_point, MouseButton::Left, Modifiers::default());

        cx.simulate_mouse_down(handle_point, MouseButton::Right, Modifiers::default());
        assert!(
            cx.update(|window, _| !window.default_prevented()),
            "the focus guard must not claim non-left mouse buttons"
        );
        assert!(
            cx.update(|window, _| right_panel_focus.is_focused(window)),
            "an occluding divider must leave the existing focus unchanged on right-click"
        );
        cx.simulate_mouse_up(handle_point, MouseButton::Right, Modifiers::default());

        cx.update(|window, app| window.focus(&right_panel_focus, app));
        cx.update(|window, app| window.draw(app).clear(app));
        let adjacent_point = point(left_bounds.right() - px(1.), left_bounds.center().y);
        assert!(adjacent_point.x < dock_bounds.left());
        cx.simulate_click(adjacent_point, Modifiers::default());
        assert!(
            cx.update(|window, _| left_panel_focus.is_focused(window)),
            "a control immediately beside the handle must keep normal focus behavior"
        );

        cx.update(|window, app| window.focus(&right_panel_focus, app));
        cx.update(|window, app| window.draw(app).clear(app));
        cx.simulate_mouse_move(handle_point, None::<MouseButton>, Modifiers::default());
        show_overlay.set(true);
        cx.update(|window, app| {
            view.update(app, |_, cx| cx.notify());
            window.draw(app).clear(app);
        });
        let overlay_bounds = cx.debug_bounds("focus-overlay").expect("overlay bounds");
        assert!(
            overlay_bounds.left() <= handle_point.x
                && handle_point.x <= overlay_bounds.right()
                && overlay_bounds.top() <= handle_point.y
                && handle_point.y <= overlay_bounds.bottom(),
            "the overlay must cover the point where the pointer hovered the divider"
        );
        cx.simulate_click(handle_point, Modifiers::default());
        assert!(
            cx.update(|window, _| overlay_focus.is_focused(window)),
            "a topmost overlay must receive focus over a previously hovered divider"
        );
    }
}
