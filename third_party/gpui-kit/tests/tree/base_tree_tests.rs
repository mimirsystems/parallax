#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AppContext as _, Modifiers, MouseUpEvent, Pixels, Point, Subscription, TestAppContext,
        VisualTestContext, point, px,
    };

    struct EventCollector {
        events: Rc<RefCell<Vec<TreeEvent>>>,
        _subscription: Subscription,
    }

    impl EventCollector {
        fn new(state: &Entity<TreeState>, cx: &mut Context<Self>) -> Self {
            let events = Rc::new(RefCell::new(Vec::new()));
            let captured = events.clone();
            let subscription = cx.subscribe(state, move |_, _, event, _| {
                captured.borrow_mut().push(event.clone());
            });
            Self {
                events,
                _subscription: subscription,
            }
        }
    }

    impl Render for EventCollector {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[test]
    fn clones_share_state_and_ancestors_keep_nearest_first_order() {
        let leaf = TreeItem::new("leaf", "Leaf");
        let branch = TreeItem::new("branch", "Branch").child(leaf.clone());
        let root = TreeItem::new("root", "Root").child(branch);

        leaf.clone().disabled(true).expanded(true);
        assert!(leaf.is_disabled());
        assert!(leaf.is_expanded());

        let ancestors = root.ancestors(&"leaf".into()).unwrap();
        assert_eq!(
            ancestors
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["branch", "root"]
        );
    }

    #[gpui::test]
    fn state_flattens_expanded_items_and_resets_selection(cx: &mut gpui::TestAppContext) {
        let items = vec![
            TreeItem::new("src", "src")
                .expanded(true)
                .child(TreeItem::new("src/lib.rs", "lib.rs")),
            TreeItem::new("README.md", "README.md"),
        ];
        let state = cx.new(|cx| TreeState::new(cx).items(items));

        state.update(cx, |state, cx| {
            assert_eq!(state.entries.len(), 3);
            assert_eq!(state.entries[1].depth(), 1);
            state.set_selected_index(Some(1), cx);
            state.set_items(vec![TreeItem::new("Cargo.toml", "Cargo.toml")], cx);
            assert_eq!(state.selected_index(), None);
            assert_eq!(state.entries.len(), 1);
        });
    }

    #[gpui::test]
    fn selecting_hidden_item_expands_its_ancestors(cx: &mut gpui::TestAppContext) {
        let target = TreeItem::new("src/ui/tree.rs", "tree.rs");
        let root =
            TreeItem::new("src", "src").child(TreeItem::new("src/ui", "ui").child(target.clone()));
        let state = cx.new(|cx| TreeState::new(cx).items(vec![root]));

        state.update(cx, |state, cx| {
            state.set_selected_item(Some(&target), cx);
            assert_eq!(state.entries.len(), 3);
            assert_eq!(
                state.selected_item().map(|item| item.id.as_str()),
                Some("src/ui/tree.rs")
            );
        });
    }

    #[gpui::test]
    fn revealing_item_under_later_root_keeps_other_subtrees(cx: &mut gpui::TestAppContext) {
        let guide = TreeItem::new("docs/guide", "guide").child(TreeItem::new("docs/guide/a", "a"));
        let docs = TreeItem::new("docs", "docs").expanded(true).child(guide);
        let ui = TreeItem::new("src/ui", "ui").child(TreeItem::new("src/ui/tree.rs", "tree.rs"));
        let src = TreeItem::new("src", "src").child(ui);
        let state = cx.new(|cx| TreeState::new(cx).items(vec![docs, src]));

        state.update(cx, |state, cx| {
            assert_eq!(state.entries.len(), 3);
            state.reveal_item(&"src/ui/tree.rs".into(), gpui::ScrollStrategy::Top, cx);
            assert_eq!(
                state
                    .entries
                    .iter()
                    .map(|entry| (entry.item().id.as_str(), entry.depth()))
                    .collect::<Vec<_>>(),
                vec![
                    ("docs", 0),
                    ("docs/guide", 1),
                    ("src", 0),
                    ("src/ui", 1),
                    ("src/ui/tree.rs", 2),
                ]
            );
            assert!(state.entries[0].is_folder());
            assert_eq!(state.entries[0].item().children.len(), 1);

            state.toggle_expand(1, cx);
            assert_eq!(state.index_of(&"docs/guide/a".into()), Some(2));
        });
    }

    #[gpui::test]
    fn revealing_an_item_keeps_the_selected_entry(cx: &mut gpui::TestAppContext) {
        let docs = TreeItem::new("docs", "docs")
            .child(TreeItem::new("docs/guide", "guide").child(TreeItem::new("docs/guide/a", "a")));
        let src = TreeItem::new("src", "src");
        let state = cx.new(|cx| TreeState::new(cx).items(vec![docs, src]));

        state.update(cx, |state, cx| {
            state.set_selected_index(Some(1), cx);
            assert_eq!(
                state.selected_item().map(|item| item.id.as_str()),
                Some("src")
            );

            // Expanding the earlier root inserts entries before the selected
            // one; the selection must keep pointing at the same item.
            state.reveal_item(&"docs/guide/a".into(), gpui::ScrollStrategy::Top, cx);

            assert_eq!(state.entries.len(), 4);
            assert_eq!(
                state.selected_item().map(|item| item.id.as_str()),
                Some("src"),
                "revealing another item must not move the selection"
            );
        });
    }

    #[gpui::test]
    fn arrow_keys_expand_toward_the_end_edge(cx: &mut gpui::TestAppContext) {
        let (state, cx) = cx.add_window_view(|_, cx| TreeState::new(cx));
        for (direction, expand, collapse) in [
            (LayoutDirection::Ltr, "right", "left"),
            (LayoutDirection::Rtl, "left", "right"),
        ] {
            let press = |key: &str, cx: &mut VisualTestContext| {
                cx.update(|window, cx| {
                    state.update(cx, |s, cx| match key {
                        "left" => s.on_action_left(&SelectLeft, window, cx),
                        _ => s.on_action_right(&SelectRight, window, cx),
                    })
                });
                state.read_with(cx, |s, _| s.entries.len() > 1)
            };
            cx.update(|_, cx| {
                direction.set_global(cx);
                state.update(cx, |s, cx| {
                    s.set_items(
                        vec![TreeItem::new("src", "src").child(TreeItem::new("lib.rs", "lib.rs"))],
                        cx,
                    );
                    s.set_selected_index(Some(0), cx);
                });
            });
            assert!(
                !press(collapse, cx),
                "{direction:?}: {collapse} keeps it collapsed"
            );
            assert!(press(expand, cx), "{direction:?}: {expand} expands");
            assert!(
                press(expand, cx),
                "{direction:?}: {expand} keeps it expanded"
            );
            assert!(!press(collapse, cx), "{direction:?}: {collapse} collapses");
        }
    }

    #[gpui::test]
    fn the_first_arrow_key_selects_from_the_matching_end(cx: &mut gpui::TestAppContext) {
        let (state, cx) = cx.add_window_view(|_, cx| {
            TreeState::new(cx).items(vec![
                TreeItem::new("a", "a"),
                TreeItem::new("b", "b"),
                TreeItem::new("c", "c"),
            ])
        });
        let press = |key: &str, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                state.update(cx, |state, cx| match key {
                    "up" => state.on_action_up(&SelectUp, window, cx),
                    _ => state.on_action_down(&SelectDown, window, cx),
                })
            });
            state.read_with(cx, |state, _| state.selected_index())
        };

        // Nothing is selected yet: Down starts at the first entry and Up at
        // the last, instead of stepping off an unselected start.
        assert_eq!(press("down", cx), Some(0));
        assert_eq!(press("up", cx), Some(2));

        cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_index(None, cx)));
        assert_eq!(press("up", cx), Some(2));

        // An empty tree has nothing to select, so the arrows leave the
        // selection alone.
        cx.update(|_, cx| state.update(cx, |state, cx| state.set_items(Vec::new(), cx)));
        assert_eq!(press("down", cx), None);
        assert_eq!(press("up", cx), None);
    }

    /// The arrow keys skip a disabled entry, as the pointer path and the
    /// other roving widgets (`Tabs`, `RadioGroup`, the menu) already do, so
    /// the selection never rests on an entry no input can activate.
    #[gpui::test]
    fn arrow_keys_skip_disabled_entries(cx: &mut gpui::TestAppContext) {
        let (state, cx) = cx.add_window_view(|_, cx| TreeState::new(cx));
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.set_items(
                    vec![
                        TreeItem::new("a", "a"),
                        TreeItem::new("b", "b").disabled(true),
                        TreeItem::new("c", "c"),
                    ],
                    cx,
                );
            });
        });
        let press = |key: &str, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                state.update(cx, |state, cx| match key {
                    "up" => state.on_action_up(&SelectUp, window, cx),
                    _ => state.on_action_down(&SelectDown, window, cx),
                })
            });
            state.read_with(cx, |state, _| state.selected_index())
        };

        // Nothing is selected yet: Down starts at the first entry.
        assert_eq!(press("down", cx), Some(0));
        // The disabled middle entry is passed over in both directions, and
        // each end wraps onto the other.
        assert_eq!(press("down", cx), Some(2), "Down skips the disabled entry");
        assert_eq!(press("down", cx), Some(0), "Down wraps");
        assert_eq!(press("up", cx), Some(2), "Up wraps");
        assert_eq!(press("up", cx), Some(0), "Up skips the disabled entry");
    }

    /// A disabled entry is inert for the keyboard as it is for the pointer:
    /// the arrow keys and Confirm must not expand or collapse it.
    #[gpui::test]
    fn a_disabled_entry_ignores_keyboard_expansion(cx: &mut gpui::TestAppContext) {
        let (state, cx) = cx.add_window_view(|_, cx| TreeState::new(cx));
        let collector = cx.new(|cx| EventCollector::new(&state, cx));
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_items(
                    vec![
                        TreeItem::new("src", "src")
                            .disabled(true)
                            .child(TreeItem::new("src/lib.rs", "lib.rs")),
                    ],
                    cx,
                );
                state.set_selected_index(Some(0), cx);
                state.on_action_right(&SelectRight, window, cx);
                state.on_action_left(&SelectLeft, window, cx);
                state.on_action_confirm(&Confirm { secondary: false }, window, cx);
            });
        });

        state.read_with(cx, |state, _| {
            assert_eq!(state.entries.len(), 1, "a disabled entry must not expand");
        });
        let events = collector.read_with(cx, |collector, _| collector.events.borrow().clone());
        assert!(events.is_empty(), "no expansion event: {events:?}");
    }

    struct TreeHarness {
        state: Entity<TreeState>,
        draggable: bool,
    }

    struct DraggedEntry;

    impl Render for DraggedEntry {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    impl Render for TreeHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let draggable = self.draggable;
            div().size_full().child(
                Tree::new(&self.state)
                    .size_full()
                    .list_style(StyleRefinement::default().size_full())
                    .item(move |ix, _, _, _, _| {
                        div()
                            .id(("tree-entry", ix))
                            .debug_selector(move || format!("tree-entry-{ix}"))
                            .h(px(20.))
                            .w_full()
                            .when(draggable, |this| {
                                this.on_drag(ix, |_, _, _, cx| cx.new(|_| DraggedEntry))
                            })
                            .into_any_element()
                    }),
            )
        }
    }

    /// Paints a tree of `items` in a test window and returns the center of
    /// its first entry.
    fn open_tree(
        cx: &mut TestAppContext,
        items: Vec<TreeItem>,
        draggable: bool,
    ) -> (Entity<TreeState>, &mut VisualTestContext, Point<Pixels>) {
        let state = cx.new(|cx| TreeState::new(cx).items(items));
        let (_, cx) = cx.add_window_view({
            let state = state.clone();
            move |_, _| TreeHarness { state, draggable }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let entry = cx
            .debug_bounds("tree-entry-0")
            .expect("the first entry is painted")
            .center();
        (state, cx, entry)
    }

    fn folder() -> TreeItem {
        TreeItem::new("src", "src").child(TreeItem::new("src/lib.rs", "lib.rs"))
    }

    struct CompactTreeHarness {
        state: Entity<TreeState>,
    }

    impl Render for CompactTreeHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                Tree::new(&self.state)
                    .w(px(200.))
                    .h(px(100.))
                    .list_style(StyleRefinement::default().size_full())
                    .item(|ix, _, _, _, _| {
                        div()
                            .id(("tree-entry", ix))
                            .debug_selector(move || format!("tree-entry-{ix}"))
                            .h(px(20.))
                            .w_full()
                            .into_any_element()
                    }),
            )
        }
    }

    #[gpui::test]
    fn clicking_an_entry_clears_the_right_clicked_highlight(cx: &mut TestAppContext) {
        let (state, cx, entry) =
            open_tree(cx, vec![folder(), TreeItem::new("readme", "readme")], false);

        cx.simulate_mouse_down(entry, MouseButton::Right, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.right_clicked_ix, Some(0));
        });

        // A click on another entry (a leaf, which does not rebuild the
        // entries) dismisses the row menu; its outline must go with it.
        let leaf = cx
            .debug_bounds("tree-entry-1")
            .expect("the second entry is painted")
            .center();
        cx.simulate_click(leaf, Modifiers::default());

        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), Some(1));
            assert_eq!(
                state.right_clicked_ix, None,
                "clicking another entry clears the right-click highlight"
            );
        });
    }

    #[gpui::test]
    fn clicking_outside_the_tree_clears_the_right_clicked_highlight(cx: &mut TestAppContext) {
        let state = cx.new(|cx| TreeState::new(cx).items(vec![folder()]));
        let (_, cx) = cx.add_window_view({
            let state = state.clone();
            move |_, _| CompactTreeHarness { state }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let entry = cx
            .debug_bounds("tree-entry-0")
            .expect("the first entry is painted")
            .center();
        cx.simulate_mouse_down(entry, MouseButton::Right, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.right_clicked_ix, Some(0));
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        // A press outside the tree dismisses the row menu; its outline must
        // go with it, as it does in `List`.
        let outside = point(px(400.), px(300.));
        cx.simulate_mouse_down(outside, MouseButton::Left, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.right_clicked_ix, None);
        });
    }

    #[gpui::test]
    fn the_focus_handle_tells_whether_the_tree_has_focus(cx: &mut TestAppContext) {
        let (state, cx, entry) = open_tree(cx, vec![folder()], false);
        let handle = state.read_with(cx, |state, cx| state.focus_handle(cx));
        cx.update(|window, _| assert!(!handle.is_focused(window)));

        cx.simulate_click(entry, Modifiers::default());
        cx.update(|window, _| assert!(handle.is_focused(window)));
    }

    #[gpui::test]
    fn entries_select_and_toggle_on_click_not_mouse_down(cx: &mut TestAppContext) {
        let (state, cx, entry) = open_tree(cx, vec![folder()], false);

        // A press alone (e.g. the start of a drag) must not select or expand.
        cx.simulate_mouse_down(entry, MouseButton::Left, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), None);
            assert_eq!(state.entries.len(), 1);
        });
        // Releasing away from the entry cancels the click.
        cx.simulate_event(MouseUpEvent {
            position: point(px(10.), px(500.)),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        state.read_with(cx, |state, _| assert_eq!(state.selected_index(), None));

        cx.simulate_click(entry, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), Some(0));
            assert_eq!(state.entries.len(), 2);
        });
    }

    #[gpui::test]
    fn dragging_an_entry_with_on_drag_does_not_select_or_toggle_it(cx: &mut TestAppContext) {
        let (state, cx, entry) = open_tree(cx, vec![folder()], true);

        // Start a drag, then drop it back on the entry it started from.
        cx.simulate_mouse_down(entry, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(
            entry + point(px(8.), px(0.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(entry, MouseButton::Left, Modifiers::default());

        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), None);
            assert_eq!(state.entries.len(), 1);
        });
    }

    #[gpui::test]
    fn right_click_neither_selects_nor_toggles(cx: &mut TestAppContext) {
        let (state, cx, entry) = open_tree(cx, vec![folder()], false);

        cx.simulate_mouse_down(entry, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(entry, MouseButton::Right, Modifiers::default());

        state.read_with(cx, |state, _| {
            assert_eq!(state.right_clicked_ix, Some(0));
            assert_eq!(state.selected_index(), None);
            assert_eq!(state.entries.len(), 1);
        });
    }

    #[gpui::test]
    fn clicking_a_disabled_entry_does_nothing(cx: &mut TestAppContext) {
        let (state, cx, entry) = open_tree(cx, vec![folder().disabled(true)], false);

        cx.simulate_click(entry, Modifiers::default());

        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), None);
            assert_eq!(state.entries.len(), 1);
        });
    }

    #[gpui::test]
    fn toggling_folder_rebuilds_visible_entries(cx: &mut gpui::TestAppContext) {
        let root = TreeItem::new("src", "src").child(TreeItem::new("src/lib.rs", "lib.rs"));
        let state = cx.new(|cx| TreeState::new(cx).items(vec![root]));

        state.update(cx, |state, cx| {
            state.toggle_expand(0, cx);
            assert_eq!(state.entries.len(), 2);
            state.toggle_expand(0, cx);
            assert_eq!(state.entries.len(), 1);
        });
    }

    #[gpui::test]
    fn expansion_events_preserve_ids_and_set_items_stays_silent(cx: &mut gpui::TestAppContext) {
        let root = TreeItem::new("src", "src").child(TreeItem::new("src/lib.rs", "lib.rs"));
        let state = cx.new(|cx| TreeState::new(cx).items(vec![root]));
        let collector = cx.new(|cx| EventCollector::new(&state, cx));

        state.update(cx, |state, cx| {
            state.toggle_expand(0, cx);
            state.toggle_expand(0, cx);
            state.set_items(vec![TreeItem::new("README.md", "README.md")], cx);
        });

        let events = collector.read_with(cx, |collector, _| collector.events.borrow().clone());
        assert_eq!(
            events,
            vec![
                TreeEvent::Expanded("src".into()),
                TreeEvent::Collapsed("src".into()),
            ]
        );
    }

    #[gpui::test]
    fn empty_declared_folder_expands_and_emits_events(cx: &mut TestAppContext) {
        let lazy = TreeItem::new("lazy", "Lazy").folder(true);
        lazy.clone().folder(false);
        assert!(!lazy.is_folder());
        let leaf = TreeItem::new("leaf", "Leaf");
        assert!(!leaf.is_folder());
        assert!(folder().folder(false).is_folder());

        let (state, cx, entry) = open_tree(cx, vec![lazy.clone().folder(true), leaf], false);
        let collector = cx.new(|cx| EventCollector::new(&state, cx));
        cx.update(|_, cx| init(cx));

        cx.simulate_click(entry, Modifiers::default());
        assert!(lazy.is_expanded());
        cx.simulate_click(entry, Modifiers::default());
        assert!(!lazy.is_expanded());

        // A second Right has no child to select and must not move to the next row.
        cx.simulate_keystrokes("right right");
        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), Some(0));
            assert!(state.entry(0).unwrap().is_expanded());
        });
        cx.simulate_keystrokes("left");
        assert!(!lazy.is_expanded());
        cx.dispatch_action(Confirm { secondary: false });
        assert!(lazy.is_expanded());

        let leaf = cx
            .debug_bounds("tree-entry-1")
            .expect("the second entry is painted")
            .center();
        cx.simulate_click(leaf, Modifiers::default());
        state.read_with(cx, |state, _| {
            assert_eq!(state.selected_index(), Some(1));
            assert!(!state.entry(1).unwrap().is_expanded());
        });

        let events = collector.read_with(cx, |collector, _| collector.events.borrow().clone());
        assert_eq!(
            events,
            vec![
                TreeEvent::Expanded("lazy".into()),
                TreeEvent::Collapsed("lazy".into()),
                TreeEvent::Expanded("lazy".into()),
                TreeEvent::Collapsed("lazy".into()),
                TreeEvent::Expanded("lazy".into()),
            ]
        );
    }
}
