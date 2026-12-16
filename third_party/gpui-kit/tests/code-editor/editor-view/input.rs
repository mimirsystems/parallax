#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementExt as _;
    use crate::input::AnyInputState;

    #[test]
    fn content_types_map_to_accessibility_roles() {
        let cases = [
            (None, Role::TextInput),
            (Some(InputContentType::Name), Role::TextInput),
            (Some(InputContentType::NamePrefix), Role::TextInput),
            (Some(InputContentType::GivenName), Role::TextInput),
            (Some(InputContentType::MiddleName), Role::TextInput),
            (Some(InputContentType::FamilyName), Role::TextInput),
            (Some(InputContentType::NameSuffix), Role::TextInput),
            (Some(InputContentType::Nickname), Role::TextInput),
            (Some(InputContentType::JobTitle), Role::TextInput),
            (Some(InputContentType::OrganizationName), Role::TextInput),
            (Some(InputContentType::Location), Role::TextInput),
            (Some(InputContentType::FullStreetAddress), Role::TextInput),
            (Some(InputContentType::StreetAddressLine1), Role::TextInput),
            (Some(InputContentType::StreetAddressLine2), Role::TextInput),
            (Some(InputContentType::AddressCity), Role::TextInput),
            (Some(InputContentType::AddressState), Role::TextInput),
            (Some(InputContentType::AddressCityAndState), Role::TextInput),
            (Some(InputContentType::Sublocality), Role::TextInput),
            (Some(InputContentType::CountryName), Role::TextInput),
            (Some(InputContentType::PostalCode), Role::TextInput),
            (
                Some(InputContentType::TelephoneNumber),
                Role::PhoneNumberInput,
            ),
            (Some(InputContentType::EmailAddress), Role::EmailInput),
            (Some(InputContentType::Url), Role::UrlInput),
            (Some(InputContentType::CreditCardNumber), Role::TextInput),
            (Some(InputContentType::CreditCardName), Role::TextInput),
            (Some(InputContentType::CreditCardGivenName), Role::TextInput),
            (
                Some(InputContentType::CreditCardMiddleName),
                Role::TextInput,
            ),
            (
                Some(InputContentType::CreditCardFamilyName),
                Role::TextInput,
            ),
            (
                Some(InputContentType::CreditCardSecurityCode),
                Role::TextInput,
            ),
            (
                Some(InputContentType::CreditCardExpiration),
                Role::TextInput,
            ),
            (
                Some(InputContentType::CreditCardExpirationMonth),
                Role::TextInput,
            ),
            (
                Some(InputContentType::CreditCardExpirationYear),
                Role::TextInput,
            ),
            (Some(InputContentType::CreditCardType), Role::TextInput),
            (Some(InputContentType::Username), Role::TextInput),
            (Some(InputContentType::Password), Role::PasswordInput),
            (Some(InputContentType::NewPassword), Role::PasswordInput),
            (Some(InputContentType::OneTimeCode), Role::TextInput),
            (
                Some(InputContentType::ShipmentTrackingNumber),
                Role::TextInput,
            ),
            (Some(InputContentType::FlightNumber), Role::TextInput),
            (Some(InputContentType::DateTime), Role::DateTimeInput),
            (Some(InputContentType::Birthdate), Role::DateInput),
            (Some(InputContentType::BirthdateDay), Role::TextInput),
            (Some(InputContentType::BirthdateMonth), Role::TextInput),
            (Some(InputContentType::BirthdateYear), Role::TextInput),
            (Some(InputContentType::CellularEid), Role::TextInput),
            (Some(InputContentType::CellularImei), Role::TextInput),
        ];

        for (content_type, role) in cases {
            assert_eq!(
                accessibility_role(false, content_type, RoleOverride::Implicit),
                Some(role)
            );
        }
    }

    #[test]
    fn multiline_inputs_keep_multiline_accessibility_role() {
        assert_eq!(
            accessibility_role(
                true,
                Some(InputContentType::Password),
                RoleOverride::Implicit
            ),
            Some(Role::MultilineTextInput)
        );
    }

    #[test]
    fn explicit_accessibility_role_overrides_defaults() {
        assert_eq!(
            accessibility_role(
                false,
                Some(InputContentType::Password),
                Role::TextInput.into()
            ),
            Some(Role::TextInput)
        );
        assert_eq!(
            accessibility_role(
                true,
                Some(InputContentType::Password),
                Role::TextInput.into()
            ),
            Some(Role::TextInput)
        );
    }

    #[test]
    fn presentational_role_emits_no_accessibility_node() {
        assert_eq!(
            accessibility_role(
                false,
                Some(InputContentType::Password),
                RoleOverride::Presentational
            ),
            None
        );
        assert_eq!(
            accessibility_role(true, None, RoleOverride::Presentational),
            None
        );
    }

    #[test]
    fn role_option_converts_to_the_matching_override() {
        assert_eq!(
            RoleOverride::from(Some(Role::Button)),
            RoleOverride::Role(Role::Button)
        );
        assert_eq!(RoleOverride::from(None), RoleOverride::Presentational);
    }

    #[gpui::test]
    fn default_text_align_follows_layout_direction(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            assert_eq!(start_text_align(cx), TextAlign::Left);
            LayoutDirection::Rtl.set_global(cx);
            assert_eq!(start_text_align(cx), TextAlign::Right);
        });
    }

    #[gpui::test]
    fn test_on_paste_builder(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, Render};

        struct Probe;
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div()
            }
        }

        cx.update(crate::init);
        let _ = cx.add_window_view(|window, cx| {
            let state = cx.new(|cx| InputState::new(window, cx));

            assert!(Input::new(&state).paste_handler.is_none());
            let input = Input::new(&state).on_paste(|_, _, _| true);
            assert!(input.paste_handler.is_some());
            Probe
        });
    }

    /// An editor for `language`, rendered in a window so it parses and folds.
    #[cfg(any(feature = "tree-sitter-sql", feature = "tree-sitter-rust"))]
    fn fold_test_editor(
        language: &str,
        cx: &mut gpui::TestAppContext,
    ) -> (
        gpui::Entity<crate::input::EditorState>,
        gpui::VisualTestContext,
    ) {
        use gpui::{AppContext as _, Render};

        struct Probe {
            editor: gpui::Entity<crate::input::EditorState>,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                crate::input::Editor::new(&self.editor)
            }
        }

        cx.update(crate::init);
        let language = gpui::SharedString::from(language.to_owned());
        let editor_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), {
                let editor_slot = editor_slot.clone();
                move |window, cx| {
                    let state =
                        cx.new(|cx| crate::input::EditorState::new(window, cx).language(language));
                    *editor_slot.borrow_mut() = Some(state.clone());
                    let probe = cx.new(|_| Probe { editor: state });
                    cx.new(|cx| crate::Root::new(probe, window, cx))
                }
            })
        });
        let window = cx.foreground_executor().block_test(window).unwrap();
        let editor = editor_slot.take();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        (editor.unwrap(), cx)
    }

    /// The candidates as edited, and those of the same text set at once.
    #[cfg(any(feature = "tree-sitter-sql", feature = "tree-sitter-rust"))]
    fn edited_and_reference_fold_candidates(
        editor: &gpui::Entity<crate::input::EditorState>,
        cx: &mut gpui::VisualTestContext,
    ) -> (
        Vec<gpui_base::input::FoldRange>,
        Vec<gpui_base::input::FoldRange>,
    ) {
        // A parse over its synchronous budget finishes in the background after a
        // debounce, so a loaded machine still compares settled candidates.
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            cx.run_until_parked();
        };
        settle(cx);
        let edited = cx.update(|_, cx| editor.read(cx).fold_candidates().to_vec());
        cx.update(|window, cx| {
            let text = editor.read(cx).value();
            editor.update(cx, |state, cx| state.set_value(text, window, cx));
            let _ = window.draw(cx);
        });
        settle(cx);
        let reference = cx.update(|_, cx| editor.read(cx).fold_candidates().to_vec());
        (edited, reference)
    }

    #[cfg(feature = "tree-sitter-sql")]
    #[gpui::test]
    fn test_sql_fold_candidates_survive_typing(cx: &mut gpui::TestAppContext) {
        const SQL: &str = "SELECT id, name\nFROM (\n  SELECT 1\n) t\nWHERE id > 0;\n";

        let (editor, mut cx) = fold_test_editor("sql", cx);
        // Type the text one character at a time, drawing after each key.
        for ch in SQL.chars() {
            cx.update(|window, cx| {
                editor.update(cx, |state, cx| state.insert(ch.to_string(), window, cx));
                let _ = window.draw(cx);
            });
        }
        let (typed, reference) = edited_and_reference_fold_candidates(&editor, &mut cx);
        assert!(!reference.is_empty());
        assert_eq!(typed, reference);
    }

    /// A fold without a closing bracket hides its node's last row, so it ends on
    /// the row after the node; typing on that row keeps the fold.
    #[cfg(feature = "tree-sitter-sql")]
    #[gpui::test]
    fn test_fold_candidates_survive_typing_after_a_fold(cx: &mut gpui::TestAppContext) {
        const SQL: &str = "SELECT id\nFROM t\nWHERE id = 1;\nSELECT 2;\n";
        let next_statement = SQL.find("SELECT 2").unwrap();

        let (editor, mut cx) = fold_test_editor("sql", cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_value(SQL, window, cx);
                state.set_selected_range(next_statement..next_statement, cx);
            });
            let _ = window.draw(cx);
        });
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| state.insert(" ", window, cx));
            let _ = window.draw(cx);
        });
        let (typed, reference) = edited_and_reference_fold_candidates(&editor, &mut cx);
        assert!(!reference.is_empty());
        assert_eq!(typed, reference);
    }

    /// Edits whose bytes lie outside a node on the lines it spans still keep
    /// that node's fold candidate.
    #[cfg(feature = "tree-sitter-rust")]
    #[gpui::test]
    fn test_fold_candidates_survive_edits_beside_a_node(cx: &mut gpui::TestAppContext) {
        use gpui::EntityInputHandler as _;

        const RUST: &str = "fn a() {\n    1;\n}\n\n\nfn b() {\n    2;\n}\n";
        let fn_b = RUST.find("fn b").unwrap();
        let after_a = RUST.find('}').unwrap() + 1;
        let after_b = RUST.rfind('}').unwrap() + 1;

        let (editor, mut cx) = fold_test_editor("rust", cx);
        let set_text = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                editor.update(cx, |state, cx| state.set_value(RUST, window, cx));
                let _ = window.draw(cx);
            });
        };
        let edit = |cx: &mut gpui::VisualTestContext,
                    selections: &[std::ops::Range<usize>],
                    text: &str| {
            cx.update(|window, cx| {
                editor.update(cx, |state, cx| {
                    state.set_selected_range(selections[0].clone(), cx);
                    for range in &selections[1..] {
                        state.add_selection(range.clone(), cx);
                    }
                    state.replace_text_in_range(None, text, window, cx);
                });
                let _ = window.draw(cx);
            });
        };

        // A line inserted right before `fn b`.
        set_text(&mut cx);
        edit(&mut cx, &[fn_b..fn_b], "// b\n");
        let (edited, reference) = edited_and_reference_fold_candidates(&editor, &mut cx);
        assert_eq!(reference.len(), 2);
        assert_eq!(edited, reference, "insert before a node");

        // The blank lines right after `fn a` deleted.
        set_text(&mut cx);
        edit(&mut cx, &[after_a..fn_b - 1], "");
        let (edited, reference) = edited_and_reference_fold_candidates(&editor, &mut cx);
        assert_eq!(reference.len(), 2);
        assert_eq!(edited, reference, "multi-line delete after a node");

        // A space typed after each closing brace by two cursors at once.
        set_text(&mut cx);
        edit(&mut cx, &[after_a..after_a, after_b..after_b], " ");
        let (edited, reference) = edited_and_reference_fold_candidates(&editor, &mut cx);
        assert_eq!(reference.len(), 2);
        assert_eq!(edited, reference, "multi-cursor typing after nodes");
    }

    #[gpui::test]
    fn test_on_token_hover_builder(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, Render};

        struct Probe;
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div()
            }
        }

        cx.update(crate::init);
        let _ = cx.add_window_view(|window, cx| {
            let state = cx.new(|cx| InputState::new(window, cx));

            assert!(Input::new(&state).token_hover_listener.is_none());
            let input = Input::new(&state).on_token_hover(|_, _, _| {});
            assert!(input.token_hover_listener.is_some());
            Probe
        });
    }

    #[gpui::test]
    fn editable_input_offers_accessibility_write_action(cx: &mut gpui::TestAppContext) {
        use gpui::{AccessibleAction, AppContext as _, Element as _, IntoElement as _, Render};
        use std::cell::RefCell;

        type EmittedState = Option<(Option<String>, bool)>;

        struct InputA11yProbe {
            state: Entity<InputState>,
            emitted: Rc<RefCell<EmittedState>>,
            disabled: bool,
            readonly: bool,
        }

        impl Render for InputA11yProbe {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut gpui::Context<Self>,
            ) -> impl IntoElement {
                let state = self.state.clone();
                let emitted = self.emitted.clone();
                div()
                    .child(
                        Input::new(&state)
                            .disabled(self.disabled)
                            .readonly(self.readonly),
                    )
                    .on_prepaint(move |_, window, cx| {
                        state.update(cx, |state, cx| {
                            let input = state.render(window, cx).into_element();
                            let mut node = gpui::accesskit::Node::new(Role::Unknown);
                            input.write_a11y_info(&mut node);
                            *emitted.borrow_mut() = Some((
                                node.value().map(ToOwned::to_owned),
                                node.supports_action(AccessibleAction::SetValue),
                            ));
                        });
                    })
            }
        }

        cx.update(crate::init);
        let emitted = Rc::new(RefCell::new(None));
        let captured = emitted.clone();
        let (probe, cx) = cx.add_window_view(move |window, cx| InputA11yProbe {
            state: cx.new(|cx| InputState::new(window, cx).default_value("initial")),
            emitted,
            disabled: false,
            readonly: false,
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        // Normal builds leave the value lazy without an accessibility client;
        // test-support reads that same production value path eagerly.
        let expected_value = cfg!(feature = "test-support").then(|| "initial".to_owned());
        assert_eq!(*captured.borrow(), Some((expected_value.clone(), true)));

        let state = probe.read_with(cx, |probe, _| probe.state.clone());
        for disabled in [false, true] {
            probe.update(cx, |probe, cx| {
                probe.disabled = disabled;
                probe.readonly = !disabled;
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(*captured.borrow(), Some((expected_value.clone(), false)));
        }
        probe.update(cx, |probe, cx| {
            probe.disabled = false;
            probe.readonly = false;
            cx.notify();
        });
        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.set_masked(true, window, cx));
            window.draw(cx).clear(cx);
        });
        assert_eq!(state.read_with(cx, |state, _| state.value()), "initial");
        assert_eq!(*captured.borrow(), Some((None, true)));
    }

    #[gpui::test]
    fn input_emits_accessibility_id(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, Element as _, IntoElement as _, Render};
        use std::cell::RefCell;

        type EmittedIds = Vec<Option<String>>;

        struct InputA11yProbe {
            states: [Entity<InputState>; 2],
            emitted: Rc<RefCell<EmittedIds>>,
        }

        impl Render for InputA11yProbe {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut gpui::Context<Self>,
            ) -> impl IntoElement {
                let states = self.states.clone();
                let emitted = self.emitted.clone();
                div()
                    .child(Input::new(&states[0]))
                    .child(Input::new(&states[1]).accessibility_id("search.query"))
                    .on_prepaint(move |_, window, cx| {
                        *emitted.borrow_mut() = states
                            .iter()
                            .map(|state| {
                                state.update(cx, |state, cx| {
                                    let input = state.render(window, cx).into_element();
                                    let mut node = gpui::accesskit::Node::new(Role::Unknown);
                                    input.write_a11y_info(&mut node);
                                    node.author_id().map(ToOwned::to_owned)
                                })
                            })
                            .collect();
                    })
            }
        }

        cx.update(crate::init);
        let emitted = Rc::new(RefCell::new(Vec::new()));
        let captured = emitted.clone();
        let (_, cx) = cx.add_window_view(move |window, cx| InputA11yProbe {
            states: std::array::from_fn(|_| cx.new(|cx| InputState::new(window, cx))),
            emitted,
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });

        assert_eq!(*captured.borrow(), vec![None, Some("search.query".into())]);
    }

    #[test]
    fn password_content_types_keep_accessibility_values_private() {
        assert!(exposes_accessibility_value(None));
        assert!(!exposes_accessibility_value(Some(
            InputContentType::Password
        )));
        assert!(!exposes_accessibility_value(Some(
            InputContentType::NewPassword
        )));
    }

    #[gpui::test]
    fn focused_input_registry_tracks_focus_and_blur(cx: &mut gpui::TestAppContext) {
        use crate::{Root, WindowExt as _};
        use gpui::{AppContext as _, Render};

        struct Probe {
            input: Entity<InputState>,
            textarea: Entity<crate::input::TextareaState>,
            editor: Entity<crate::input::EditorState>,
            otp: Entity<gpui_base::OtpState>,
            other: gpui::FocusHandle,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div()
                    .child(div().track_focus(&self.other))
                    .child(Input::new(&self.input))
                    .child(crate::input::Textarea::new(&self.textarea))
                    .child(crate::input::Editor::new(&self.editor))
                    .child(crate::input::OtpInput::new(&self.otp))
            }
        }

        cx.update(crate::init);
        let editor_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let input_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let other_focus_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let otp_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let textarea_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), {
                let editor_slot = editor_slot.clone();
                let input_slot = input_slot.clone();
                let other_focus_slot = other_focus_slot.clone();
                let otp_slot = otp_slot.clone();
                let textarea_slot = textarea_slot.clone();
                move |window, cx| {
                    let state = cx.new(|cx| InputState::new(window, cx));
                    let textarea_state = cx.new(|cx| crate::input::TextareaState::new(window, cx));
                    let editor_state =
                        cx.new(|cx| crate::input::EditorState::new(window, cx).language("rust"));
                    let otp_state = cx.new(|cx| gpui_base::OtpState::new(6, window, cx));
                    *input_slot.borrow_mut() = Some(state.clone());
                    *textarea_slot.borrow_mut() = Some(textarea_state.clone());
                    *editor_slot.borrow_mut() = Some(editor_state.clone());
                    *otp_slot.borrow_mut() = Some(otp_state.clone());
                    let other = cx.focus_handle();
                    *other_focus_slot.borrow_mut() = Some(other.clone());
                    let probe = cx.new(|_| Probe {
                        input: state,
                        textarea: textarea_state,
                        editor: editor_state,
                        otp: otp_state,
                        other,
                    });
                    cx.new(|cx| Root::new(probe, window, cx))
                }
            })
        });
        let window = cx.foreground_executor().block_test(window).unwrap();
        let editor = editor_slot.take();
        let input = input_slot.take();
        let other_focus = other_focus_slot.take();
        let otp = otp_slot.take();
        let textarea = textarea_slot.take();
        let input = input.unwrap();
        let textarea = textarea.unwrap();
        let editor = editor.unwrap();
        let otp = otp.unwrap();
        let other_focus = other_focus.unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);

        // Focusing each kind of input registers it, and blurring clears it.
        let cases: Vec<AnyInputState> =
            vec![input.into(), textarea.into(), editor.into(), otp.into()];
        for expected in cases {
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            cx.update(|window, cx| expected.focus_handle(cx).focus(window, cx));
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            assert_eq!(
                cx.update(|window, cx| window.focused_input(cx)),
                Some(expected)
            );

            cx.update(|window, cx| other_focus.clone().focus(window, cx));
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            assert_eq!(cx.update(|window, cx| window.focused_input(cx)), None);
        }
    }

    #[gpui::test]
    fn focused_input_registry_ignores_input_removed_while_focused(cx: &mut gpui::TestAppContext) {
        use crate::{Root, WindowExt as _};
        use gpui::{AppContext as _, Render};

        struct Probe {
            input: Entity<InputState>,
            show_input: bool,
            other: gpui::FocusHandle,
        }
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                let base = div().child(div().track_focus(&self.other));
                if self.show_input {
                    base.child(Input::new(&self.input))
                } else {
                    base
                }
            }
        }

        cx.update(crate::init);
        let input_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let other_focus_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let probe_entity_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), {
                let input_slot = input_slot.clone();
                let other_focus_slot = other_focus_slot.clone();
                let probe_entity_slot = probe_entity_slot.clone();
                move |window, cx| {
                    let state = cx.new(|cx| InputState::new(window, cx));
                    *input_slot.borrow_mut() = Some(state.clone());
                    let other = cx.focus_handle();
                    *other_focus_slot.borrow_mut() = Some(other.clone());
                    let probe = cx.new(|_| Probe {
                        input: state,
                        show_input: true,
                        other,
                    });
                    *probe_entity_slot.borrow_mut() = Some(probe.clone());
                    cx.new(|cx| Root::new(probe, window, cx))
                }
            })
        });
        let window = cx.foreground_executor().block_test(window).unwrap();
        let input = input_slot.take();
        let other_focus = other_focus_slot.take();
        let probe_entity = probe_entity_slot.take();
        let input: AnyInputState = input.unwrap().into();
        let other_focus = other_focus.unwrap();
        let probe = probe_entity.unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);

        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.update(|window, cx| input.focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert_eq!(
            cx.update(|window, cx| window.focused_input(cx)),
            Some(input.clone())
        );

        // Remove the input from the tree while it holds focus and move focus
        // elsewhere in the same update (e.g. closing a sidebar containing the
        // input) — the input never re-renders to unregister itself.
        cx.update(|window, cx| {
            probe.update(cx, |probe, cx| {
                probe.show_input = false;
                cx.notify();
            });
            other_focus.focus(window, cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert!(!cx.update(|window, cx| window.has_focused_input(cx)));
        assert_eq!(cx.update(|window, cx| window.focused_input(cx)), None);
    }

    #[gpui::test]
    fn native_touch_selection_leaves_the_handles_and_menu_to_the_platform(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, LongPressEvent, Render, point};

        struct Probe(Entity<InputState>);
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div().w(px(300.)).child(Input::new(&self.0))
            }
        }

        cx.update(crate::init);
        let (probe, cx) = cx.add_window_view(|window, cx| {
            Probe(cx.new(|cx| InputState::new(window, cx).default_value("quick select value")))
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let position = point(px(40.), px(16.));
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            cx.simulate_event(LongPressEvent {
                phase,
                start_position: position,
                position,
            });
        }
        let state = TextInputState::from(probe.read_with(cx, |probe, _| probe.0.clone()));
        let overlay = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| Input::render_touch_selection(&state, window, cx).len())
        };
        assert!(cx.update(|_, cx| state.touch_selection(cx).is_some()));
        assert!(overlay(cx) > 0);

        cx.update(|_, cx| set_native_touch_selection(true, cx));
        assert!(cx.update(|_, cx| state.touch_selection(cx).is_some()));
        assert_eq!(overlay(cx), 0);

        cx.update(|_, cx| set_native_touch_selection(false, cx));
        assert!(overlay(cx) > 0);
    }

    /// Records the text color the input frame hands down to its addons.
    #[derive(IntoElement)]
    struct InheritedColor(Rc<std::cell::Cell<Option<Hsla>>>);

    impl RenderOnce for InheritedColor {
        fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
            self.0.set(Some(window.text_style().color));
            div().w(px(8.)).h(px(8.))
        }
    }

    /// An input placed straight in a window, with no `Root` to set the text
    /// color, as a host that embeds it in its own element tree places it.
    struct BareInput {
        state: Entity<InputState>,
        color: Rc<std::cell::Cell<Option<Hsla>>>,
        text_color: Option<Hsla>,
    }

    impl gpui::Render for BareInput {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            Input::new(&self.state)
                .prefix(InheritedColor(self.color.clone()))
                .when_some(self.text_color, |this, color| this.text_color(color))
        }
    }

    #[gpui::test]
    fn input_text_takes_the_theme_foreground_without_root(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;

        let foreground = cx.update(|cx| {
            crate::init(cx);
            let theme = crate::Theme::global_mut(cx);
            theme.foreground = gpui::white();
            theme.foreground
        });
        for (text_color, expected) in [(None, foreground), (Some(gpui::red()), gpui::red())] {
            let color = Rc::new(std::cell::Cell::new(None));
            let (_, cx) = cx.add_window_view({
                let color = color.clone();
                move |window, cx| BareInput {
                    state: cx.new(|cx| InputState::new(window, cx)),
                    color,
                    text_color,
                }
            });
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(color.get(), Some(expected));
        }
    }

    #[gpui::test]
    fn clicking_input_padding_focuses_text_state_without_blocking_addons(
        cx: &mut gpui::TestAppContext,
    ) {
        use std::cell::Cell;

        use crate::button::Button;
        use gpui::{AppContext as _, FocusHandle, Focusable as _, Modifiers, Render, point};

        struct PaddingClickHarness {
            state: Entity<InputState>,
            disabled: bool,
            prefix_focus: FocusHandle,
            suffix_clicks: Rc<Cell<usize>>,
        }

        impl Render for PaddingClickHarness {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                let suffix_clicks = self.suffix_clicks.clone();
                div().w(px(320.)).p_4().child(
                    div()
                        .w_full()
                        .debug_selector(|| "padded-input".into())
                        .child(
                            Input::new(&self.state)
                                .disabled(self.disabled)
                                .px(px(24.))
                                .prefix(
                                    div()
                                        .id("prefix-addon")
                                        .debug_selector(|| "input-prefix-addon".into())
                                        .w(px(20.))
                                        .h(px(20.))
                                        .track_focus(&self.prefix_focus),
                                )
                                .suffix(
                                    Button::new("suffix-addon")
                                        .label("Go")
                                        .xsmall()
                                        .debug_selector(|| "input-suffix-addon".into())
                                        .on_click(move |_, _, _| {
                                            suffix_clicks.set(suffix_clicks.get() + 1);
                                        }),
                                ),
                        ),
                )
            }
        }

        cx.update(crate::init);
        let prefix_focus = cx.update(|cx| cx.focus_handle());
        let suffix_clicks = Rc::new(Cell::new(0usize));
        let (view, cx) = cx.add_window_view({
            let prefix_focus = prefix_focus.clone();
            let suffix_clicks = suffix_clicks.clone();
            move |window, cx| PaddingClickHarness {
                state: cx.new(|cx| InputState::new(window, cx)),
                disabled: false,
                prefix_focus,
                suffix_clicks,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let input_state = view.read_with(cx, |v, _| v.state.clone());
        let input_bounds = cx.debug_bounds("padded-input").expect("input bounds");
        let prefix_bounds = cx
            .debug_bounds("input-prefix-addon")
            .expect("prefix addon bounds");
        let suffix_bounds = cx
            .debug_bounds("input-suffix-addon")
            .expect("suffix addon bounds");

        // Click inside the left horizontal padding, before the prefix addon.
        let padding_point = point(input_bounds.left() + px(4.), input_bounds.center().y);
        assert!(padding_point.x < prefix_bounds.left());
        cx.simulate_click(padding_point, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));

        assert!(
            cx.update(|window, cx| input_state.focus_handle(cx).is_focused(window)),
            "clicking inside input padding must focus InputState, not the outer frame"
        );

        // Clicking a focusable prefix addon must still focus that addon.
        cx.simulate_click(prefix_bounds.center(), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.update(|window, _| prefix_focus.is_focused(window)),
            "clicking a focusable prefix addon must focus the addon"
        );
        assert!(
            !cx.update(|window, cx| input_state.focus_handle(cx).is_focused(window)),
            "clicking a focusable prefix addon must not steal focus back to InputState"
        );

        // Clicking a suffix button must invoke its click handler normally.
        cx.simulate_click(suffix_bounds.center(), Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(suffix_clicks.get(), 1);

        // Clicking padding on a disabled input must not focus InputState.
        view.update(cx, |view, cx| {
            view.disabled = true;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.blur(cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(padding_point, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            !cx.update(|window, cx| input_state.focus_handle(cx).is_focused(window)),
            "clicking a disabled input must not focus InputState"
        );
    }
}
