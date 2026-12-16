#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        sync::Arc,
    };

    use gpui::{
        Entity, EventEmitter, FocusHandle, Focusable, Modifiers, MouseButton, Pixels,
        TestAppContext, VisualTestContext,
    };
    use gpui_base::dock::{DockArea, DockAreaRenderer, DockLayout, DockPlacement, PanelEvent};

    use super::*;
    use crate::{
        ElementExt as _,
        dock::{
            DockSkin, Panel, panel_handle,
            test_support::{HideableProbe, MeasuredProbe},
        },
        menu::PopupMenuItem,
    };

    struct Probe {
        focus_handle: FocusHandle,
    }

    impl Probe {
        fn new(cx: &mut App) -> Entity<Self> {
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
            })
        }
    }

    impl gpui_base::dock::Panel for Probe {
        fn panel_name(&self) -> &'static str {
            "Probe"
        }
    }

    impl Panel for Probe {}
    impl EventEmitter<PanelEvent> for Probe {}

    impl Focusable for Probe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// Draws nothing, but runs the real gates the skin's tab bar runs and
    /// records what they decided for every group it was asked to draw.
    #[derive(Default)]
    struct Recorded {
        /// One entry per tab: whether its tab would start a drag.
        draggable: Vec<bool>,
    }

    struct Recorder {
        log: Rc<RefCell<Recorded>>,
    }

    impl TabGroupRenderer for Recorder {
        fn render_tab_bar(
            &self,
            group: &TabGroupContext,
            _: &mut Window,
            cx: &mut App,
        ) -> AnyElement {
            let mut log = self.log.borrow_mut();
            for ix in 0..group.panels().len() {
                log.draggable.push(tab_drag(group, ix, cx).is_some());
            }
            Empty.into_any_element()
        }
    }

    impl DockAreaRenderer for Recorder {
        fn frame(&self, _: &mut Window, _: &mut App) -> Stateful<Div> {
            div().id("recorder").size_full()
        }

        fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
            Rc::new(Recorder {
                log: self.log.clone(),
            })
        }
    }

    fn recording_area(
        cx: &mut TestAppContext,
    ) -> (
        Entity<DockArea>,
        Rc<RefCell<Recorded>>,
        &mut VisualTestContext,
    ) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let log = Rc::new(RefCell::new(Recorded::default()));
        let renderer = Rc::new(Recorder { log: log.clone() });
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(renderer)
        });
        (area, log, cx)
    }

    /// The gate carried forward from the old `TabPanel::render`, which wrapped
    /// `on_drag` in `.when(state.draggable, ..)`. Base does not enforce it:
    /// `TabGroupContext::drag_panel` answers for any tab in range.
    #[gpui::test]
    fn the_last_group_in_a_dock_offers_no_drag(cx: &mut TestAppContext) {
        let (area, log, cx) = recording_area(cx);

        cx.update(|window, cx| {
            let layout = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        log.borrow_mut().draggable.clear();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        assert_eq!(
            log.borrow().draggable,
            vec![false],
            "the only visible panel in the dock has nowhere to go, so its tab \
             must not start a drag"
        );
    }

    #[gpui::test]
    fn a_group_beside_another_offers_a_drag(cx: &mut TestAppContext) {
        let (area, log, cx) = recording_area(cx);

        cx.update(|window, cx| {
            let layout = DockLayout::h_split()
                .child(
                    DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx),
                    None,
                )
                .child(
                    DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx),
                    None,
                );
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        log.borrow_mut().draggable.clear();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        assert_eq!(
            log.borrow().draggable,
            vec![true, true],
            "each group has somewhere to go, so both tabs start a drag"
        );
    }

    /// A panel that allows zooming and asks for the control in the toolbar.
    /// `Probe`'s default is `PanelControl::Menu`, which draws no button.
    struct ToolbarZoomProbe {
        focus_handle: FocusHandle,
    }

    impl ToolbarZoomProbe {
        fn new(cx: &mut App) -> Entity<Self> {
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
            })
        }
    }

    impl gpui_base::dock::Panel for ToolbarZoomProbe {
        fn panel_name(&self) -> &'static str {
            "ToolbarZoomProbe"
        }
    }

    impl Panel for ToolbarZoomProbe {
        fn zoom_control(&self, _: &App) -> Option<PanelControl> {
            Some(PanelControl::Toolbar)
        }
    }

    impl EventEmitter<PanelEvent> for ToolbarZoomProbe {}

    impl Focusable for ToolbarZoomProbe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for ToolbarZoomProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// A panel that offers no zoom control but leaves base's `zoomable`
    /// default alone. Withholding the control is meant to be enough.
    struct NoControlProbe {
        focus_handle: FocusHandle,
    }

    impl NoControlProbe {
        fn new(cx: &mut App) -> Entity<Self> {
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
            })
        }
    }

    impl gpui_base::dock::Panel for NoControlProbe {
        fn panel_name(&self) -> &'static str {
            "NoControlProbe"
        }
    }

    impl Panel for NoControlProbe {
        fn zoom_control(&self, _: &App) -> Option<PanelControl> {
            None
        }
    }

    impl EventEmitter<PanelEvent> for NoControlProbe {}

    impl Focusable for NoControlProbe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for NoControlProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// A panel that says "never zoom" in base's half but still names a place
    /// for the control in this crate's half.
    struct UnzoomableProbe {
        focus_handle: FocusHandle,
    }

    impl gpui_base::dock::Panel for UnzoomableProbe {
        fn panel_name(&self) -> &'static str {
            "UnzoomableProbe"
        }

        fn zoomable(&self, _: &App) -> bool {
            false
        }
    }

    impl Panel for UnzoomableProbe {
        fn zoom_control(&self, _: &App) -> Option<PanelControl> {
            Some(PanelControl::Toolbar)
        }
    }

    impl EventEmitter<PanelEvent> for UnzoomableProbe {}

    impl Focusable for UnzoomableProbe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for UnzoomableProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// Draw one panel through the real [`DockSkin`] and report whether its tab
    /// bar offered a zoom control.
    ///
    /// The real skin, not a recorder: the bug this guards is `render_toolbar`
    /// asking only half the question, so a test that calls `zoom_control`
    /// itself would pass with the bug in place.
    fn drew_zoom_control(
        cx: &mut TestAppContext,
        panel: impl FnOnce(&mut App) -> Arc<dyn gpui_base::dock::PanelView>,
    ) -> bool {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        cx.update(|window, cx| {
            let layout = DockLayout::tabs().panel_view(panel(cx), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx.debug_bounds(ZOOM_CONTROL_SELECTOR).is_some()
    }

    /// The two halves of the old `zoomable()` can now disagree, and base is
    /// the one that decides. A control drawn against base's refusal is dead:
    /// pressing it does nothing.
    #[gpui::test]
    fn a_panel_base_will_not_zoom_gets_no_zoom_control(cx: &mut TestAppContext) {
        let drew = drew_zoom_control(cx, |cx| {
            panel_handle(cx.new(|cx| UnzoomableProbe {
                focus_handle: cx.focus_handle(),
            }))
        });

        assert!(
            !drew,
            "the panel names a place for the control, but base refuses the zoom"
        );
    }

    /// The other half: a panel that allows zoom and asks for a toolbar control
    /// gets one drawn. Without this the test above would also pass a skin that
    /// never draws a zoom control at all.
    #[gpui::test]
    fn a_zoomable_panel_gets_its_zoom_control(cx: &mut TestAppContext) {
        let drew = drew_zoom_control(cx, |cx| panel_handle(ToolbarZoomProbe::new(cx)));

        assert!(
            drew,
            "a zoomable panel asking for a toolbar control gets one"
        );
    }

    /// What a [`MenuProbe`] adds to the ellipsis menu.
    #[derive(Clone, Copy)]
    enum MenuEntries {
        Nothing,
        Enabled,
        /// Only a label and a disabled item: nothing to choose.
        Inert,
    }

    /// A panel whose zoom control and own menu entries are set per test.
    struct MenuProbe {
        focus_handle: FocusHandle,
        zoom: Option<PanelControl>,
        entries: MenuEntries,
    }

    impl MenuProbe {
        fn new(zoom: Option<PanelControl>, entries: MenuEntries, cx: &mut App) -> Entity<Self> {
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
                zoom,
                entries,
            })
        }
    }

    impl gpui_base::dock::Panel for MenuProbe {
        fn panel_name(&self) -> &'static str {
            "MenuProbe"
        }
    }

    impl Panel for MenuProbe {
        fn zoom_control(&self, _: &App) -> Option<PanelControl> {
            self.zoom
        }

        fn dropdown_menu(
            &mut self,
            menu: PopupMenu,
            _: &mut Window,
            _: &mut Context<Self>,
        ) -> PopupMenu {
            match self.entries {
                MenuEntries::Nothing => menu,
                MenuEntries::Enabled => menu.menu("Info", Box::new(ToggleZoom)),
                MenuEntries::Inert => {
                    menu.label("Info")
                        .menu_with_disabled("Later", Box::new(ToggleZoom), true)
                }
            }
        }
    }

    impl EventEmitter<PanelEvent> for MenuProbe {}

    impl Focusable for MenuProbe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for MenuProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// Draw `layout` through the real [`DockSkin`] and report whether any tab
    /// bar drew the ellipsis menu button.
    fn drew_menu_button(
        cx: &mut TestAppContext,
        layout: impl FnOnce(&mut App) -> DockLayout,
    ) -> bool {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        cx.update(|window, cx| {
            let layout = layout(cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx.debug_bounds(MENU_BUTTON_SELECTOR).is_some()
    }

    /// One group holding one panel. It is the dock's last panel, so the group
    /// cannot close it.
    fn lone_menu_probe(
        zoom: Option<PanelControl>,
        entries: MenuEntries,
    ) -> impl FnOnce(&mut App) -> DockLayout {
        move |cx| DockLayout::tabs().panel_view(panel_handle(MenuProbe::new(zoom, entries, cx)), cx)
    }

    #[gpui::test]
    fn a_menu_with_nothing_to_choose_draws_no_button(cx: &mut TestAppContext) {
        let drew = drew_menu_button(
            cx,
            lone_menu_probe(Some(PanelControl::Toolbar), MenuEntries::Nothing),
        );

        assert!(
            !drew,
            "zoom is in the toolbar, the panel cannot be closed and adds nothing"
        );
    }

    #[gpui::test]
    fn a_menu_of_inert_entries_draws_no_button(cx: &mut TestAppContext) {
        let drew = drew_menu_button(cx, lone_menu_probe(None, MenuEntries::Inert));

        assert!(
            !drew,
            "a label and a disabled item give the user nothing to choose"
        );
    }

    #[gpui::test]
    fn a_panel_with_its_own_entries_draws_the_button(cx: &mut TestAppContext) {
        let drew = drew_menu_button(
            cx,
            lone_menu_probe(Some(PanelControl::Toolbar), MenuEntries::Enabled),
        );

        assert!(drew, "the panel's own entry needs the menu");
    }

    #[gpui::test]
    fn zoom_in_the_menu_draws_the_button(cx: &mut TestAppContext) {
        let drew = drew_menu_button(
            cx,
            lone_menu_probe(Some(PanelControl::Menu), MenuEntries::Nothing),
        );

        assert!(drew, "zoom is offered from the menu");
    }

    #[gpui::test]
    fn a_closable_panel_draws_the_button(cx: &mut TestAppContext) {
        let drew = drew_menu_button(cx, |cx| {
            DockLayout::h_split()
                .child(
                    DockLayout::tabs().panel_view(
                        panel_handle(MenuProbe::new(None, MenuEntries::Nothing, cx)),
                        cx,
                    ),
                    None,
                )
                .child(
                    DockLayout::tabs().panel_view(
                        panel_handle(MenuProbe::new(None, MenuEntries::Nothing, cx)),
                        cx,
                    ),
                    None,
                )
        });

        assert!(
            drew,
            "a group beside another can close its panel from the menu"
        );
    }

    /// The width of the tab bar's trailing controls for two plain panels in
    /// one group, with the layout locked or not.
    fn tab_bar_suffix_width(cx: &mut TestAppContext, locked: bool) -> Pixels {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        cx.update(|window, cx| {
            let layout = DockLayout::tabs()
                .panel_view(
                    panel_handle(MenuProbe::new(None, MenuEntries::Nothing, cx)),
                    cx,
                )
                .panel_view(
                    panel_handle(MenuProbe::new(None, MenuEntries::Nothing, cx)),
                    cx,
                );
            area.update(cx, |area, cx| {
                area.set_center(layout, window, cx);
                area.set_locked(locked, window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx.debug_bounds(TAB_BAR_SUFFIX_SELECTOR)
            .expect("a tab bar keeps its suffix")
            .size
            .width
    }

    #[gpui::test]
    fn a_tab_bar_without_controls_draws_no_divider(cx: &mut TestAppContext) {
        assert_eq!(
            tab_bar_suffix_width(cx, true),
            px(0.),
            "locked, no zoom, no entries: nothing to separate"
        );
    }

    #[gpui::test]
    fn a_tab_bar_with_controls_keeps_its_divider(cx: &mut TestAppContext) {
        assert!(
            tab_bar_suffix_width(cx, false) > px(0.),
            "unlocked, the group can close its panel from the menu"
        );
    }

    /// The labels of the menu's items, in order.
    fn menu_labels(menu: &PopupMenu) -> Vec<String> {
        menu.menu_items
            .iter()
            .filter_map(|item| match item {
                PopupMenuItem::Item { label, .. } => Some(label.to_string()),
                _ => None,
            })
            .collect()
    }

    /// Zoom is listed only when the panel puts it in the menu; a panel that
    /// puts it in the toolbar or offers none gets no disabled leftover.
    #[gpui::test]
    fn the_menu_lists_zoom_only_when_the_panel_puts_it_there(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (_, cx) = cx.add_window_view(|_, cx| Probe {
            focus_handle: cx.focus_handle(),
        });

        cx.update(|window, cx| {
            let menu = panel_menu(PopupMenu::new(cx), None, false, false, true, window, cx);
            assert_eq!(menu_labels(&menu), vec![t!("Dock.Close").to_string()]);

            let menu = panel_menu(PopupMenu::new(cx), None, false, false, false, window, cx);
            assert!(menu.is_empty(), "no zoom, no close, no entries");

            let menu = panel_menu(PopupMenu::new(cx), None, true, true, true, window, cx);
            assert_eq!(
                menu_labels(&menu),
                vec![
                    t!("Dock.Zoom Out").to_string(),
                    t!("Dock.Close").to_string()
                ]
            );
        });
    }

    /// The centre and the bottom dock share the centre column, and both get
    /// height.
    ///
    /// `DockSkin::center_frame` is a flex column holding the centre's root
    /// split and the bottom dock, and the centre's split frame sits between
    /// them. This pins that the frame carries a size at all: strip
    /// `split_frame` of both `size_full` and `flex_1` and every panel here
    /// measures zero. It does not pin *which* of the two does the work —
    /// either alone passes.
    #[gpui::test]
    fn the_centre_and_the_bottom_dock_share_the_column(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let centre = Rc::new(Cell::new(px(0.)));
        let bottom = Rc::new(Cell::new(px(0.)));
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let (centre_probe, bottom_probe) = (centre.clone(), bottom.clone());
        cx.update(|window, cx| {
            let centre_panel = MeasuredProbe::new(centre_probe, cx);
            let bottom_panel = MeasuredProbe::new(bottom_probe, cx);
            area.update(cx, |area, cx| {
                // A split inside a split, so the *nested* `split_frame` — the
                // one that sits inside a `resizable_panel` — is exercised too,
                // not only the centre's root.
                area.set_center(
                    DockLayout::v_split().child(
                        DockLayout::h_split().child(
                            DockLayout::tabs().panel_view(panel_handle(centre_panel), cx),
                            None,
                        ),
                        None,
                    ),
                    window,
                    cx,
                );
                area.set_dock(
                    DockPlacement::Bottom,
                    DockLayout::tabs().panel_view(panel_handle(bottom_panel), cx),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let window_height = cx.update(|window, _| window.viewport_size().height);
        assert!(
            centre.get() > px(0.),
            "the centre panel must receive height; it got {:?}",
            centre.get()
        );
        assert!(
            bottom.get() > px(0.),
            "the bottom dock's panel must receive height; it got {:?}",
            bottom.get()
        );
        assert!(
            centre.get() < window_height - px(150.),
            "the centre must give the 200px bottom dock its share; the centre \
             got {:?} of {window_height:?}",
            centre.get()
        );
    }

    /// Whichever slots of a split are hidden, the drawn ones fill it.
    ///
    /// `render_node` pins every slot but one to a fixed size and lets the
    /// remaining one absorb whatever the container has spare. Picking that
    /// slot by tree position alone picks a hidden one whenever the trailing
    /// container's panels are all hidden — nothing draws there, nothing
    /// grows, and the split stops short of its frame, showing a band of the
    /// frame's own background under the last visible panel. Hiding a slot is
    /// an everyday event: a panel that is only meaningful for some symbols
    /// answers `visible` with `false` for the rest.
    ///
    /// Every subset is covered because the defect is positional: only the
    /// cases that hide the trailing slot fail, and a test that hid one fixed
    /// slot would pass against a fix that only special-cased that slot.
    #[gpui::test]
    fn a_split_fills_its_container_whichever_slots_are_hidden(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let heights: Vec<Rc<Cell<Pixels>>> = (0..3).map(|_| Rc::new(Cell::new(px(0.)))).collect();
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let slots = heights.clone();
        let probes = cx.update(|window, cx| {
            let probes: Vec<_> = slots
                .iter()
                .map(|height| HideableProbe::new(height.clone(), cx))
                .collect();
            area.update(cx, |area, cx| {
                area.set_dock(
                    DockPlacement::Right,
                    probes.iter().zip([260., 320., 200.]).fold(
                        DockLayout::v_split(),
                        |split, (probe, size)| {
                            split.child(
                                DockLayout::tabs().panel_view(panel_handle(probe.clone()), cx),
                                Some(px(size)),
                            )
                        },
                    ),
                    window,
                    cx,
                );
                area.set_dock_size(DockPlacement::Right, px(380.), window, cx);
            });
            probes
        });
        cx.run_until_parked();
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, _| window.refresh());
            cx.update(|window, cx| crate::test_redraw(window, cx));
            cx.update(|window, cx| crate::test_redraw(window, cx));
        };
        draw(cx);

        let dock_height = cx.update(|window, _| window.viewport_size().height);
        // Each slot spends a tab bar out of its height and the probe under it
        // measures the rest, so the drawn slots account for the whole dock
        // once one tab bar per drawn slot is added back.
        let drawn: Pixels = heights.iter().map(|height| height.get()).sum();
        let bar = (dock_height - drawn) / 3.;
        assert!(
            bar > px(0.) && bar < px(60.),
            "the three slots fill the dock to begin with, one tab bar each; \
             that leaves {bar:?} per slot of {dock_height:?}"
        );

        // Every subset except "all three hidden", which gives the whole node
        // up to *its* parent and so has no container of its own to fill.
        for hidden in 1..0b111u8 {
            let shown = (0..3).filter(|slot| hidden & (1 << slot) == 0);
            cx.update(|_, cx| {
                for (slot, probe) in probes.iter().enumerate() {
                    // A sentinel, so a slot that stopped drawing is not read
                    // as one that kept the height it had.
                    heights[slot].set(px(-1.));
                    probe.update(cx, |probe, cx| {
                        probe.set_visible(hidden & (1 << slot) == 0, cx)
                    });
                }
            });
            cx.run_until_parked();
            draw(cx);

            let mut count = 0;
            let mut total = px(0.);
            for slot in shown {
                assert_ne!(
                    heights[slot].get(),
                    px(-1.),
                    "hiding {hidden:03b}: slot {slot} is shown and must draw"
                );
                count += 1;
                total += heights[slot].get();
            }
            let empty = dock_height - total - bar * count as f32;
            assert!(
                empty.abs() < px(1.),
                "hiding {hidden:03b}: the drawn slots must take the hidden \
                 ones' space between them; they left {empty:?} of \
                 {dock_height:?} empty"
            );
        }
    }

    /// The old dock installed `ToggleZoom` and `ClosePanel` on the tab panel
    /// itself; base installs neither, so the skin's `frame` is the only place
    /// the keybindings reach.
    #[gpui::test]
    fn the_zoom_action_reaches_the_group_through_the_skin(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let panel = cx.update(|window, cx| {
            let panel = Probe::new(cx);
            let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            panel
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            panel.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.run_until_parked();

        assert_eq!(cx.read(|cx| area.read(cx).is_zoomed()), false);
        cx.dispatch_action(ToggleZoom);
        cx.run_until_parked();
        assert_eq!(
            cx.read(|cx| area.read(cx).is_zoomed()),
            true,
            "the skin's frame is what carries the ToggleZoom handler"
        );

        cx.dispatch_action(ToggleZoom);
        cx.run_until_parked();
        assert_eq!(cx.read(|cx| area.read(cx).is_zoomed()), false);
    }

    /// Withholding the control withholds the whole affordance, keybinding
    /// included. The two halves of the zoom question are asked in one place —
    /// the skin's `frame` — so a doc claiming the action gets through anyway
    /// would send a panel author looking for a second switch that does not
    /// exist.
    #[gpui::test]
    fn the_zoom_action_refuses_a_panel_that_offers_no_control(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let panel = cx.update(|window, cx| {
            let panel = NoControlProbe::new(cx);
            let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            panel
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            panel.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.run_until_parked();

        cx.dispatch_action(ToggleZoom);
        cx.run_until_parked();
        assert_eq!(
            cx.read(|cx| area.read(cx).is_zoomed()),
            false,
            "no control means no zoom, however the zoom was asked for"
        );
    }

    /// The tab group's own frame has to be a flex column.
    ///
    /// gpui's default display is Block, and block layout ignores a child's
    /// `flex_grow`. With a plain `div()` frame the content region's `flex_1`
    /// does nothing, `#tab-content` sizes to its content, and its only child
    /// is the panel view positioned absolutely by `cached` — which
    /// contributes no content height. The whole chain resolves to zero and
    /// the dock draws a tab bar with nothing under it.
    ///
    /// This asserts a dimension, which the project's testing guidance
    /// discourages, because a zero-height content region is not a cosmetic
    /// difference: it is the panel not rendering at all, and no behavioral
    /// test in this crate can see it. `set_active` still fires, the layout
    /// still round-trips, and the window still opens.
    #[gpui::test]
    fn the_panel_content_region_gets_the_height_below_the_tab_bar(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let height = Rc::new(Cell::new(px(0.)));
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let measured = height.clone();
        cx.update(|window, cx| {
            let panel = MeasuredProbe::new(measured, cx);
            let layout = DockLayout::tabs().panel_view(panel_handle(panel), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let window_height = cx.update(|window, _| window.viewport_size().height);
        let content = height.get();
        assert!(
            content > px(0.),
            "the panel must receive height; it got {content:?} in a {window_height:?} window"
        );
        // The tab bar is 30px and the padded content region adds none for a
        // single tab, so the panel should get nearly the whole window.
        assert!(
            content > window_height - px(60.),
            "the panel should fill what the tab bar leaves; it got {content:?} \
             of {window_height:?}"
        );
    }

    /// A collapsed group is a strip of tabs with no content, and the actions
    /// act on content. The old `TabPanel::bind_actions` gated them the same
    /// way.
    ///
    /// The bottom dock, not a side one: a closed left or right dock draws
    /// nothing at all, so it would pass this whether or not the gate exists.
    #[gpui::test]
    fn a_collapsed_dock_ignores_the_zoom_action(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });

        let panel = cx.update(|window, cx| {
            let panel = Probe::new(cx);
            let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
            area.update(cx, |area, cx| {
                area.set_dock(DockPlacement::Bottom, layout, window, cx);
                area.toggle_dock(DockPlacement::Bottom, window, cx);
            });
            panel
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            panel.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.run_until_parked();

        cx.dispatch_action(ToggleZoom);
        cx.run_until_parked();
        assert_eq!(
            cx.read(|cx| area.read(cx).is_zoomed()),
            false,
            "a collapsed group installs no action handler"
        );
    }

    /// A panel that carries its own chrome declines the one-panel title bar
    /// and gets the whole group.
    #[gpui::test]
    fn a_panel_without_a_title_bar_gets_the_whole_group(cx: &mut TestAppContext) {
        struct Chromeless {
            focus_handle: FocusHandle,
            height: Rc<Cell<Pixels>>,
        }

        impl gpui_base::dock::Panel for Chromeless {
            fn panel_name(&self) -> &'static str {
                "Chromeless"
            }
        }

        impl Panel for Chromeless {
            fn title_bar(&self, _: &App) -> bool {
                false
            }
        }

        impl EventEmitter<PanelEvent> for Chromeless {}

        impl Focusable for Chromeless {
            fn focus_handle(&self, _: &App) -> FocusHandle {
                self.focus_handle.clone()
            }
        }

        impl Render for Chromeless {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let height = self.height.clone();
                div()
                    .size_full()
                    .on_prepaint(move |bounds, _, _| height.set(bounds.size.height))
            }
        }

        cx.update(|cx| crate::init(cx));

        let measure = |cx: &mut TestAppContext, chromeless: bool| -> Pixels {
            let height = Rc::new(Cell::new(px(0.)));
            let (area, cx) = cx.add_window_view(|window, cx| {
                let skin = DockSkin::new(cx);
                DockArea::new("skin", None, window, cx).with_renderer(skin)
            });
            let measured = height.clone();
            cx.update(|window, cx| {
                let panel: Arc<dyn gpui_base::dock::PanelView> = if chromeless {
                    panel_handle(cx.new(|cx| Chromeless {
                        focus_handle: cx.focus_handle(),
                        height: measured,
                    }))
                } else {
                    panel_handle(MeasuredProbe::new(measured, cx))
                };
                let layout = DockLayout::tabs().panel_view(panel, cx);
                area.update(cx, |area, cx| area.set_center(layout, window, cx));
            });
            cx.run_until_parked();
            cx.update(|window, cx| crate::test_redraw(window, cx));
            height.get()
        };

        let with_title = measure(cx, false);
        let without = measure(cx, true);
        assert!(with_title > px(0.), "the probe must have been drawn");
        assert_eq!(
            without,
            with_title + px(30.),
            "the 30px the title bar took go to the panel instead"
        );
    }

    /// The content region is padded below a tab strip and not below a title
    /// row, so the padding follows what the header draws — the visible panels
    /// and the panel style — not how many panels the group holds.
    #[gpui::test]
    fn content_padding_follows_the_tab_strip(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));

        // The height the first panel gets in a group of `count` panels, the
        // ones after it hidden when `hide_rest` is set.
        let measure =
            |cx: &mut TestAppContext, style: PanelStyle, count: usize, hide_rest: bool| {
                let height = Rc::new(Cell::new(px(0.)));
                let mut skin = None;
                let (area, cx) = cx.add_window_view(|window, cx| {
                    let this = DockSkin::new(cx);
                    skin = Some(this.clone());
                    DockArea::new("skin", None, window, cx).with_renderer(this)
                });
                let measured = height.clone();
                cx.update(|window, cx| {
                    skin.expect("built with the area")
                        .set_panel_style(style, cx);
                    let first = panel_handle(MeasuredProbe::new(measured, cx));
                    let layout =
                        (1..count).fold(DockLayout::tabs().panel_view(first, cx), |layout, _| {
                            let rest = HideableProbe::new(Rc::new(Cell::new(px(0.))), cx);
                            rest.update(cx, |rest, cx| rest.set_visible(!hide_rest, cx));
                            layout.panel_view(panel_handle(rest), cx)
                        });
                    area.update(cx, |area, cx| area.set_center(layout, window, cx));
                });
                cx.run_until_parked();
                cx.update(|window, cx| crate::test_redraw(window, cx));
                height.get()
            };

        let title_row = measure(cx, PanelStyle::Auto, 1, false);
        let tab_strip = measure(cx, PanelStyle::Auto, 2, false);
        assert!(
            tab_strip > px(0.) && tab_strip < title_row,
            "a tab strip pads the content below it: {tab_strip:?} vs {title_row:?}"
        );
        assert_eq!(
            measure(cx, PanelStyle::TabBar, 1, false),
            tab_strip,
            "a lone panel drawn with a tab strip is padded like two"
        );
        assert_eq!(
            measure(cx, PanelStyle::Auto, 2, true),
            title_row,
            "a hidden panel leaves a title row, unpadded like a lone panel"
        );
    }

    /// Panel with a chosen `closable` that records whether it was made active.
    struct TabProbe {
        focus_handle: FocusHandle,
        closable: bool,
        activated: Rc<Cell<bool>>,
    }

    impl TabProbe {
        fn new(closable: bool, cx: &mut App) -> Entity<Self> {
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
                closable,
                activated: Rc::new(Cell::new(false)),
            })
        }
    }

    impl gpui_base::dock::Panel for TabProbe {
        fn panel_name(&self) -> &'static str {
            "TabProbe"
        }

        fn closable(&self, _: &App) -> bool {
            self.closable
        }

        fn set_active(&mut self, active: bool, _: &mut Window, _: &mut Context<Self>) {
            if active {
                self.activated.set(true);
            }
        }
    }

    impl Panel for TabProbe {}

    impl EventEmitter<PanelEvent> for TabProbe {}

    impl Focusable for TabProbe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for TabProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    /// Render a two-tab group through the real [`DockSkin`] for the close
    /// button tests. The first tab is the panel under test; the second is a
    /// non-closable filler (a lone panel draws no tab bar) that never draws a
    /// close button, so the probe is unambiguous.
    fn close_button_bar(
        cx: &mut TestAppContext,
        closable: bool,
        enabled: bool,
    ) -> &mut VisualTestContext {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let renderer = DockSkin::new(cx);
            skin = Some(renderer.clone());
            DockArea::new("skin", None, window, cx).with_renderer(renderer)
        });
        let skin = skin.expect("skin constructed with the area");
        if enabled {
            cx.update(|_, cx| skin.set_close_button_visible(true, cx));
        }
        cx.update(|window, cx| {
            let under_test = TabProbe::new(closable, cx);
            let filler = TabProbe::new(false, cx);
            let layout = DockLayout::tabs()
                .panel_view(panel_handle(under_test), cx)
                .panel_view(panel_handle(filler), cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx
    }

    /// Whether the first tab drew a close button.
    fn drew_close_button(cx: &mut TestAppContext, closable: bool, enabled: bool) -> bool {
        let cx = close_button_bar(cx, closable, enabled);
        let button = cx.debug_bounds(CLOSE_BUTTON_SELECTOR);
        if enabled && closable {
            assert_eq!(
                button.as_ref().map(|bounds| bounds.size.width),
                Some(px(20.)),
                "the close button keeps the standard XS hover target"
            );
        }
        button.is_some()
    }

    /// A closable panel's tab carries a close (X) button.
    #[gpui::test]
    fn a_closable_panel_gets_a_close_button(cx: &mut TestAppContext) {
        assert!(
            drew_close_button(cx, true, true),
            "a closable panel's tab must draw a close button"
        );
    }

    /// A non-closable panel draws no close button (the gate is real).
    #[gpui::test]
    fn a_non_closable_panel_gets_no_close_button(cx: &mut TestAppContext) {
        assert!(
            !drew_close_button(cx, false, true),
            "a panel that reports itself non-closable must draw no close button"
        );
    }

    #[gpui::test]
    fn close_buttons_are_off_by_default(cx: &mut TestAppContext) {
        assert!(!drew_close_button(cx, true, false));
    }

    /// The X is an icon-only button, so a screen reader has nothing but the
    /// name the tab bar gives it.
    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn a_close_button_is_named_for_assistive_technology(cx: &mut TestAppContext) {
        let cx = close_button_bar(cx, true, true);
        let button = cx
            .update(|window, _| {
                gpui_base::test_support::find(
                    window,
                    &[],
                    &gpui::ElementId::from(("close-tab", 0usize)),
                )
            })
            .expect("a closable panel's tab draws a close button");
        let expected = t!("Dock.Close").to_string();
        assert_eq!(button.label(), Some(expected.as_str()));
    }

    #[gpui::test]
    fn close_button_visibility_updates_after_the_skin_setting_changes(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let renderer = DockSkin::new(cx);
            skin = Some(renderer.clone());
            DockArea::new("skin", None, window, cx).with_renderer(renderer)
        });
        let skin = skin.expect("skin constructed with the area");
        cx.update(|window, cx| {
            let panel = TabProbe::new(true, cx);
            let filler = TabProbe::new(false, cx);
            area.update(cx, |area, cx| {
                area.set_center(
                    DockLayout::tabs()
                        .panel_view(panel_handle(panel), cx)
                        .panel_view(panel_handle(filler), cx),
                    window,
                    cx,
                )
            });
        });

        for (visible, expected) in [(false, false), (true, true), (false, false)] {
            cx.update(|_, cx| skin.set_close_button_visible(visible, cx));
            cx.run_until_parked();
            cx.update(|window, cx| crate::test_redraw(window, cx));
            assert_eq!(cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_some(), expected);
        }
    }

    /// Clicking a non-active tab's close button removes that panel by id and
    /// does not select it (`stop_propagation`). The displayed tab is a
    /// non-closable filler, so the only close button is the one under test.
    #[gpui::test]
    fn clicking_a_close_button_removes_only_that_tab(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let renderer = DockSkin::new(cx);
            skin = Some(renderer.clone());
            DockArea::new("skin", None, window, cx).with_renderer(renderer)
        });
        cx.update(|_, cx| skin.unwrap().set_close_button_visible(true, cx));

        let (closable_id, filler_id, activated) = cx.update(|window, cx| {
            let filler = TabProbe::new(false, cx);
            let closable = TabProbe::new(true, cx);
            let activated = closable.read(cx).activated.clone();
            let filler_handle = panel_handle(filler);
            let closable_handle = panel_handle(closable);
            let ids = (closable_handle.panel_id(cx), filler_handle.panel_id(cx));
            // Filler at ix 0 is the displayed tab; the closable tab at ix 1 is
            // never active, so its close button is the only one drawn.
            let layout = DockLayout::tabs()
                .panel_view(filler_handle, cx)
                .panel_view(closable_handle, cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            (ids.0, ids.1, activated)
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        assert!(
            cx.update(|_, cx| area.read(cx).panel(closable_id).is_some()),
            "the closable tab starts owned by the area"
        );

        let button = cx
            .debug_bounds(CLOSE_BUTTON_SELECTOR)
            .expect("the non-active closable tab draws a close button");
        cx.simulate_mouse_down(button.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(button.center(), MouseButton::Left, Modifiers::none());
        cx.run_until_parked();

        assert!(
            cx.update(|_, cx| area.read(cx).panel(closable_id).is_none()),
            "the close click removes exactly the tab it belongs to"
        );
        assert!(
            cx.update(|_, cx| area.read(cx).panel(filler_id).is_some()),
            "the displayed filler tab is untouched"
        );
        assert!(
            !activated.get(),
            "stop_propagation keeps the close click from also selecting the tab"
        );
    }

    #[gpui::test]
    fn middle_click_closes_an_inactive_tab_without_a_close_button(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
        });

        let (active_id, inactive_id, activated) = cx.update(|window, cx| {
            let active = panel_handle(TabProbe::new(false, cx));
            let inactive = TabProbe::new(true, cx);
            let activated = inactive.read(cx).activated.clone();
            let inactive = panel_handle(inactive);
            let ids = (active.panel_id(cx), inactive.panel_id(cx));
            let layout = DockLayout::tabs()
                .panel_view(active, cx)
                .panel_view(inactive, cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            (ids.0, ids.1, activated)
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert!(cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_none());

        let active = cx.debug_bounds("dock-tab-0").expect("active tab").center();
        let inactive = cx
            .debug_bounds("dock-tab-1")
            .expect("inactive tab")
            .center();
        for (position, button, panel_id) in [
            (active, MouseButton::Middle, active_id),
            (inactive, MouseButton::Right, inactive_id),
        ] {
            cx.simulate_mouse_down(position, button, Modifiers::none());
            cx.simulate_mouse_up(position, button, Modifiers::none());
            cx.run_until_parked();
            assert!(cx.read(|cx| area.read(cx).panel(panel_id).is_some()));
        }

        cx.simulate_mouse_down(inactive, MouseButton::Middle, Modifiers::none());
        cx.simulate_mouse_up(inactive, MouseButton::Middle, Modifiers::none());
        cx.run_until_parked();
        cx.read(|cx| {
            let area = area.read(cx);
            assert!(area.panel(inactive_id).is_none());
            assert!(area.panel(active_id).is_some());
        });
        assert!(!activated.get(), "closing must not select the inactive tab");
    }

    #[gpui::test]
    fn middle_click_closes_active_tab_and_activates_remaining_tab(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
        });

        let (active_id, remaining_id, active_activated, remaining_activated) =
            cx.update(|window, cx| {
                let active = TabProbe::new(true, cx);
                let active_activated = active.read(cx).activated.clone();
                let active = panel_handle(active);
                let remaining = TabProbe::new(true, cx);
                let remaining_activated = remaining.read(cx).activated.clone();
                let remaining = panel_handle(remaining);
                let ids = (active.panel_id(cx), remaining.panel_id(cx));
                let layout = DockLayout::tabs()
                    .panel_view(active, cx)
                    .panel_view(remaining, cx);
                area.update(cx, |area, cx| area.set_center(layout, window, cx));
                (ids.0, ids.1, active_activated, remaining_activated)
            });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        assert!(active_activated.get(), "the first tab should be active");
        assert!(
            !remaining_activated.get(),
            "the remaining tab should be inactive"
        );

        let active = cx.debug_bounds("dock-tab-0").expect("active tab").center();
        cx.simulate_mouse_down(active, MouseButton::Middle, Modifiers::none());
        cx.simulate_mouse_up(active, MouseButton::Middle, Modifiers::none());
        cx.run_until_parked();

        cx.read(|cx| {
            let area = area.read(cx);
            assert!(area.panel(active_id).is_none());
            assert!(area.panel(remaining_id).is_some());
        });
        assert!(
            remaining_activated.get(),
            "closing the active tab should activate the remaining tab"
        );
    }

    /// A click is left to the tab bar's animated reveal: the skin's own snap
    /// for a changed tab would land the strip on the first frame and cut the
    /// animation short.
    #[gpui::test]
    fn a_clicked_tab_is_revealed_by_the_tab_bar_not_snapped(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            cx.set_reduce_motion(false);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(300.), px(300.)));
        cx.update(|window, cx| {
            let layout = (0..8).fold(DockLayout::tabs(), |layout, _| {
                layout.panel_view(panel_handle(Probe::new(cx)), cx)
            });
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        // `debug_bounds` takes a `'static` selector.
        let tab = |cx: &mut VisualTestContext, ix: usize| {
            cx.debug_bounds(format!("{TAB_SELECTOR}-{ix}").leak())
                .unwrap()
        };
        let first_left = |cx: &mut VisualTestContext| tab(cx, 0).left();
        let start = first_left(cx);
        // The tab that runs off the 300px window: only its first few pixels
        // show before the bar's toolbar.
        let clipped = (0..8)
            .map(|ix| tab(cx, ix))
            .find(|tab| tab.right() > px(300.))
            .unwrap();

        cx.simulate_click(
            clipped.origin + gpui::point(px(4.), px(16.)),
            Modifiers::none(),
        );
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert_eq!(first_left(cx), start, "the first frame has not snapped");

        let mut lefts = Vec::new();
        for _ in 0..60 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                crate::test_redraw(window, cx);
            });
            lefts.push(first_left(cx));
        }
        let end = *lefts.last().unwrap();
        assert!(end < start, "the strip scrolled");
        assert!(
            lefts.iter().any(|left| *left < start && *left > end),
            "the strip slid rather than jumped: {lefts:?}"
        );
    }

    /// The collapse button reports the user's toggle; a toggle made by code
    /// does not.
    #[gpui::test]
    fn the_collapse_button_reports_the_toggle(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("toggle", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(800.), px(600.)));
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            let center = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
            let left = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
            area.update(cx, |area, cx| {
                area.set_center(center, window, cx);
                area.set_dock(DockPlacement::Left, left, window, cx);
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
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let selector = format!("{DOCK_TOGGLE_SELECTOR}-{:?}", DockPlacement::Left).leak();
        let button = cx
            .debug_bounds(selector)
            .expect("the left dock offers a toggle");
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Left)));
        assert_eq!(*events.borrow(), vec![(DockPlacement::Left, false)]);

        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.toggle_dock(DockPlacement::Left, window, cx)
            });
        });
        cx.run_until_parked();
        assert_eq!(
            events.borrow().len(),
            1,
            "a toggle made by code is not reported"
        );
    }

    /// Clicking a tab on a collapsed bottom dock's strip opens the dock and
    /// reports it.
    #[gpui::test]
    fn opening_the_bottom_strip_reports_the_toggle(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("strip", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(800.), px(600.)));
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            // Two panels: a group with one panel draws its title, not a tab bar.
            let layout = DockLayout::tabs()
                .panel_view(panel_handle(Probe::new(cx)), cx)
                .panel_view(panel_handle(Probe::new(cx)), cx);
            area.update(cx, |area, cx| {
                area.set_dock(DockPlacement::Bottom, layout, window, cx);
                area.toggle_dock(DockPlacement::Bottom, window, cx);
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
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert!(!cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));

        let tab = cx
            .debug_bounds(format!("{TAB_SELECTOR}-0").leak())
            .expect("the collapsed strip still draws its tab");
        cx.simulate_click(tab.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(*events.borrow(), vec![(DockPlacement::Bottom, true)]);
    }

    /// An 800×600 area whose bottom dock is closed, leaving its strip along
    /// the bottom edge. Returns the skin to change its settings.
    fn collapsed_bottom_dock(
        cx: &mut TestAppContext,
        layouts: impl FnOnce(&mut App) -> (Option<DockLayout>, DockLayout),
    ) -> (Entity<DockArea>, Rc<DockSkin>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let renderer = DockSkin::new(cx);
            skin = Some(renderer.clone());
            DockArea::new("strip", None, window, cx).with_renderer(renderer)
        });
        cx.simulate_resize(gpui::size(px(800.), px(600.)));
        cx.update(|window, cx| {
            let (center, bottom) = layouts(cx);
            area.update(cx, |area, cx| {
                if let Some(center) = center {
                    area.set_center(center, window, cx);
                }
                area.set_dock(DockPlacement::Bottom, bottom, window, cx);
                if area.is_dock_open(DockPlacement::Bottom) {
                    area.toggle_dock(DockPlacement::Bottom, window, cx);
                }
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        (area, skin.expect("the skin was built"), cx)
    }

    fn probes(count: usize, cx: &mut App) -> DockLayout {
        (0..count).fold(DockLayout::tabs(), |layout, _| {
            layout.panel_view(panel_handle(Probe::new(cx)), cx)
        })
    }

    fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            from + gpui::point(px(20.), px(0.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    /// The strip reopens the dock whether or not the skin draws the toggle
    /// button.
    #[gpui::test]
    fn a_collapsed_strip_opens_without_the_toggle_button(cx: &mut TestAppContext) {
        let (area, skin, cx) = collapsed_bottom_dock(cx, |cx| (None, probes(2, cx)));
        cx.update(|window, cx| {
            skin.set_toggle_button_visible(false, cx);
            crate::test_redraw(window, cx);
        });

        let tab = cx
            .debug_bounds(format!("{TAB_SELECTOR}-0").leak())
            .expect("the collapsed strip draws its tab");
        cx.simulate_click(tab.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
    }

    /// Every group of a split bottom dock is drawn as part of the strip, so
    /// each one reopens the dock, not only the group holding the toggle.
    #[gpui::test]
    fn every_group_on_a_collapsed_strip_opens_the_dock(cx: &mut TestAppContext) {
        let (area, _skin, cx) = collapsed_bottom_dock(cx, |cx| {
            let bottom = DockLayout::h_split()
                .child(probes(2, cx), None)
                .child(probes(3, cx), None);
            (None, bottom)
        });

        // Only the right group has a third tab.
        let tab = cx
            .debug_bounds(format!("{TAB_SELECTOR}-2").leak())
            .expect("the right group draws its tabs on the strip");
        cx.simulate_click(tab.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));
    }

    /// A one-panel group draws a title row instead of tabs; on the strip the
    /// whole row reopens the dock, and its toggle button still opens it once.
    #[gpui::test]
    fn a_collapsed_title_row_opens_the_dock(cx: &mut TestAppContext) {
        let (area, skin, cx) = collapsed_bottom_dock(cx, |cx| (None, probes(1, cx)));
        cx.update(|window, cx| {
            skin.set_toggle_button_visible(false, cx);
            crate::test_redraw(window, cx);
        });

        let row = cx
            .debug_bounds(TITLE_SELECTOR)
            .expect("the collapsed strip draws the title row");
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));

        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.toggle_dock(DockPlacement::Bottom, window, cx)
            });
            skin.set_toggle_button_visible(true, cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        let button = cx
            .debug_bounds(format!("{DOCK_TOGGLE_SELECTOR}-{:?}", DockPlacement::Bottom).leak())
            .expect("the title row offers the toggle");
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)),
            "the button and the row must not both toggle the dock"
        );
    }

    /// A center whose two groups draw title rows, over a closed bottom dock
    /// of two one-panel groups, so every title row would be draggable if the
    /// strip allowed it. Returns the center's left panel and the bottom's
    /// right one.
    fn title_rows_over_a_collapsed_strip(
        cx: &mut TestAppContext,
    ) -> (Entity<DockArea>, PanelId, PanelId, &mut VisualTestContext) {
        let mut ids = None;
        let (area, _skin, cx) = collapsed_bottom_dock(cx, |cx| {
            let center_left = panel_handle(Probe::new(cx));
            let bottom_right = panel_handle(Probe::new(cx));
            ids = Some((center_left.panel_id(cx), bottom_right.panel_id(cx)));
            let center = DockLayout::h_split()
                .child(DockLayout::tabs().panel_view(center_left, cx), None)
                .child(probes(1, cx), None);
            let bottom = DockLayout::h_split()
                .child(probes(1, cx), None)
                .child(DockLayout::tabs().panel_view(bottom_right, cx), None);
            (Some(center), bottom)
        });
        let (center_left, bottom_right) = ids.expect("the panels were made");
        (area, center_left, bottom_right, cx)
    }

    fn holds(
        area: &Entity<DockArea>,
        placement: DockPlacement,
        panel: PanelId,
        cx: &mut VisualTestContext,
    ) -> bool {
        cx.read(|cx| {
            area.read(cx)
                .layout(placement)
                .and_then(|tree| tree.find_panel_node(panel))
                .is_some()
        })
    }

    // The strip runs along the bottom 29px of the 600px window; the center's
    // title rows are the top 30px. Each half is 400px wide.

    /// A panel dropped on a collapsed title row would vanish into the closed
    /// dock, so the row takes no drop, as the strip's tabs do not.
    #[gpui::test]
    fn a_collapsed_title_row_takes_no_drop(cx: &mut TestAppContext) {
        let (area, center_left, _, cx) = title_rows_over_a_collapsed_strip(cx);
        drag(
            cx,
            gpui::point(px(40.), px(15.)),
            gpui::point(px(460.), px(585.)),
        );
        assert!(holds(&area, DockPlacement::Center, center_left, cx));
    }

    /// A collapsed title row starts no drag, as the strip's tabs do not.
    #[gpui::test]
    fn a_collapsed_title_row_starts_no_drag(cx: &mut TestAppContext) {
        let (area, _, bottom_right, cx) = title_rows_over_a_collapsed_strip(cx);
        drag(
            cx,
            gpui::point(px(440.), px(585.)),
            gpui::point(px(460.), px(15.)),
        );
        assert!(holds(&area, DockPlacement::Bottom, bottom_right, cx));
    }

    /// A dock that refuses to close is not reported as toggled.
    #[gpui::test]
    fn a_refused_toggle_is_not_reported(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("refuse", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            let layout = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
            area.update(cx, |area, cx| {
                area.set_dock(DockPlacement::Left, layout, window, cx);
                area.set_dock_collapsible(DockPlacement::Left, false, window, cx);
            });
            let events = events.clone();
            cx.subscribe(&area, move |_, event: &crate::dock::DockToggleEvent, _| {
                events
                    .borrow_mut()
                    .push((event.placement(), event.is_open()));
            })
            .detach();
        });
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                toggle_dock_by_user(area, DockPlacement::Left, window, cx)
            });
        });
        cx.run_until_parked();
        assert!(cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Left)));
        assert!(events.borrow().is_empty());
    }

    /// A collapsed group offers no close button, though the same group does
    /// while open. Before/after collapse isolates `!collapsed`; nothing else
    /// changes.
    #[gpui::test]
    fn a_collapsed_group_draws_no_close_button_and_ignores_middle_click(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let mut skin = None;
        let (area, cx) = cx.add_window_view(|window, cx| {
            let renderer = DockSkin::new(cx);
            skin = Some(renderer.clone());
            DockArea::new("skin", None, window, cx).with_renderer(renderer)
        });
        cx.update(|_, cx| skin.unwrap().set_close_button_visible(true, cx));
        // Two closable panels so the group is draggable (not on its last
        // visible panel) and offers close buttons while open.
        let panel_id = cx.update(|window, cx| {
            let a = panel_handle(TabProbe::new(true, cx));
            let b = panel_handle(TabProbe::new(true, cx));
            let panel_id = a.panel_id(cx);
            let layout = DockLayout::tabs().panel_view(a, cx).panel_view(b, cx);
            area.update(cx, |area, cx| {
                area.set_dock(DockPlacement::Bottom, layout, window, cx);
                if !area.is_dock_open(DockPlacement::Bottom) {
                    area.toggle_dock(DockPlacement::Bottom, window, cx);
                }
            });
            panel_id
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert!(
            cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_some(),
            "an open group with two closable panels offers a close button"
        );

        // Collapse the bottom dock: its strip stays clickable, but the close
        // buttons on it must not.
        cx.update(|window, cx| {
            area.update(cx, |area, cx| {
                area.toggle_dock(DockPlacement::Bottom, window, cx)
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert!(
            cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_none(),
            "a collapsed group must not offer a close button"
        );

        let tab = cx
            .debug_bounds("dock-tab-0")
            .expect("collapsed tab")
            .center();
        cx.simulate_mouse_down(tab, MouseButton::Middle, Modifiers::none());
        cx.simulate_mouse_up(tab, MouseButton::Middle, Modifiers::none());
        cx.run_until_parked();
        cx.read(|cx| {
            let area = area.read(cx);
            assert!(area.panel(panel_id).is_some());
            assert!(!area.is_dock_open(DockPlacement::Bottom));
        });
    }

    /// #4197: a group showing one panel draws a title row instead of a tab
    /// strip, and that row has to take a dropped tab like the strip does.
    #[gpui::test]
    fn a_tab_dropped_on_a_one_panel_title_row_joins_that_group(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(800.), px(600.)));

        let (left, right) = cx.update(|window, cx| {
            let left = panel_handle(Probe::new(cx));
            let right = panel_handle(Probe::new(cx));
            let ids = (left.panel_id(cx), right.panel_id(cx));
            let layout = DockLayout::h_split()
                .child(DockLayout::tabs().panel_view(left, cx), None)
                .child(DockLayout::tabs().panel_view(right, cx), None);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            ids
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let group_of = |cx: &mut VisualTestContext, panel| {
            cx.update(|_, cx| {
                area.read(cx)
                    .layout(DockPlacement::Center)
                    .and_then(|tree| tree.find_panel_node(panel))
            })
        };
        assert_ne!(group_of(cx, left), group_of(cx, right));

        // Each half is 400px wide; the title rows are the top 30px. Grab the
        // left title near its start and release on the right title, clear of
        // its toolbar.
        let from = gpui::point(px(40.), px(15.));
        let to = gpui::point(px(460.), px(15.));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            gpui::point(px(60.), px(15.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();

        assert_eq!(
            group_of(cx, left),
            group_of(cx, right),
            "the dragged panel joins the group whose title row it was dropped on"
        );
    }

    #[gpui::test]
    fn a_tab_dropped_on_the_empty_part_of_a_tab_strip_joins_that_group(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(800.), px(600.)));

        let (left, right) = cx.update(|window, cx| {
            let left = panel_handle(Probe::new(cx));
            let left_2 = panel_handle(Probe::new(cx));
            let right = panel_handle(Probe::new(cx));
            let ids = (left.panel_id(cx), right.panel_id(cx));
            let layout = DockLayout::h_split()
                .child(
                    DockLayout::tabs()
                        .panel_view(left, cx)
                        .panel_view(left_2, cx),
                    None,
                )
                .child(DockLayout::tabs().panel_view(right, cx), None);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            ids
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let group_of = |cx: &mut VisualTestContext, panel| {
            cx.update(|_, cx| {
                area.read(cx)
                    .layout(DockPlacement::Center)
                    .and_then(|tree| tree.find_panel_node(panel))
            })
        };
        assert_ne!(group_of(cx, left), group_of(cx, right));

        // Grab the right group's one-panel title and release on the left
        // strip past its two tabs, clear of its toolbar.
        let from = gpui::point(px(440.), px(15.));
        let to = gpui::point(px(300.), px(15.));
        let last_tab = cx
            .debug_bounds(format!("{TAB_SELECTOR}-1").leak())
            .expect("the left strip draws its second tab");
        let suffix = cx
            .debug_bounds(TAB_BAR_SUFFIX_SELECTOR)
            .expect("the left strip draws its suffix");
        assert!(last_tab.right() < to.x && to.x < suffix.left());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            gpui::point(px(420.), px(15.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();

        assert_eq!(
            group_of(cx, left),
            group_of(cx, right),
            "the dragged panel joins the group whose empty strip it was dropped on"
        );
        let active = cx.update(|_, cx| {
            let area = area.read(cx);
            let tree = area.layout(DockPlacement::Center)?;
            match tree.find_node(tree.find_panel_node(right)?)?.kind() {
                PaneRef::Tabs { panels, active_ix } => panels.get(active_ix).copied(),
                PaneRef::Split { .. } => None,
            }
        });
        assert_eq!(
            active,
            Some(right),
            "a panel dropped on the empty strip becomes the active tab"
        );
    }

    /// Selecting a tab reveals it, whatever direction the strip runs.
    ///
    /// `ScrollHandle` indexes the strip's children in layout order. A
    /// right-to-left bar reverses its tabs and lays the trailing space out
    /// before them, so tab `ix` is not child `ix`; asking for `ix` scrolls to
    /// some other tab and leaves the selected one off screen.
    #[gpui::test]
    fn selecting_a_tab_reveals_it_in_a_right_to_left_strip(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            gpui_base::LayoutDirection::Rtl.set_global(cx);
        });
        let (area, cx) = cx.add_window_view(|window, cx| {
            DockArea::new("rtl-reveal", None, window, cx).with_renderer(DockSkin::new(cx))
        });
        cx.simulate_resize(gpui::size(px(300.), px(300.)));

        let last = cx.update(|window, cx| {
            let mut layout = DockLayout::tabs();
            let mut last = None;
            for _ in 0..8 {
                let panel = panel_handle(Probe::new(cx));
                last = Some(panel.panel_id(cx));
                layout = layout.panel_view(panel, cx);
            }
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
            last.expect("eight panels")
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        // Selecting it without a click: the tab bar's own reveal only runs for
        // clicks, so the group's skin is what has to bring it into view.
        cx.update(|window, cx| {
            area.update(cx, |area, cx| area.select_panel(last, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let tab = cx
            .debug_bounds(format!("{TAB_SELECTOR}-7").leak())
            .expect("the selected tab is drawn");
        let width = cx.update(|window, _| window.viewport_size().width);
        assert!(
            tab.left() >= px(0.),
            "the selected tab starts off screen: {tab:?} in a {width:?} bar"
        );
        assert!(
            tab.right() <= width,
            "the selected tab runs past the bar: {tab:?} in a {width:?} bar"
        );
    }
}
