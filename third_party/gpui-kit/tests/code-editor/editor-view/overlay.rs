#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, ParentElement, Render, SharedString, Styled, div};
    use gpui_base::input::CodeActionItem;
    use gpui_base::input::DiagnosticEntry;
    use lsp_types::{CodeAction, CompletionItem, Hover, HoverContents, MarkedString};

    struct OverlayProbe {
        state: Entity<crate::input::EditorState>,
    }

    impl Render for OverlayProbe {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            div()
        }
    }

    /// Asking for search again, while it is already open, must re-select the query.
    ///
    /// Re-invoking search leaves every other part of the session identical, so a
    /// sync keyed only on that state reads it as an unchanged frame and drops the
    /// request: the field keeps whatever caret the user left in it and the
    /// shortcut looks dead. `activation_revision` is what carries the second
    /// request through, and the echo guard below it is what must survive that.
    #[gpui::test]
    fn reopening_search_reselects_the_query(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| OverlayProbe {
            state: cx.new(|cx| crate::input::EditorState::new(window, cx).searchable(true)),
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("foo bar foo", window, cx);
                state.set_selected_range(0..3, cx);
                state.open_search(false, cx);
            });

            let mut host = InputOverlayHost::new(state.clone(), window, cx);
            host.sync(&state, window, cx);

            let search_input = host.search.read(cx).search_input().clone();
            assert_eq!(search_input.read(cx).value(), "foo");
            assert_eq!(
                search_input.read(cx).selected_range(),
                0..3,
                "opening search selects the query it seeded the field with"
            );

            // The user drops the caret into the field. An untouched frame must
            // leave it there — this is the echo guard, and a fix that reshows the
            // panel on every frame would fail here instead of silently annoying.
            search_input.update(cx, |input, cx| input.unselect(window, cx));
            host.sync(&state, window, cx);
            assert!(
                search_input.read(cx).selected_range().is_empty(),
                "an unchanged frame must not touch the field"
            );

            // The shortcut again, with the session already open and nothing else
            // about it moved.
            state.update(cx, |state, cx| state.open_search(false, cx));
            host.sync(&state, window, cx);
            assert_eq!(
                search_input.read(cx).selected_range(),
                0..3,
                "re-invoking search must select the query again"
            );
        });
    }

    /// Reopening search must preserve navigation already owned by Base.
    ///
    /// Closing and reopening Find keeps the previous occurrence in browsers.
    /// Neither Base reopening the session nor the styled panel echoing its
    /// retained query may reset the current match to zero.
    #[gpui::test]
    fn reopening_search_panel_preserves_the_previous_match(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| OverlayProbe {
            state: cx.new(|cx| crate::input::EditorState::new(window, cx).searchable(true)),
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("foo bar foo baz foo", window, cx);
                state.open_search(false, cx);
                state.set_search_query("foo", true, cx);
                assert_eq!(state.next_search_match(cx), Some(8..11));
                assert_eq!(state.search_session().matcher.current_match_index(), 1);
                state.close_search(cx);
                state.open_search(false, cx);
                assert_eq!(state.search_session().matcher.current_match_index(), 1);
            });

            let mut host = InputOverlayHost::new(state.clone(), window, cx);
            host.sync(&state, window, cx);

            state.read_with(cx, |state, _| {
                assert_eq!(state.search_session().matcher.current_match_index(), 1);
                assert_eq!(state.search_session().matcher.label(), "2/3");
            });

            state.update(cx, |state, cx| {
                assert_eq!(state.next_search_match(cx), Some(16..19));
            });
        });
    }

    /// A frame that changed nothing must not rebuild the popovers.
    ///
    /// Sync runs every frame, so the change check has to be cheap and stable.
    /// It is keyed on a revision the engine bumps when it swaps the content;
    /// forgetting to bump, or comparing the content itself again, both show up
    /// here.
    #[gpui::test]
    fn unchanged_content_keeps_the_overlay_signature(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| OverlayProbe {
            state: cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql")),
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.present_completion_items(
                    0,
                    "f",
                    vec![CompletionItem {
                        label: "foo".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });

            let mut host = InputOverlayHost::new(state.clone(), window, cx);
            host.sync(&state, window, cx);
            let after_first = host.lsp.as_ref().unwrap().completion_signature.revision;

            // A second pass over untouched content.
            host.sync(&state, window, cx);
            assert_eq!(
                host.lsp.as_ref().unwrap().completion_signature.revision,
                after_first,
                "an unchanged frame must not bump the signature"
            );

            // Swapping the items must be noticed.
            state.update(cx, |state, cx| {
                state.present_completion_items(
                    0,
                    "f",
                    vec![CompletionItem {
                        label: "bar".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });
            host.sync(&state, window, cx);
            assert_ne!(
                host.lsp.as_ref().unwrap().completion_signature.revision,
                after_first,
                "new items must be noticed"
            );
        });
    }

    #[gpui::test]
    fn facade_materializes_all_base_overlay_sessions(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| OverlayProbe {
            state: cx.new(|cx| {
                crate::input::EditorState::new(window, cx)
                    .language("sql")
                    .searchable(true)
                    .replaceable(true)
            }),
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());
        cx.update(|window, cx| {
            assert!(render_overlays(&state, window, cx).is_empty());
            assert!(state.read(cx).has_overlay_action_handler());
            state.update(cx, |state, cx| {
                state.set_value("foo bar foo", window, cx);
                state.set_selected_range(4..7, cx);
                state.open_search(true, cx);
                assert_eq!(state.search_session().query, "bar");
                assert!(state.search_session().replace_mode);
                state.present_completion_items(
                    0,
                    "f",
                    vec![CompletionItem {
                        label: "foo".into(),
                        ..Default::default()
                    }],
                    cx,
                );
                state.present_code_actions(
                    vec![CodeActionItem {
                        provider_id: SharedString::from("test"),
                        action: CodeAction {
                            title: "Fix".into(),
                            ..Default::default()
                        },
                    }],
                    cx,
                );
                state.present_hover(
                    0..1,
                    Hover {
                        contents: HoverContents::Scalar(MarkedString::String("docs".into())),
                        range: None,
                    },
                    cx,
                );
                state.present_diagnostic(DiagnosticEntry::default(), cx);
            });

            let mut host = InputOverlayHost::new(state.clone(), window, cx);
            let overlays = host.sync(&state, window, cx);
            assert!(overlays.search.is_some());
            assert_eq!(overlays.floating.len(), 4);
            assert_eq!(overlays.len(), 5);
            assert_eq!(render_overlays(&state, window, cx).len(), 5);
            assert!(
                cx.global::<InputOverlayRegistry<crate::input::EditorMode>>()
                    .hosts
                    .contains_key(&state.entity_id())
            );

            state.update(cx, |state, cx| {
                assert!(state.route_overlay_action(Box::new(super::super::Escape), window, cx));
                assert!(!state.completion_menu_state().open);
                state.dismiss_code_action_overlay(cx);
                state.close_search(cx);
                state.clear_hover_state(cx);
                state.clear_diagnostic_popover(cx);
            });
            assert!(host.sync(&state, window, cx).is_empty());
            assert!(render_overlays(&state, window, cx).is_empty());
            assert!(
                !cx.global::<InputOverlayRegistry<crate::input::EditorMode>>()
                    .hosts
                    .contains_key(&state.entity_id())
            );
        });

        let dropped_owner = cx.update(|window, cx| {
            let ephemeral = cx.new(|cx| {
                crate::input::EditorState::new(window, cx)
                    .language("sql")
                    .searchable(true)
            });
            ephemeral.update(cx, |state, cx| state.open_search(false, cx));
            assert_eq!(render_overlays(&ephemeral, window, cx).len(), 1);
            ephemeral.update(cx, |state, cx| state.close_search(cx));
            assert!(render_overlays(&ephemeral, window, cx).is_empty());
            assert!(
                !cx.global::<InputOverlayRegistry<crate::input::EditorMode>>()
                    .hosts
                    .contains_key(&ephemeral.entity_id())
            );
            let owner = ephemeral.downgrade();
            drop(ephemeral);
            owner
        });
        cx.run_until_parked();
        assert!(dropped_owner.upgrade().is_none());
    }

    /// Typing a query must keep every character, including the first.
    ///
    /// Opening search anchors nothing when the query did not change. The first
    /// character anchors the matcher to the viewport, and that anchor change
    /// used to look like a new search session: the next frame selected the
    /// field, so the following character replaced the one just typed.
    ///
    /// Each character is its own update, with a frame after the query write,
    /// the same split as a real keystroke. One update that types the whole
    /// word hides the bug, because the anchor is set and cleared again before
    /// the overlay looks.
    #[gpui::test]
    fn typing_a_search_query_keeps_the_first_character(cx: &mut gpui::TestAppContext) {
        use crate::input::Editor;
        use gpui::{Bounds, WindowBounds, WindowOptions, px, size};

        struct SearchProbe {
            state: Entity<crate::input::EditorState>,
        }

        impl Render for SearchProbe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(Editor::new(&self.state).size_full())
            }
        }

        cx.update(crate::init);
        let editor_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let window = cx.update(|cx| {
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Default::default(),
                        size: size(px(800.), px(480.)),
                    })),
                    ..Default::default()
                },
                {
                    let editor_slot = editor_slot.clone();
                    move |window, cx| {
                        let state = cx.new(|cx| {
                            crate::input::EditorState::new(window, cx)
                                .default_value("{\"host\": \"a.test\"}")
                        });
                        *editor_slot.borrow_mut() = Some(state.clone());
                        let probe = cx.new(|_| SearchProbe { state });
                        cx.new(|cx| crate::Root::new(probe, window, cx))
                    }
                },
            )
        });
        let window = cx.foreground_executor().block_test(window).unwrap();
        let editor = editor_slot.take();
        let state = editor.unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);

        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.update(|_window, cx| {
            state.update(cx, |state, cx| state.open_search(false, cx));
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });

        let search_input = cx.update(|_, cx| {
            cx.global::<InputOverlayRegistry<crate::input::EditorMode>>()
                .hosts
                .get(&state.entity_id())
                .expect("open search registers an overlay host")
                .1
                .search
                .clone()
        });
        let search_input = search_input.read_with(&cx, |panel, _| panel.search_input().clone());
        cx.update(|window, cx| {
            search_input.update(cx, |input, cx| input.focus(window, cx));
        });

        let mut expected = String::new();
        for ch in ['h', 'o', 's', 't'] {
            cx.update(|window, cx| {
                let text = ch.to_string();
                let mut key = gpui::Keystroke::parse_with_os(&text, cx.platform_info().os)
                    .expect("a letter is a keystroke");
                key.key_char = Some(text.into());
                window.dispatch_keystroke(key, cx);
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            expected.push(ch);
            search_input.read_with(&cx, |input, _| {
                assert_eq!(
                    input.value().to_string(),
                    expected,
                    "the search field must keep every character typed so far"
                );
            });
        }
        state.read_with(&cx, |state, _| {
            assert_eq!(state.search_session().query, "host");
        });
    }

    /// A completion that replaces a closed menu must insert over its own word.
    ///
    /// The keystroke that closes the old menu also starts the next request, and
    /// a fast provider answers before the overlay observes the closed frame.
    /// The menu then keeps the first word's trigger offset, so accepting the
    /// new item replaces from the old word and deletes the text between them.
    #[gpui::test]
    fn a_reopened_completion_inserts_over_the_new_trigger(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| OverlayProbe {
            state: cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql")),
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("foo bar", window, cx);
                state.set_selected_range(3..3, cx);
                state.present_completion_items(
                    0,
                    "foo",
                    vec![CompletionItem {
                        label: "first".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });
            assert_eq!(render_overlays(&state, window, cx).len(), 1);

            // The old menu closes and the answer for the second word arrives in
            // the same update, so the overlay never sees the closed frame.
            state.update(cx, |state, cx| {
                state.set_selected_range(7..7, cx);
                state.dismiss_completion_overlay(cx);
                state.present_completion_items(
                    4,
                    "bar",
                    vec![CompletionItem {
                        label: "second".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });
            assert_eq!(render_overlays(&state, window, cx).len(), 1);

            state.update(cx, |state, cx| {
                assert!(state.route_overlay_action(
                    Box::new(super::super::Enter {
                        secondary: false,
                        shift: false,
                    }),
                    window,
                    cx,
                ));
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(state.read(cx).value().as_ref(), "foo second");
        });
    }

    /// `ReplaceNext` and `ReplaceAll` replace with the replace field's text
    /// while the panel is in replace mode, and propagate otherwise.
    #[gpui::test]
    fn replace_actions_use_the_replace_field(cx: &mut gpui::TestAppContext) {
        use crate::input::{Editor, ReplaceAll, ReplaceNext};

        struct EditorProbe(Entity<crate::input::EditorState>);
        impl Render for EditorProbe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                Editor::new(&self.0)
            }
        }

        cx.update(crate::init);
        let editor_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), {
                let editor_slot = editor_slot.clone();
                move |window, cx| {
                    let state =
                        cx.new(|cx| crate::input::EditorState::new(window, cx).searchable(true));
                    *editor_slot.borrow_mut() = Some(state.clone());
                    let probe = cx.new(|_| EditorProbe(state));
                    cx.new(|cx| crate::Root::new(probe, window, cx))
                }
            })
        });
        let window = cx.foreground_executor().block_test(window).unwrap();
        let editor = editor_slot.take();
        let state = editor.unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        // Searches "foo" with the panel in `replace_mode`, or closed, and
        // dispatches `action` from the editor body.
        let mut run = |replace_mode: Option<bool>, action: Box<dyn gpui::Action>| {
            cx.update(|window, cx| {
                state.update(cx, |state, cx| {
                    state.set_value("foo bar foo", window, cx);
                    state.set_selected_range(0..3, cx);
                    state.focus(window, cx);
                    match replace_mode {
                        Some(replace_mode) => state.open_search(replace_mode, cx),
                        None => state.close_search(cx),
                    }
                });
                window.draw(cx).clear(cx);
                let panel = cx
                    .try_global::<InputOverlayRegistry<crate::input::EditorMode>>()
                    .and_then(|registry| registry.hosts.get(&state.entity_id()))
                    .map(|(_, host)| host.search.clone());
                if let Some(panel) = panel {
                    let field = panel.read(cx).replace_input().clone();
                    field.update(cx, |field, cx| field.set_value("baz", window, cx));
                }
                window.dispatch_action(action, cx);
            });
            // The action runs once that update returns.
            state.read_with(&cx, |state, _| state.value().to_string())
        };

        assert_eq!(run(Some(false), Box::new(ReplaceNext)), "foo bar foo");
        assert_eq!(run(None, Box::new(ReplaceNext)), "foo bar foo");
        assert_eq!(run(Some(true), Box::new(ReplaceNext)), "baz bar foo");
        assert_eq!(run(Some(true), Box::new(ReplaceAll)), "baz bar baz");
    }
}
