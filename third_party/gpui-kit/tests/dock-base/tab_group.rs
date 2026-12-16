#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{
        AppContext as _, Entity, Modifiers, MouseButton, StatefulInteractiveElement as _,
        TestAppContext, VisualTestContext, point, px, size,
    };

    use super::*;
    use crate::dock::test_support::{
        PanelSignal, build_group, drain, drain_active, log_of, panel_id,
    };

    /// The node `build_group` gives its group.
    fn group_node() -> NodeId {
        NodeId::from_u64(1)
    }

    fn elsewhere() -> NodeId {
        NodeId::from_u64(7)
    }

    fn content_bounds() -> Bounds<Pixels> {
        Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(400.), px(300.)),
        }
    }

    /// Collect the group's outgoing intents as readable strings, so an
    /// assertion reads as the sentence the event means.
    fn record_events(
        group: &Entity<TabGroup>,
        cx: &mut VisualTestContext,
    ) -> Rc<RefCell<Vec<String>>> {
        let events: Rc<RefCell<Vec<String>>> = Rc::default();
        let sink = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(group, move |_, event: &TabGroupEvent, _| {
                sink.borrow_mut().push(describe(event));
            })
            .detach();
        });
        events
    }

    fn describe(event: &TabGroupEvent) -> String {
        match event {
            TabGroupEvent::Drop {
                panel,
                source,
                target,
            } => match target {
                InsertTarget::Tabs { node, ix, activate } => format!(
                    "drop panel {} from {} into tabs {} at {:?} activate={}",
                    panel.as_u64(),
                    source.as_u64(),
                    node.as_u64(),
                    ix,
                    activate
                ),
                InsertTarget::Split {
                    node, placement, ..
                } => format!(
                    "drop panel {} from {} split {} {}",
                    panel.as_u64(),
                    source.as_u64(),
                    node.as_u64(),
                    placement
                ),
            },
            TabGroupEvent::DragDrop { target, .. } => format!(
                "item onto {} at {:?}",
                target.node().as_u64(),
                target.placement()
            ),
            TabGroupEvent::ClosePanel { panel } => format!("close {}", panel.as_u64()),
            TabGroupEvent::ActiveChanged { ix } => format!("active {ix}"),
            TabGroupEvent::ZoomIn => "zoom in".into(),
            TabGroupEvent::ZoomOut => "zoom out".into(),
        }
    }

    #[gpui::test]
    fn a_group_announces_its_first_panel_active(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a"], cx);
        cx.run_until_parked();

        assert_eq!(drain_active(&log), vec![("a", true)]);
        let _ = (group, panels);
    }

    #[gpui::test]
    fn selecting_another_tab_deactivates_then_activates(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.run_until_parked();
        drain_active(&log);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| group.select_tab(1, window, cx));
        });
        cx.run_until_parked();

        assert_eq!(drain_active(&log), vec![("a", false), ("b", true)]);
    }

    #[gpui::test]
    fn the_context_snapshots_the_group_state(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

        let seen = cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                let context = group.context(cx);
                (
                    context.panels().len(),
                    context.active_ix(),
                    context.is_zoomed(),
                )
            })
        });

        assert_eq!(seen, (2, 0, false));
    }

    /// A panel hidden while it holds the displayed slot is still the panel
    /// told it is active; only what gets drawn falls back to a visible one.
    #[gpui::test]
    fn a_hidden_displayed_panel_is_still_the_active_one(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.update(|_, cx| {
            panels[0].update(cx, |panel, cx| panel.set_visible(false, cx));
        });
        cx.run_until_parked();

        assert_eq!(drain_active(&log), vec![("a", true)]);
        assert_eq!(
            cx.update(|_, cx| group.read(cx).active_panel(cx).unwrap().panel_name(cx)),
            "b",
            "rendering falls back to the first visible panel"
        );
    }

    /// `on_removed` is a departing panel's deactivation signal, so the group
    /// must not also announce `false` to it.
    #[gpui::test]
    fn a_panel_dropped_from_the_group_is_never_told_it_went_inactive(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.run_until_parked();
        drain(&log);

        cx.update(|window, cx| {
            let remaining: Vec<Arc<dyn PanelView>> = vec![Arc::new(panels[1].clone())];
            group.update(cx, |group, cx| {
                group.sync_from_tree(remaining, 0, window, cx)
            });
        });
        cx.run_until_parked();

        assert_eq!(drain_active(&log), vec![("b", true)]);
    }

    #[gpui::test]
    fn selecting_a_tab_that_is_not_there_changes_nothing(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.run_until_parked();
        drain_active(&log);
        let events = record_events(&group, cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| group.select_tab(5, window, cx));
        });
        cx.run_until_parked();

        assert_eq!(cx.update(|_, cx| group.read(cx).active_ix()), 0);
        assert!(events.borrow().is_empty());
        assert!(drain_active(&log).is_empty());
    }

    #[gpui::test]
    fn a_locked_group_can_be_neither_dragged_nor_dropped_into(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
            })
        });
        let unlocked = cx.update(|_, cx| {
            let context = group.read(cx).context(cx);
            (context.is_draggable(), context.is_droppable())
        });
        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(
                    TabGroupConstraints::in_split(false).dock_locked(true),
                    window,
                    cx,
                )
            })
        });
        let locked = cx.update(|_, cx| {
            let context = group.read(cx).context(cx);
            (context.is_draggable(), context.is_droppable())
        });

        assert_eq!(unlocked, (true, true));
        assert_eq!(locked, (false, false));
    }

    /// Zooming is a lock of its own: a zoomed group fills the dock, so there
    /// is nothing beside it to drop against.
    #[gpui::test]
    fn a_zoomed_group_takes_no_drops(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx);
                group.set_zoomed(true, window, cx);
            })
        });

        assert!(!cx.update(|_, cx| group.read(cx).context(cx).is_droppable()));
    }

    /// Dragging the last visible panel out of the only group would leave the
    /// dock empty and undroppable, so it is refused.
    #[gpui::test]
    fn the_only_groups_last_visible_panel_cannot_be_dragged_out(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(true), window, cx)
            })
        });
        let alone = cx.update(|_, cx| group.read(cx).context(cx).is_draggable());
        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
            })
        });
        let beside_others = cx.update(|_, cx| group.read(cx).context(cx).is_draggable());

        assert!(!alone);
        assert!(beside_others);
    }

    #[gpui::test]
    fn a_panel_from_another_group_lands_as_one_move(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| group.on_drop(&drag, None, true, cx));
        });
        cx.run_until_parked();

        assert_eq!(
            *events.borrow(),
            vec!["drop panel 99 from 7 into tabs 1 at None activate=true"]
        );
    }

    #[gpui::test]
    fn dropping_a_panel_back_onto_its_own_group_is_ignored(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        let events = record_events(&group, cx);

        let panel = panel_id(&panels[0], cx);
        let drag = DragPanel::new(panel, group_node());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| group.on_drop(&drag, None, true, cx));
        });
        cx.run_until_parked();

        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn a_hovering_split_turns_a_drop_into_a_split(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(
                    content_bounds(),
                    Some(Placement::Right),
                    drag.drag_session_id(),
                    DropPlaceholderBounds::for_placement(content_bounds(), None),
                    cx,
                );
                group.on_drop(&drag, None, true, cx);
            });
        });
        cx.run_until_parked();

        assert_eq!(*events.borrow(), vec!["drop panel 99 from 7 split 1 Right"]);
    }

    /// The tab bar reports the slot a drop landed on, and a slot always means
    /// "into these tabs" however the content area had resolved the cursor.
    #[gpui::test]
    fn a_tab_slot_overrides_the_hovering_split(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        let drag = DragPanel::new(PanelId::from_u64(99), elsewhere());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(
                    content_bounds(),
                    Some(Placement::Right),
                    drag.drag_session_id(),
                    DropPlaceholderBounds::for_placement(content_bounds(), None),
                    cx,
                );
                group.on_drop(&drag, Some(0), true, cx);
            });
        });
        cx.run_until_parked();

        assert_eq!(
            *events.borrow(),
            vec!["drop panel 99 from 7 into tabs 1 at Some(0) activate=true"]
        );
    }

    /// A lone panel splitting out of its own group would empty that group and
    /// refill it, which is no move at all.
    #[gpui::test]
    fn a_lone_panel_cannot_split_out_of_its_own_group(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        let drag = DragPanel::new(panel_id(&panels[0], cx), group_node());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(
                    content_bounds(),
                    Some(Placement::Right),
                    drag.drag_session_id(),
                    DropPlaceholderBounds::for_placement(content_bounds(), None),
                    cx,
                );
                group.on_drop(&drag, None, true, cx);
            });
        });
        cx.run_until_parked();

        assert!(events.borrow().is_empty());
    }

    /// Splitting the only visible panel out would leave the group holding
    /// nothing but hidden panels: an invisible slot.
    #[gpui::test]
    fn the_last_visible_panel_cannot_split_out_beside_hidden_ones(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.update(|_, cx| {
            panels[1].update(cx, |panel, cx| panel.set_visible(false, cx));
        });
        let events = record_events(&group, cx);

        let drag = DragPanel::new(panel_id(&panels[0], cx), group_node());
        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(
                    content_bounds(),
                    Some(Placement::Right),
                    drag.drag_session_id(),
                    DropPlaceholderBounds::for_placement(content_bounds(), None),
                    cx,
                );
                group.on_drop(&drag, None, true, cx);
            });
        });
        cx.run_until_parked();

        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn the_placeholder_replays_only_when_the_target_moves(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let bounds = content_bounds();
        let source = DropPlaceholderBounds::new(point(px(10.), px(10.)), size(px(96.), px(30.)));

        let sync = |placement: Option<Placement>, cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                group.update(cx, |group, cx| {
                    group.sync_drop_placeholder(bounds, placement, 42, source, cx);
                    group.drop_indicator.unwrap()
                })
            })
        };

        let first = sync(Some(Placement::Left), cx);
        let again = sync(Some(Placement::Left), cx);
        let moved = sync(Some(Placement::Right), cx);

        assert_eq!(first.epoch(), 0);
        assert_eq!(first.from(), source, "the first run flies in from the drag");
        assert_eq!(again.epoch(), 0, "an unchanged target keeps animating");
        assert_eq!(again.from(), source);
        assert_eq!(moved.epoch(), 1, "a moved target replays from where it was");
        assert_eq!(moved.from(), first.to());
        assert_eq!(
            moved.to(),
            DropPlaceholderBounds::for_placement(bounds, Some(Placement::Right))
        );
    }

    /// A drag moving within one drop zone produces the same indicator on
    /// every move, and must not redraw the group each time.
    #[gpui::test]
    fn an_unchanged_drop_indicator_does_not_redraw(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let redraws = Rc::new(std::cell::Cell::new(0));
        let _subscription = cx.update(|_, cx| {
            let redraws = redraws.clone();
            cx.observe(&group, move |_, _| redraws.set(redraws.get() + 1))
        });

        let sync = |placement: Option<Placement>, x: f32, cx: &mut VisualTestContext| {
            let source = DropPlaceholderBounds::new(point(px(x), px(10.)), size(px(96.), px(30.)));
            cx.update(|_, cx| {
                group.update(cx, |group, cx| {
                    group.sync_drop_placeholder(content_bounds(), placement, 42, source, cx)
                })
            });
        };

        sync(Some(Placement::Left), 10., cx);
        assert_eq!(redraws.get(), 1);
        sync(Some(Placement::Left), 20., cx);
        assert_eq!(redraws.get(), 1, "the pointer moved within the same zone");
        sync(Some(Placement::Right), 30., cx);
        assert_eq!(redraws.get(), 2, "the target moved");
    }

    /// The indicator is hit state, not a latch: a drag cancelled while
    /// hovering must not leave the placeholder painted.
    #[gpui::test]
    fn the_indicator_is_withheld_when_no_drag_is_in_flight(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);

        let (stored, published) = cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.sync_drop_placeholder(
                    content_bounds(),
                    Some(Placement::Top),
                    42,
                    DropPlaceholderBounds::for_placement(content_bounds(), None),
                    cx,
                );
                (
                    group.drop_indicator.is_some(),
                    group.context(cx).drop_indicator().is_some(),
                )
            })
        });

        assert!(stored);
        assert!(!published);
    }

    #[gpui::test]
    fn a_host_drag_reports_the_group_and_the_edge_it_resolved(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.emit_drag_drop(&AnyDrag::new(7u32), Some(Placement::Bottom), cx)
            });
        });
        cx.run_until_parked();

        assert_eq!(*events.borrow(), vec!["item onto 1 at Some(Bottom)"]);
    }

    #[gpui::test]
    fn closing_asks_the_container_rather_than_editing_the_group(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        let events = record_events(&group, cx);
        let panel = panel_id(&panels[1], cx);

        cx.update(|_, cx| {
            group.update(cx, |group, cx| {
                group.close_panel(panel, cx);
                // A panel that is not a member is not this group's to close.
                group.close_panel(PanelId::from_u64(4242), cx);
            });
        });
        cx.run_until_parked();

        assert_eq!(*events.borrow(), vec![format!("close {}", panel.as_u64())]);
        assert_eq!(
            cx.update(|_, cx| group.read(cx).panels().len()),
            2,
            "the group still holds both panels until the container edits the tree"
        );
    }

    #[gpui::test]
    fn zooming_toggles_and_tells_the_displayed_panel(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);
        let events = record_events(&group, cx);

        cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| group.update(cx, |group, cx| group.toggle_zoom(window, cx)));
        cx.run_until_parked();

        assert_eq!(*events.borrow(), vec!["zoom in", "zoom out"]);
        assert!(!cx.update(|_, cx| group.read(cx).is_zoomed()));
        assert_eq!(
            drain(&log)
                .into_iter()
                .filter(|(_, signal)| matches!(signal, PanelSignal::Zoomed(_)))
                .collect::<Vec<_>>(),
            vec![
                ("a", PanelSignal::Zoomed(true)),
                ("a", PanelSignal::Zoomed(false))
            ],
            "the old TabPanel sent this to itself, where the default no-op swallowed it"
        );
    }

    /// A real drag over a locked group must resolve nothing: base installs no
    /// drop handling on one, so the placement is never computed and the layout
    /// tree is never asked to move anything.
    #[gpui::test]
    fn a_drag_over_a_locked_group_resolves_nothing(cx: &mut TestAppContext) {
        let (group, _calls, cx) = build_skinned_group(&["a", "b"], cx);
        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(
                    TabGroupConstraints::in_split(false).dock_locked(true),
                    window,
                    cx,
                )
            })
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        drag_from_the_tab_into_the_content(cx);

        assert!(
            cx.update(|_, cx| group.read(cx).drop_indicator.is_none()),
            "a locked group installs no drag-move listener, so nothing resolved"
        );
    }

    /// `Dock::new` marks a dock's last group unclosable so the dock cannot be
    /// emptied out from under itself.
    #[gpui::test]
    fn a_group_the_container_sealed_shut_refuses_to_close(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a", "b"], cx);
        let events = record_events(&group, cx);
        let panel = panel_id(&panels[0], cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(
                    TabGroupConstraints::in_split(false).closable(false),
                    window,
                    cx,
                );
                group.close_panel(panel, cx);
            })
        });
        cx.run_until_parked();

        assert!(!cx.update(|_, cx| group.read(cx).context(cx).is_closable()));
        assert!(events.borrow().is_empty());
    }

    /// The last visible panel of the only group has nowhere to go, so it is
    /// not closable either — closing it would empty the region out from under
    /// itself. Placing a sibling beside the group makes the same panel
    /// closable again, which is what pins the reason to `alone` rather than to
    /// something else the sealed default also forbids.
    #[gpui::test]
    fn the_only_groups_last_panel_is_not_closable(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a"], cx);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(true), window, cx)
            })
        });
        let alone = cx.update(|_, cx| group.read(cx).context(cx).is_closable());

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
            })
        });
        let beside_a_sibling = cx.update(|_, cx| group.read(cx).context(cx).is_closable());

        assert!(!alone);
        assert!(beside_a_sibling);
    }

    /// A region that may be left empty lets its last panel be closed, but
    /// still not dragged out, and a lock still forbids both.
    #[gpui::test]
    fn an_emptiable_group_can_close_its_last_panel(cx: &mut TestAppContext) {
        let log = log_of();
        let (group, panels, cx) = build_group(&log, &["a"], cx);
        let panel = PanelId::from(panels[0].entity_id());

        let read = |constraints: TabGroupConstraints, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                group.update(cx, |group, cx| {
                    group.set_constraints(constraints, window, cx)
                })
            });
            cx.update(|_, cx| {
                let context = group.read(cx).context(cx);
                (
                    context.is_closable(),
                    context.is_panel_closable(panel, cx),
                    context.is_draggable(),
                )
            })
        };

        let emptiable = read(TabGroupConstraints::in_split(true).emptiable(true), cx);
        let locked = read(
            TabGroupConstraints::in_split(true)
                .emptiable(true)
                .dock_locked(true),
            cx,
        );

        assert_eq!(emptiable, (true, true, false));
        assert_eq!(locked, (false, false, false));
    }

    /// Collapsing takes the displayed panel off screen, and the active-state
    /// contract counts that as no panel being displayed.
    #[gpui::test]
    fn collapsing_deactivates_the_displayed_panel_and_expanding_restores_it(
        cx: &mut TestAppContext,
    ) {
        let log = log_of();
        let (group, _panels, cx) = build_group(&log, &["a", "b"], cx);
        cx.run_until_parked();
        assert_eq!(drain_active(&log), vec![("a", true)]);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(
                    TabGroupConstraints::in_split(false).collapsed(true),
                    window,
                    cx,
                )
            })
        });
        cx.run_until_parked();
        assert_eq!(drain_active(&log), vec![("a", false)]);

        cx.update(|window, cx| {
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx)
            })
        });
        cx.run_until_parked();
        assert_eq!(drain_active(&log), vec![("a", true)]);
    }

    // ---- the renderer seam ----

    /// Where `RecordingRenderer` puts its content frame. Deliberately not the
    /// window's own origin or size, so a listener on the outer frame would
    /// report different bounds.
    fn skin_content() -> Bounds<Pixels> {
        Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(400.), px(300.)),
        }
    }

    /// A skin that records which hooks base calls, and lays its two frames out
    /// at known coordinates so a test can tell them apart by hit geometry.
    struct RecordingRenderer {
        calls: Rc<RefCell<Vec<&'static str>>>,
    }

    impl RecordingRenderer {
        fn saw(&self, call: &'static str) {
            self.calls.borrow_mut().push(call);
        }
    }

    impl TabGroupRenderer for RecordingRenderer {
        fn frame(&self, _: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
            self.saw("frame");
            div().id("skin-frame").relative().size_full()
        }

        fn content_frame(&self, _: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
            self.saw("content_frame");
            div()
                .id("skin-content")
                .absolute()
                .left(skin_content().origin.x)
                .top(skin_content().origin.y)
                .w(skin_content().size.width)
                .h(skin_content().size.height)
        }

        fn render_tab_bar(
            &self,
            group: &TabGroupContext,
            _: &mut Window,
            cx: &mut App,
        ) -> AnyElement {
            self.saw("tab_bar");
            div()
                .id("skin-tab")
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(px(80.))
                .h(px(24.))
                .when_some(group.drag_panel(0, cx), |this, drag| {
                    this.on_drag(drag, |drag, offset, _, cx| {
                        drag.set_drag_offset(offset);
                        cx.new(|_| drag.clone())
                    })
                })
                .into_any_element()
        }

        fn render_active_panel(
            &self,
            panel: AnyView,
            _: &TabGroupContext,
            _: &mut Window,
            _: &mut App,
        ) -> AnyElement {
            self.saw("active_panel");
            panel.into_any_element()
        }

        fn render_empty(
            &self,
            _: &TabGroupContext,
            _: &mut Window,
            _: &mut App,
        ) -> Option<AnyElement> {
            self.saw("empty");
            None
        }

        fn render_drop_indicator(
            &self,
            _: DropIndicator,
            _: &mut Window,
            _: &mut App,
        ) -> Option<AnyElement> {
            self.saw("drop_indicator");
            None
        }
    }

    fn build_skinned_group<'a>(
        names: &[&'static str],
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<TabGroup>,
        Rc<RefCell<Vec<&'static str>>>,
        &'a mut VisualTestContext,
    ) {
        let calls: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let renderer = Rc::new(RecordingRenderer {
            calls: calls.clone(),
        });
        let (group, cx) = cx.add_window_view(|window, cx| {
            TabGroup::new(NodeId::from_u64(1), window, cx).with_renderer(renderer)
        });

        let names = names.to_vec();
        let log = log_of();
        cx.update(|window, cx| {
            let views: Vec<Arc<dyn PanelView>> = names
                .iter()
                .map(|name| {
                    Arc::new(crate::dock::test_support::TestPanel::logging(
                        name, &log, cx,
                    )) as _
                })
                .collect();
            group.update(cx, |group, cx| {
                group.set_constraints(TabGroupConstraints::in_split(false), window, cx);
                group.sync_from_tree(views, 0, window, cx);
            });
        });
        cx.run_until_parked();
        calls.borrow_mut().clear();

        (group, calls, cx)
    }

    /// Press on the skin's tab, start the drag, and move into the right-hand
    /// third of `skin_content()`.
    fn drag_from_the_tab_into_the_content(cx: &mut VisualTestContext) {
        cx.simulate_mouse_down(
            point(px(20.), px(10.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(
            point(px(30.), px(14.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(
            point(px(450.), px(200.)),
            MouseButton::Left,
            Modifiers::none(),
        );
    }

    /// The composition contract every later renderer copies: which hooks base
    /// calls, and in what order.
    #[gpui::test]
    fn the_renderer_composes_frame_then_tab_bar_then_content(cx: &mut TestAppContext) {
        let (_group, calls, cx) = build_skinned_group(&["a"], cx);

        cx.update(|window, cx| window.draw(cx).clear(cx));

        assert_eq!(
            *calls.borrow(),
            vec!["frame", "tab_bar", "content_frame", "active_panel"],
            "the tab bar is a sibling of the content, not a child of it"
        );
    }

    /// With nothing to display base asks for the empty element instead of the
    /// active panel, and never for both.
    #[gpui::test]
    fn an_empty_group_asks_the_renderer_for_its_empty_state(cx: &mut TestAppContext) {
        let (_group, calls, cx) = build_skinned_group(&[], cx);

        cx.update(|window, cx| window.draw(cx).clear(cx));

        assert_eq!(
            *calls.borrow(),
            vec!["frame", "tab_bar", "content_frame", "empty"]
        );
    }

    /// The drop listeners must sit on the content frame, not the outer frame:
    /// a drag over the group resolves against the content frame's own bounds,
    /// which the skin — not base — decides.
    #[gpui::test]
    fn the_content_frame_is_what_a_drag_is_measured_against(cx: &mut TestAppContext) {
        let (group, calls, cx) = build_skinned_group(&["a", "b"], cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        drag_from_the_tab_into_the_content(cx);

        let indicator = cx
            .update(|_, cx| group.read(cx).drop_indicator)
            .expect("the content frame's drag-move listener ran");

        assert_eq!(
            indicator.bounds(),
            skin_content(),
            "measured against the content frame, not the full-size outer frame"
        );
        assert_eq!(indicator.placement(), Some(Placement::Right));

        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            calls.borrow().contains(&"drop_indicator"),
            "a published indicator is handed to the renderer to draw"
        );
    }

    /// A drop landing on the content frame reports a move the container can
    /// apply, and clears the hover state behind it.
    #[gpui::test]
    fn dropping_on_the_content_frame_reports_the_move(cx: &mut TestAppContext) {
        let (group, _calls, cx) = build_skinned_group(&["a", "b"], cx);
        let events = record_events(&group, cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        drag_from_the_tab_into_the_content(cx);
        cx.simulate_mouse_up(
            point(px(450.), px(200.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();

        assert_eq!(events.borrow().len(), 1, "got {:?}", events.borrow());
        assert!(
            events.borrow()[0].ends_with("split 1 Right"),
            "got {:?}",
            events.borrow()
        );
        assert!(cx.update(|_, cx| group.read(cx).drop_indicator.is_none()));
    }
}
