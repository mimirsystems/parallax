#[cfg(test)]
mod tests {
    use super::*;

    struct EditorHarness {
        editor: Entity<EditorState>,
        propagated_down: Rc<std::cell::Cell<usize>>,
    }

    impl Render for EditorHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let propagated_down = self.propagated_down.clone();
            div()
                .size_full()
                .on_action(move |_: &input::MoveDown, _, _| {
                    propagated_down.set(propagated_down.get() + 1);
                })
                .child(crate::input::Editor::new(&self.editor))
        }
    }

    #[test]
    fn highlight_ranges_are_ordered_and_do_not_overlap() {
        assert_eq!(
            retained_highlight_ranges("flag", [2..3, 0..1]),
            vec![0..1, 2..3]
        );
        assert_eq!(retained_highlight_ranges("flag", [0..3, 2..4]), vec![0..4]);
        assert_eq!(
            retained_highlight_ranges("flag", [0..1, 1..2, 5..9, 2..3]),
            vec![0..3]
        );
        assert_eq!(retained_highlight_ranges("你", [0..1, 0..3]), vec![0..3]);
    }

    #[gpui::test]
    fn hiding_an_old_menu_does_not_dismiss_a_new_completion_response(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(crate::init);
        let window = cx.add_empty_window();
        let (editor, menu) = window.update(|window, cx| {
            let editor = cx.new(|cx| EditorState::new(window, cx).default_value("co"));
            let menu = CompletionMenu::new(editor.clone(), window, cx);
            let old_items = vec![CompletionItem {
                label: "const".into(),
                ..Default::default()
            }];
            editor.update(cx, |editor, cx| {
                editor.present_completion_items(0, "c", old_items.clone(), cx);
            });
            menu.update(cx, |menu, cx| {
                menu.update_query(0, "c");
                menu.show(1, old_items, window, cx);
                // The overlay observes the old request being hidden while a
                // replacement request is pending. Its deferred dismissal must
                // not act on the replacement response that arrives next.
                menu.hide(cx);
            });
            editor.update(cx, |editor, cx| {
                editor.present_completion_items(
                    0,
                    "co",
                    vec![CompletionItem {
                        label: "const".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });
            (editor, menu)
        });

        cx.run_until_parked();

        cx.read(|cx| {
            let completion = editor.read(cx).completion_menu_state();
            assert!(completion.open, "an old menu dismissed the new response");
            assert_eq!(completion.query, "co");
            assert_eq!(completion.items.len(), 1);
            assert_eq!(completion.items[0].label, "const");
        });
        drop(menu);
    }

    #[gpui::test]
    fn one_down_selects_the_next_completion(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let propagated_down = Rc::new(std::cell::Cell::new(0));
        let count = propagated_down.clone();
        let (view, cx) = cx.add_window_view(|window, cx| EditorHarness {
            editor: cx.new(|cx| EditorState::new(window, cx)),
            propagated_down: count,
        });
        let editor = view.read_with(cx, |view, _| view.editor.clone());

        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.present_completion_items(
                    0,
                    "",
                    ["alpha", "beta", "gamma"]
                        .into_iter()
                        .map(|label| CompletionItem {
                            label: label.into(),
                            ..Default::default()
                        })
                        .collect(),
                    cx,
                );
                editor.focus(window, cx);
            });
            window.draw(cx).clear(cx);
        });

        cx.simulate_keystrokes("down");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(
            propagated_down.get(),
            0,
            "completion navigation is handled by its menu"
        );
        assert_eq!(
            editor.read_with(cx, |editor, _| editor.value().trim().to_string()),
            "beta"
        );
    }

    #[gpui::test]
    fn one_down_does_not_propagate_from_the_code_action_menu(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let propagated_down = Rc::new(std::cell::Cell::new(0));
        let count = propagated_down.clone();
        let (view, cx) = cx.add_window_view(|window, cx| EditorHarness {
            editor: cx.new(|cx| EditorState::new(window, cx)),
            propagated_down: count,
        });
        let editor = view.read_with(cx, |view, _| view.editor.clone());

        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.present_code_actions(
                    vec![gpui_base::input::CodeActionItem {
                        provider_id: "test".into(),
                        action: lsp_types::CodeAction {
                            title: "Fix".into(),
                            ..Default::default()
                        },
                    }],
                    cx,
                );
                editor.focus(window, cx);
            });
            window.draw(cx).clear(cx);
        });

        cx.simulate_keystrokes("down");

        assert_eq!(
            propagated_down.get(),
            0,
            "code-action navigation is handled by its menu"
        );
    }
}
