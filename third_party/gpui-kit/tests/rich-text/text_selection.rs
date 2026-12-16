#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementExt as _;
    #[cfg(feature = "gpui-fast")]
    use gpui::StatefulInteractiveElement as _;
    use gpui::{
        Bounds, ContentMask, Context, Hitbox, HitboxBehavior, HitboxId, InteractiveElement as _,
        IntoElement, ParentElement as _, Render, SharedString, Styled as _, StyledText,
        TestAppContext, TextLayout, Window, div, point, prelude::FluentBuilder as _, px, size,
    };
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    struct FakeParticipant {
        selection: TextSelectionHandle,
    }

    struct WindowSelectionView {
        selection: TextSelectionHandle,
    }

    struct SelectionElementOnlyView;
    struct ToggleSelectionElementView {
        enabled: bool,
        selection: TextSelectionHandle,
    }

    struct DoubleSelectionElementView {
        selection: TextSelectionHandle,
    }

    struct WindowOwnedSelectionView {
        selection: TextSelectionHandle,
    }

    struct FirstFrameScopedSelectionView {
        selection: TextSelectionHandle,
    }

    struct PlainRunLayoutView {
        texts: Vec<SharedString>,
        layouts: Vec<TextLayout>,
    }

    impl Render for WindowSelectionView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    impl Render for SelectionElementOnlyView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(
                    div()
                        .size_full()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            GlobalState::suppress_text_selection(cx);
                        }),
                )
        }
    }

    impl Render for ToggleSelectionElementView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let selection = self.selection.clone();
            div().when(self.enabled, |this| {
                this.child(TextSelectionLayer)
                    .child(div().size_full().on_prepaint(move |bounds, window, cx| {
                        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                        selection.register(
                            TextSelectionRegistration::new(hitbox, bounds)
                                .with_text_bounds(vec![bounds]),
                            window,
                            cx,
                        );
                    }))
            })
        }
    }

    impl Render for DoubleSelectionElementView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let selection = self.selection.clone();
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(TextSelectionLayer)
                .on_prepaint(move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    selection.register(
                        TextSelectionRegistration::new(hitbox, bounds)
                            .with_text_bounds(vec![bounds]),
                        window,
                        cx,
                    );
                })
        }
    }

    struct MouseUpConsumingView {
        selection: TextSelectionHandle,
    }

    impl Render for MouseUpConsumingView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let selection = self.selection.clone();
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(
                    div()
                        .size_full()
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                )
                .on_prepaint(move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    selection.register(
                        TextSelectionRegistration::new(hitbox, bounds)
                            .with_text_bounds(vec![bounds]),
                        window,
                        cx,
                    );
                })
        }
    }

    impl Render for WindowOwnedSelectionView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let selection = self.selection.clone();
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(div().size_full().on_prepaint(move |bounds, window, cx| {
                    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    selection.register(
                        TextSelectionRegistration::new(hitbox, bounds)
                            .with_text_bounds(vec![bounds]),
                        window,
                        cx,
                    );
                }))
        }
    }

    impl Render for FirstFrameScopedSelectionView {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let scope = TextSelectionScopeId::from_raw(23);
            TextSelection::activate_scope(scope, window, cx);
            let selection = self.selection.clone();

            div().child(TextSelectionLayer).child(
                div()
                    .size_full()
                    .on_prepaint(move |bounds, window, cx| {
                        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                        selection.register(
                            TextSelectionRegistration::new(hitbox, bounds)
                                .with_text_bounds(vec![bounds]),
                            window,
                            cx,
                        );
                    })
                    .text_selection_scope(scope),
            )
        }
    }

    impl Render for PlainRunLayoutView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.layouts.clear();
            let children = self
                .texts
                .iter()
                .enumerate()
                .map(|(index, text)| {
                    let text = StyledText::new(text.clone());
                    self.layouts.push(text.layout().clone());
                    div().absolute().top(px(index as f32 * 40.)).child(text)
                })
                .collect::<Vec<_>>();
            div().size_full().children(children)
        }
    }

    impl FakeParticipant {
        fn new(text: &str, cx: &mut gpui::App) -> Self {
            let selection = TextSelectionHandle::new(text, cx);
            Self { selection }
        }

        fn register(
            &self,
            selection_state: &mut WindowSelectionState,
            y: f32,
            scope: TextSelectionScopeId,
            document_order: u64,
            cx: &mut gpui::App,
        ) {
            let bounds = Bounds::new(point(px(0.), px(y)), size(px(100.), px(10.)));
            selection_state.register_participant(
                self.selection.clone(),
                TextSelectionRegistration::new(
                    Hitbox {
                        id: HitboxId::placeholder(),
                        bounds,
                        content_mask: ContentMask { bounds },
                        behavior: HitboxBehavior::Normal,
                    },
                    bounds,
                )
                .with_scope(scope)
                .with_document_order(document_order)
                .with_text_bounds(vec![bounds]),
                cx,
            );
        }
    }

    fn laid_out_runs(texts: &[&str], cx: &mut TestAppContext) -> Vec<(SharedString, TextLayout)> {
        let texts = texts
            .iter()
            .map(|text| SharedString::from(*text))
            .collect::<Vec<_>>();
        let view = cx.add_window({
            let texts = texts.clone();
            move |_, _| PlainRunLayoutView {
                texts,
                layouts: Vec::new(),
            }
        });
        cx.update_window(*view, |_, window, cx| {
            let _ = window.draw(cx);
        })
        .unwrap();
        let layouts = cx.update(|cx| view.read(cx).unwrap().layouts.clone());
        texts.into_iter().zip(layouts).collect()
    }

    fn plain_snapshot(anchor: Point<Pixels>, cursor: Point<Pixels>) -> TextSelectionSnapshot {
        TextSelectionSnapshot::new(
            TextSelectionEndpoint::new(None, anchor),
            TextSelectionEndpoint::new(None, cursor),
        )
        .with_window_points(Some(TextSelectionWindowPoints { anchor, cursor }))
    }

    #[gpui::test]
    fn scope_stack_is_cleaned_after_panicking_subtree(cx: &mut TestAppContext) {
        let window_id = {
            let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
            window_cx.update(|window, _| window.window_handle().window_id())
        };
        let scope = TextSelectionScopeId::from_raw(41);

        cx.update(|cx| {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                with_text_selection_scope(window_id, scope, cx, |_| panic!("subtree failed"));
            }));

            assert!(result.is_err());
            assert_eq!(current_text_selection_scope(window_id, cx), None);
        });
    }

    #[gpui::test]
    fn reentrant_scope_from_one_window_does_not_pollute_another(cx: &mut TestAppContext) {
        let first_window_id = {
            let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
            window_cx.update(|window, _| window.window_handle().window_id())
        };
        let second_window_id = {
            let (_, window_cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
            window_cx.update(|window, _| window.window_handle().window_id())
        };
        let scope = TextSelectionScopeId::from_raw(42);

        cx.update(|cx| {
            with_text_selection_scope(first_window_id, scope, cx, |cx| {
                assert_eq!(current_text_selection_scope(second_window_id, cx), None);
                assert_eq!(
                    current_text_selection_scope(first_window_id, cx),
                    Some(scope)
                );
            });
        });
    }

    #[gpui::test]
    fn selection_callback_can_reenter_its_selection_state(cx: &mut TestAppContext) {
        let called = Rc::new(Cell::new(false));
        let called_from_callback = called.clone();
        let (selection_state, participant) = cx.update(|cx| {
            let selection_state = cx.new(|_| WindowSelectionState::default());
            let selection_state_for_callback = selection_state.clone();
            let participant = FakeParticipant::new("participant", cx);
            participant
                .selection
                .subscribe(
                    move |event, cx| {
                        if matches!(event, TextSelectionEvent::SelectionChanged(Some(_))) {
                            selection_state_for_callback
                                .update(cx, |_, _| called_from_callback.set(true));
                        }
                    },
                    cx,
                )
                .detach();
            (selection_state, participant)
        });
        cx.run_until_parked();
        cx.update(|cx| {
            selection_state.update(cx, |selection_state, cx| {
                participant.register(selection_state, 0., TextSelectionScopeId::default(), 0, cx);
                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(20.), px(1.)), cx);
            });
        });
        cx.run_until_parked();
        assert!(called.get());
    }

    #[gpui::test]
    fn selection_events_preserve_snapshot_then_clear_order(cx: &mut TestAppContext) {
        let observed = Rc::new(RefCell::new(Vec::new()));
        let observed_for_callback = observed.clone();
        let selection = cx.update(|cx| {
            let selection = TextSelectionHandle::new("selection", cx);
            selection
                .subscribe(
                    move |event, _| {
                        if let TextSelectionEvent::SelectionChanged(snapshot) = event {
                            observed_for_callback.borrow_mut().push(snapshot.is_some());
                        }
                    },
                    cx,
                )
                .detach();
            selection
        });
        cx.run_until_parked();
        cx.update(|cx| {
            selection.0.update(cx, |state, cx| {
                state.set_snapshot(
                    Some(plain_snapshot(point(px(1.), px(1.)), point(px(8.), px(1.)))),
                    cx,
                );
                state.clear_state(cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(&*observed.borrow(), &[true, false]);
    }

    fn text_run(order: u64, text: SharedString, layout: TextLayout) -> TextSelectionRun {
        let bounds = layout.bounds();
        TextSelectionRun::new(text, layout, bounds).with_document_order(order)
    }

    #[gpui::test]
    fn public_selection_data_uses_builders_and_readers(cx: &mut TestAppContext) {
        let bounds = Bounds::new(point(px(1.), px(2.)), size(px(30.), px(10.)));
        let hitbox = Hitbox {
            id: HitboxId::placeholder(),
            bounds,
            content_mask: ContentMask { bounds },
            behavior: HitboxBehavior::Normal,
        };
        let scope = TextSelectionScopeId::from_raw(7);
        let endpoint = TextSelectionEndpoint::new(None, bounds.origin)
            .with_content_key(TextSelectionContentKey::new(11));
        let snapshot = TextSelectionSnapshot::new(endpoint, endpoint)
            .with_selecting(true)
            .with_window_points(Some(TextSelectionWindowPoints {
                anchor: bounds.origin,
                cursor: bounds.bottom_right(),
            }))
            .with_coverage(TextSelectionCoverage::Full);
        let registration = TextSelectionRegistration::new(hitbox, bounds)
            .with_scroll_offset(point(px(3.), px(4.)))
            .with_scope(scope)
            .with_document_order(9)
            .with_text_bounds(vec![bounds]);

        assert_eq!(endpoint.entity_id(), None);
        assert_eq!(endpoint.content_point(), bounds.origin);
        assert_eq!(
            endpoint.content_key(),
            Some(TextSelectionContentKey::new(11))
        );
        assert_eq!(snapshot.anchor(), endpoint);
        assert_eq!(snapshot.cursor(), endpoint);
        assert!(snapshot.is_selecting());
        assert_eq!(snapshot.coverage(), TextSelectionCoverage::Full);
        assert_eq!(
            snapshot.window_points(),
            Some(TextSelectionWindowPoints {
                anchor: bounds.origin,
                cursor: bounds.bottom_right(),
            })
        );
        assert_eq!(registration.bounds(), bounds);
        assert_eq!(registration.scroll_offset(), point(px(3.), px(4.)));
        assert_eq!(registration.scope(), scope);
        assert_eq!(registration.document_order(), 9);
        assert_eq!(registration.text_bounds(), &[bounds]);

        let (text, layout) = laid_out_runs(&["aé"], cx).pop().unwrap();
        let text_run = TextSelectionRun::new(text.clone(), layout.clone(), layout.bounds())
            .with_document_order(3);
        assert_eq!(text_run.document_order(), 3);
        assert_eq!(text_run.text(), &text);
        assert_eq!(text_run.layout().len(), layout.len());
        assert_eq!(text_run.bounds(), layout.bounds());

        let projection = TextSelectionProjection {
            ranges: vec![Some(1..3)],
            is_active: true,
        };
        assert_eq!(projection.ranges(), &[Some(1..3)]);
        assert!(projection.is_active());
    }

    #[gpui::test]
    fn selection_handle_is_the_public_adapter_seam(cx: &mut TestAppContext) {
        let selected = Rc::new(Cell::new(false));
        let selected_from_callback = selected.clone();
        cx.update(|cx| {
            let selection = TextSelectionHandle::new("initial", cx);
            let entity_id = selection.entity_id();
            selection.set_fallback_copy_text("updated", cx);
            selection.set_local_selection(true, cx);
            selection
                .subscribe(
                    move |event, _| {
                        if let TextSelectionEvent::SelectionChanged(snapshot) = event {
                            selected_from_callback.set(snapshot.is_some());
                        }
                    },
                    cx,
                )
                .detach();
            selection.focus_with(|_, _| {}, cx);
            selection.copy_with(|_| "copied".to_string(), cx);
            selection.resolve_content_key_with(|_, _| Some(TextSelectionContentKey::new(3)), cx);

            assert_eq!(selection.entity_id(), entity_id);
            assert_eq!(selection.snapshot(cx), None);
            assert_eq!(
                selection.update_runs(&[], cx),
                TextSelectionProjection::default()
            );
        });
        assert!(!selected.get());
    }

    #[gpui::test]
    fn selection_handle_can_subscribe_its_window_to_refresh(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("refresh", cx),
        });
        cx.update(|window, cx| {
            let selection = TextSelectionHandle::new("refresh", cx);
            selection.refresh_window_on_change(window, cx).detach();
        });
    }

    #[gpui::test]
    fn plain_projection_preserves_forward_reversed_and_unicode_ranges(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["aé🙂z"], cx).pop().unwrap();
        let run = text_run(0, text, layout.clone());
        let start = layout.position_for_index(1).unwrap();
        let end = layout.position_for_index(7).unwrap();

        let forward = project_ranges(Some(plain_snapshot(start, end)), std::slice::from_ref(&run));
        let reversed = project_ranges(Some(plain_snapshot(end, start)), &[run]);

        assert_eq!(forward.ranges(), &[Some(1..7)]);
        assert_eq!(reversed.ranges(), &[Some(1..7)]);
        assert!(forward.is_active());
        assert!(reversed.is_active());
    }

    #[gpui::test]
    fn double_click_expands_a_plain_run_to_the_input_word_boundary(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["one café, three"], cx).pop().unwrap();
        let run = text_run(0, text, layout.clone());
        let click = layout.position_for_index(6).unwrap();

        let (anchor, cursor) =
            carets_for_multi_click(std::slice::from_ref(&run), click, 2).unwrap();
        let states = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

        assert_eq!(states.ranges(), &[Some(4..9)]);
    }

    #[gpui::test]
    fn multi_click_uses_text_layout_window_coordinates_at_a_nonzero_origin(
        cx: &mut TestAppContext,
    ) {
        let mut runs = laid_out_runs(&["above", "alpha beta"], cx);
        let (text, layout) = runs.pop().unwrap();
        assert!(layout.bounds().origin.y > px(0.));
        let run = text_run(0, text, layout.clone());
        let click = layout.position_for_index(7).unwrap();

        let (anchor, cursor) =
            carets_for_multi_click(std::slice::from_ref(&run), click, 2).unwrap();
        let projection = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

        assert_eq!(projection.ranges(), &[Some(6..10)]);
    }

    #[gpui::test]
    fn triple_click_beside_a_short_line_selects_that_line(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["a long first line\nend"], cx)
            .pop()
            .unwrap();
        let run = text_run(0, text, layout.clone());
        // Right of "end", inside the run: the first line is wider.
        let beside = layout.position_for_index(21).unwrap() + point(px(20.), px(2.));
        assert!(run.bounds.contains(&beside));
        assert!(layout.index_for_position(beside).is_err());

        let (anchor, cursor) =
            carets_for_multi_click(std::slice::from_ref(&run), beside, 3).unwrap();
        let states = project_ranges(
            Some(plain_snapshot(anchor.origin, cursor.origin)),
            std::slice::from_ref(&run),
        );
        assert_eq!(states.ranges(), &[Some(18..21)]);
        // Two clicks beside the text still select nothing.
        assert!(carets_for_multi_click(&[run], beside, 2).is_none());
    }

    #[gpui::test]
    fn triple_click_expands_to_the_input_logical_line_not_the_visual_row(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["second line"], cx).pop().unwrap();
        let run = text_run(0, text, layout.clone());
        let click = layout.position_for_index(4).unwrap();

        let (anchor, cursor) =
            carets_for_multi_click(std::slice::from_ref(&run), click, 4).unwrap();
        let states = project_ranges(Some(plain_snapshot(anchor.origin, cursor.origin)), &[run]);

        assert_eq!(states.ranges(), &[Some(0..11)]);
        assert_eq!(line_range_at("first line\nsecond line\nthird", 15), 11..22);
    }

    #[gpui::test]
    fn plain_projection_spans_multiple_runs_and_leaves_empty_gutters_unselected(
        cx: &mut TestAppContext,
    ) {
        let mut runs = laid_out_runs(&["first", "", "second"], cx);
        let (first_text, first_layout) = runs.remove(0);
        let (gutter_text, gutter_layout) = runs.remove(0);
        let (second_text, second_layout) = runs.remove(0);
        let start = first_layout.position_for_index(2).unwrap();
        let end = second_layout.position_for_index(3).unwrap();
        let states = project_ranges(
            Some(plain_snapshot(start, end)),
            &[
                text_run(2, second_text, second_layout),
                text_run(1, gutter_text, gutter_layout),
                text_run(0, first_text, first_layout),
            ],
        );

        assert_eq!(states.ranges(), &[Some(0..3), None, Some(2..5)]);
        assert!(states.is_active());
    }

    #[gpui::test]
    fn plain_projection_caches_multiple_participant_copies_in_document_order(
        cx: &mut TestAppContext,
    ) {
        let mut runs = laid_out_runs(&["one", "two"], cx);
        let (first_text, first_layout) = runs.remove(0);
        let (second_text, second_layout) = runs.remove(0);
        let snapshot = plain_snapshot(
            first_layout.position_for_index(1).unwrap(),
            second_layout.position_for_index(2).unwrap(),
        );
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let first = FakeParticipant::new("", cx);
            let second = FakeParticipant::new("", cx);
            first.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                1,
                cx,
            );
            second.register(
                &mut selection_state,
                20.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );

            first
                .selection
                .0
                .update(cx, |state, cx| state.set_snapshot(Some(snapshot), cx));
            let projection = first
                .selection
                .update_runs(&[text_run(0, first_text, first_layout)], cx);
            assert_eq!(projection.ranges(), &[Some(1..3)]);
            assert!(projection.is_active());
            second
                .selection
                .0
                .update(cx, |state, cx| state.set_snapshot(Some(snapshot), cx));
            let projection = second
                .selection
                .update_runs(&[text_run(0, second_text, second_layout)], cx);
            assert_eq!(projection.ranges(), &[Some(0..2)]);
            assert!(projection.is_active());

            assert_eq!(selection_state.selected_text(cx), "tw\nne");
        });
    }

    #[gpui::test]
    fn plain_projection_invalidates_cached_copy_when_the_snapshot_changes(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["first"], cx).pop().unwrap();
        let first_snapshot = plain_snapshot(
            layout.position_for_index(1).unwrap(),
            layout.position_for_index(3).unwrap(),
        );
        let changed_snapshot = plain_snapshot(
            layout.position_for_index(3).unwrap(),
            layout.position_for_index(5).unwrap(),
        );
        let run = text_run(0, text, layout);
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            participant.selection.0.update(cx, |state, cx| {
                state.set_snapshot(Some(first_snapshot), cx);
                state.update_runs(std::slice::from_ref(&run));
            });
            assert_eq!(selection_state.selected_text(cx), "ir");

            participant.selection.0.update(cx, |state, cx| {
                state.set_snapshot(Some(changed_snapshot), cx);
            });
            assert_eq!(selection_state.selected_text(cx), "");

            participant.selection.update_runs(&[run], cx);
            assert_eq!(selection_state.selected_text(cx), "st");
            selection_state.clear(cx);
            participant.selection.set_local_selection(true, cx);
            assert_eq!(selection_state.selected_text(cx), "");
        });
    }

    #[gpui::test]
    fn plain_projection_orders_cached_runs_by_frame_order_not_input_order(cx: &mut TestAppContext) {
        let mut runs = laid_out_runs(&["one", "two"], cx);
        let (first_text, first_layout) = runs.remove(0);
        let (second_text, second_layout) = runs.remove(0);
        let snapshot = plain_snapshot(
            first_layout.position_for_index(1).unwrap(),
            second_layout.position_for_index(2).unwrap(),
        );
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            participant.selection.0.update(cx, |state, cx| {
                state.set_snapshot(Some(snapshot), cx);
                state.update_runs(&[
                    text_run(1, first_text, first_layout),
                    text_run(0, second_text, second_layout),
                ]);
            });

            assert_eq!(selection_state.selected_text(cx), "twne");
        });
    }

    #[gpui::test]
    fn plain_projection_safely_rejects_a_text_layout_length_mismatch(cx: &mut TestAppContext) {
        let (_, layout) = laid_out_runs(&["short"], cx).pop().unwrap();
        let start = layout.position_for_index(0).unwrap();
        let end = layout.position_for_index(5).unwrap();
        let states = project_ranges(
            Some(plain_snapshot(start, end)),
            &[text_run(0, SharedString::from("longer"), layout)],
        );

        assert_eq!(states.ranges(), &[None]);
        assert!(states.is_active());
    }

    #[test]
    fn project_selection_lines_handles_non_monotonic_rtl_glyphs() {
        // Visually left-to-right glyphs with descending byte indices, wrapped onto two rows:
        // "א"(0..2) "ב"(2..4) "ג"(4..6) " "(6..7) "ד"(7..9) "ה"(9..11) "ו"(11..13)
        // Row 0: 'ו'(11), 'ה'(9), 'ד'(7), ' '(6)
        // Row 1: 'ג'(4),  'ב'(2), 'א'(0)
        let text = "אבג דהו";
        let glyphs: gpui::ShapedGlyphs = [
            (11usize, 0.0_f32),
            (9, 8.0),
            (7, 16.0),
            (6, 24.0),
            (4, 32.0),
            (2, 40.0),
            (0, 48.0),
        ]
        .into_iter()
        .map(|(index, x)| ShapedGlyph {
            id: gpui::GlyphId(0),
            position: point(px(x), px(0.)),
            index,
            is_emoji: false,
        })
        .collect();
        let wrapped = Arc::new(WrappedLineLayout {
            unwrapped_layout: Arc::new(LineLayout {
                font_size: px(16.),
                width: px(56.),
                ascent: px(12.),
                descent: px(4.),
                runs: vec![ShapedRun {
                    font_id: gpui::FontId(0),
                    glyphs,
                }],
                len: text.len(),
            }),
            wrap_boundaries: smallvec::smallvec![WrapBoundary {
                run_ix: 0,
                glyph_ix: 4,
            }],
            wrap_width: Some(px(32.)),
        });
        let lines = [wrapped];
        let layout = SelectionLayout {
            lines: &lines,
            len: text.len(),
            origin: point(px(10.), px(20.)),
            line_height: px(20.),
            selection_bounds: None,
        };

        // Drag across the first two visual glyphs on row 0 ('ו' at 11..13 and 'ה' at 9..11).
        let row0_partial = project_selection_lines(
            text,
            SelectionLayout {
                lines: layout.lines,
                ..layout
            },
            point(px(10.), px(25.)),
            point(px(26.), px(25.)),
        );
        assert_eq!(row0_partial, Some(9..13));

        // Drag across all of row 1 ('ג' 4..6, 'ב' 2..4, 'א' 0..2).
        let row1_all = project_selection_lines(
            text,
            SelectionLayout {
                lines: layout.lines,
                ..layout
            },
            point(px(8.), px(45.)),
            point(px(50.), px(45.)),
        );
        assert_eq!(row1_all, Some(0..6));

        // Row 0 strictly inside band (RowSelection::All) while row 1 stops before all glyphs.
        let row0_all = project_selection_lines(
            text,
            SelectionLayout {
                lines: layout.lines,
                ..layout
            },
            point(px(10.), px(5.)),
            point(px(8.), px(45.)),
        );
        assert_eq!(row0_all, Some(6..13));
    }

    #[gpui::test]
    fn plain_projection_selects_wrapped_row_boundaries_accurately(cx: &mut TestAppContext) {
        struct NarrowWrappedView {
            text: SharedString,
            layout: Option<TextLayout>,
        }

        impl Render for NarrowWrappedView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let styled = StyledText::new(self.text.clone());
                self.layout = Some(styled.layout().clone());
                div().w(px(110.)).child(styled)
            }
        }

        let text = SharedString::from("Approve the draft first. Sending still requires approval.");
        let view = cx.add_window({
            let text = text.clone();
            move |_, _| NarrowWrappedView { text, layout: None }
        });
        cx.update_window(*view, |_, window, cx| {
            let _ = window.draw(cx);
        })
        .unwrap();
        let layout = cx.update(|cx| view.read(cx).unwrap().layout.clone().unwrap());
        let lines = layout.line_layouts();
        assert!(
            !lines[0].wrap_boundaries.is_empty(),
            "text must wrap onto multiple visual rows"
        );

        let run = text_run(0, text, layout.clone());
        let origin = layout.bounds().origin;
        let line_height = layout.line_height();
        let shaped = &lines[0].unwrapped_layout;
        let mut row_start = 0;
        let mut row_ranges = Vec::new();
        for boundary in &lines[0].wrap_boundaries {
            let row_end = shaped.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index;
            row_ranges.push(row_start..row_end);
            row_start = row_end;
        }
        row_ranges.push(row_start..lines[0].len());

        for (row_ix, expected) in row_ranges.into_iter().enumerate() {
            let y = origin.y + line_height * (row_ix as f32 + 0.5);
            let before = point(origin.x - px(4.), y);
            let after = point(origin.x + px(400.), y);
            for (start, end) in [(before, after), (after, before)] {
                let states =
                    project_ranges(Some(plain_snapshot(start, end)), std::slice::from_ref(&run));
                assert_eq!(
                    states.ranges(),
                    &[Some(expected.clone())],
                    "row {row_ix} mismatch for {start:?}..{end:?}"
                );
            }
        }
    }

    #[gpui::test]
    fn begin_update_and_end_publish_a_cross_participant_selection(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let first = FakeParticipant::new("first", cx);
            let second = FakeParticipant::new("second", cx);
            first.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            second.register(
                &mut selection_state,
                20.,
                TextSelectionScopeId::default(),
                1,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(1.), px(25.)), cx);
            assert!(selection_state.has_selection(cx));
            assert_eq!(selection_state.selected_text(cx), "first\nsecond");

            selection_state.end(cx);
            assert!(!selection_state.is_selecting());
        });
    }

    #[gpui::test]
    fn shift_extension_keeps_its_original_anchor_when_reversed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("participant", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );

            selection_state.begin(point(px(2.), px(2.)), false, cx);
            selection_state.end(cx);
            selection_state.begin(point(px(8.), px(2.)), true, cx);
            selection_state.end(cx);
            let first_anchor = selection_state.snapshot().unwrap().anchor();

            selection_state.begin(point(px(0.), px(2.)), true, cx);
            selection_state.end(cx);
            let reversed = selection_state.snapshot().unwrap();
            assert_eq!(reversed.anchor(), first_anchor);
            assert!(reversed.cursor().content_point().x < reversed.anchor().content_point().x);
        });
    }

    #[gpui::test]
    fn content_key_resolver_runs_outside_the_window_state_lease(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let state = cx.new(|_| WindowSelectionState::default());
            let participant = FakeParticipant::new("virtual", cx);
            let state_for_callback = state.clone();
            participant.selection.resolve_content_key_with(
                move |_, cx| {
                    let _ = state_for_callback.read(cx).snapshot();
                    Some(TextSelectionContentKey::new(7))
                },
                cx,
            );
            state.update(cx, |state, cx| {
                participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
                state.begin(point(px(1.), px(1.)), false, cx);
                state.update(point(px(8.), px(1.)), cx);
            });

            WindowSelectionState::resolve_content_keys(&state, cx);

            assert_eq!(
                state.read(cx).snapshot().unwrap().cursor().content_key(),
                Some(TextSelectionContentKey::new(7))
            );
        });
    }

    #[gpui::test]
    fn active_dnd_does_not_move_a_text_selection_cursor(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("unused", cx),
        });
        window
            .update(cx, |_, window, cx| {
                let mut state = WindowSelectionState::default();
                let participant = FakeParticipant::new("participant", cx);
                participant.register(&mut state, 0., TextSelectionScopeId::default(), 0, cx);
                state.begin(point(px(1.), px(1.)), false, cx);
                let before = state.cursor.as_ref().unwrap().point;
                state.update_in_window_with_active_drag(point(px(80.), px(1.)), true, window, cx);
                assert_eq!(state.cursor.as_ref().unwrap().point, before);
            })
            .unwrap();
    }

    #[gpui::test]
    fn shift_extension_falls_back_when_the_anchor_participant_was_swept(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let first = FakeParticipant::new("first", cx);
            let second = FakeParticipant::new("second", cx);
            first.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);

            selection_state.finish_frame(cx);
            selection_state.finish_frame(cx);
            second.register(
                &mut selection_state,
                20.,
                TextSelectionScopeId::default(),
                1,
                cx,
            );
            selection_state.begin(point(px(1.), px(21.)), true, cx);
            selection_state.update(point(px(8.), px(21.)), cx);
            selection_state.end(cx);

            assert_eq!(selection_state.selected_text(cx), "second");
        });
    }

    #[gpui::test]
    fn scope_and_suppression_prevent_unrelated_participants_from_participating(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let base = FakeParticipant::new("base", cx);
            let modal = FakeParticipant::new("modal", cx);
            base.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            modal.register(&mut selection_state, 20., TextSelectionScopeId(1), 1, cx);

            selection_state.set_active_scope(TextSelectionScopeId(1), cx);
            selection_state.begin(point(px(1.), px(21.)), false, cx);
            selection_state.update(point(px(8.), px(21.)), cx);
            selection_state.end(cx);
            assert_eq!(selection_state.selected_text(cx), "modal");

            selection_state.clear(cx);
            GlobalState::init(cx);
            GlobalState::suppress_text_selection(cx);
            selection_state.begin(point(px(1.), px(21.)), false, cx);
            selection_state.update(point(px(8.), px(21.)), cx);
            assert!(!selection_state.has_selection(cx));
        });
    }

    #[gpui::test]
    fn dead_participants_are_pruned_and_empty_selection_falls_back_safely(cx: &mut TestAppContext) {
        let selection_state = cx.update(|cx| {
            let selection_state = cx.new(|_| WindowSelectionState::default());
            let participant = FakeParticipant::new("gone", cx);
            selection_state.update(cx, |selection_state, cx| {
                participant.register(selection_state, 0., TextSelectionScopeId::default(), 0, cx)
            });
            selection_state
        });
        cx.update(|cx| {
            selection_state.update(cx, |selection_state, cx| {
                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(8.), px(1.)), cx);
                selection_state.end(cx);

                assert_eq!(selection_state.selected_text(cx), "");
                assert!(!selection_state.has_selection(cx));
            });
        });
    }

    #[gpui::test]
    fn text_selection_namespace_reports_copies_ends_and_clears_selection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("copied", cx),
        });
        cx.update(|window, cx| {
            let selection = view.read(cx).selection.clone();
            let selection_state = WindowSelectionState::ensure(window, cx);
            selection_state.update(cx, |selection_state, cx| {
                FakeParticipant { selection }.register(
                    selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    0,
                    cx,
                );
                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(8.), px(1.)), cx);
            });

            assert!(TextSelection::has_selection(window, cx));
            assert_eq!(TextSelection::selected_text(window, cx), "copied");
            TextSelection::end(window, cx);
            assert!(TextSelection::has_selection(window, cx));
            TextSelection::clear(window, cx);
            assert!(!TextSelection::has_selection(window, cx));
            assert_eq!(TextSelection::selected_text(window, cx), "");
        });
    }

    #[gpui::test]
    fn two_windows_isolate_selection_copy_clear_and_release_ownership(cx: &mut TestAppContext) {
        let first = cx.add_window(|_, cx| WindowOwnedSelectionView {
            selection: TextSelectionHandle::new("first", cx),
        });
        let second = cx.add_window(|_, cx| WindowOwnedSelectionView {
            selection: TextSelectionHandle::new("second", cx),
        });
        let first_selection = cx.update(|cx| first.read(cx).unwrap().selection.clone());
        let second_selection = cx.update(|cx| second.read(cx).unwrap().selection.clone());

        let first_state = cx
            .update_window(*first, |_, window, cx| {
                let _ = window.draw(cx);
                first_selection.set_local_selection(true, cx);
                assert_eq!(TextSelection::selected_text(window, cx), "first");
                WindowSelectionState::existing(window, cx)
                    .unwrap()
                    .downgrade()
            })
            .unwrap();
        cx.update_window(*second, |_, window, cx| {
            let _ = window.draw(cx);
            second_selection.set_local_selection(true, cx);
            assert_eq!(TextSelection::selected_text(window, cx), "second");
        })
        .unwrap();

        cx.update_window(*first, |_, window, cx| {
            TextSelection::clear(window, cx);
            assert_eq!(TextSelection::selected_text(window, cx), "");
        })
        .unwrap();
        cx.update_window(*second, |_, window, cx| {
            assert_eq!(TextSelection::selected_text(window, cx), "second");
        })
        .unwrap();

        cx.update_window(*first, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();

        assert!(first_state.upgrade().is_none());
        cx.update_window(*second, |_, window, cx| {
            assert_eq!(TextSelection::selected_text(window, cx), "second");
        })
        .unwrap();
        cx.update(|cx| {
            assert_eq!(cx.global::<SelectionStateRegistry>().0.len(), 1);
        });
    }

    #[gpui::test]
    fn copy_callback_can_reenter_window_and_handle_selection(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let state = WindowSelectionState::existing(window, cx).unwrap();
            let selection = TextSelectionHandle::new("fallback", cx);
            let state_for_copy = state.clone();
            let selection_for_copy = selection.clone();
            selection.copy_with(
                move |cx: &mut App| {
                    state_for_copy.update(cx, |state, _| {
                        assert!(state.snapshot().is_some());
                    });
                    assert!(selection_for_copy.snapshot(cx).is_some());
                    selection_for_copy.set_fallback_copy_text("reentered", cx);
                    "reentrant copy".to_string()
                },
                cx,
            );
            state.update(cx, |state, cx| {
                FakeParticipant {
                    selection: selection.clone(),
                }
                .register(state, 0., TextSelectionScopeId::default(), 0, cx);
                state.begin(point(px(1.), px(1.)), false, cx);
                state.update(point(px(8.), px(1.)), cx);
                state.end(cx);
            });

            assert_eq!(TextSelection::selected_text(window, cx), "reentrant copy");
        });
    }

    #[gpui::test]
    fn cross_participant_selection_excludes_participants_outside_its_document_interval(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let first = FakeParticipant::new("first", cx);
            let second = FakeParticipant::new("second", cx);
            let third = FakeParticipant::new("third", cx);
            first.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            second.register(
                &mut selection_state,
                20.,
                TextSelectionScopeId::default(),
                1,
                cx,
            );
            third.register(
                &mut selection_state,
                40.,
                TextSelectionScopeId::default(),
                2,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(1.), px(25.)), cx);
            selection_state.end(cx);

            assert_eq!(selection_state.selected_text(cx), "first\nsecond");
            assert!(third.selection.snapshot(cx).is_none());
        });
    }

    #[gpui::test]
    fn changing_scope_clears_the_previous_scope_selection(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let base = FakeParticipant::new("base", cx);
            let modal = FakeParticipant::new("modal", cx);
            base.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            modal.register(
                &mut selection_state,
                20.,
                TextSelectionScopeId::from_raw(1),
                1,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);
            selection_state.set_active_scope(TextSelectionScopeId::from_raw(1), cx);

            assert!(!selection_state.has_selection(cx));
            assert!(base.selection.snapshot(cx).is_none());
        });
    }

    #[gpui::test]
    fn blank_only_drag_never_publishes_or_copies_selection(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("participant", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );

            selection_state.begin(point(px(200.), px(1.)), false, cx);
            selection_state.update(point(px(200.), px(8.)), cx);
            selection_state.end(cx);

            assert!(!selection_state.has_selection(cx));
            assert_eq!(selection_state.selected_text(cx), "");
            assert!(participant.selection.snapshot(cx).is_none());
        });
    }

    #[gpui::test]
    fn unmounted_selection_does_not_revive_when_the_participant_returns(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("stale", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);
            assert_eq!(selection_state.selected_text(cx), "stale");

            selection_state.finish_frame(cx);
            selection_state.finish_frame(cx);
            assert_eq!(selection_state.selected_text(cx), "");
            assert!(participant.selection.snapshot(cx).is_none());
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            assert_eq!(selection_state.selected_text(cx), "");
            assert!(participant.selection.snapshot(cx).is_none());

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);
            assert_eq!(selection_state.selected_text(cx), "stale");
        });
    }

    #[gpui::test]
    fn removing_an_unselected_participant_preserves_the_current_selection(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let selected = FakeParticipant::new("selected", cx);
            let unrelated = FakeParticipant::new("unrelated", cx);
            let scope = TextSelectionScopeId::default();
            selected.register(&mut selection_state, 0., scope, 0, cx);
            unrelated.register(&mut selection_state, 20., scope, 1, cx);
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);
            assert_eq!(selection_state.selected_text(cx), "selected");

            selection_state.finish_frame(cx);
            selected.register(&mut selection_state, 0., scope, 0, cx);
            selection_state.finish_frame(cx);
            assert_eq!(selection_state.selected_text(cx), "selected");
            unrelated.register(&mut selection_state, 20., scope, 1, cx);
            assert_eq!(selection_state.selected_text(cx), "selected");
        });
    }

    #[gpui::test]
    fn removing_either_range_endpoint_discards_the_shared_selection(cx: &mut TestAppContext) {
        for remove_anchor in [true, false] {
            cx.update(|cx| {
                let mut selection_state = WindowSelectionState::default();
                let anchor = FakeParticipant::new("anchor", cx);
                let cursor = FakeParticipant::new("cursor", cx);
                let scope = TextSelectionScopeId::default();
                anchor.register(&mut selection_state, 0., scope, 0, cx);
                cursor.register(&mut selection_state, 20., scope, 1, cx);
                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(8.), px(21.)), cx);
                selection_state.end(cx);
                assert_eq!(selection_state.selected_text(cx), "anchor\ncursor");
                selection_state.finish_frame(cx);

                if remove_anchor {
                    cursor.register(&mut selection_state, 20., scope, 1, cx);
                } else {
                    anchor.register(&mut selection_state, 0., scope, 0, cx);
                }
                selection_state.finish_frame(cx);
                assert_eq!(selection_state.selected_text(cx), "");
                anchor.register(&mut selection_state, 0., scope, 0, cx);
                cursor.register(&mut selection_state, 20., scope, 1, cx);
                assert_eq!(selection_state.selected_text(cx), "");
            });
        }
    }

    #[gpui::test]
    fn clear_or_unmount_stops_auto_scroll_before_discarding_the_anchor(cx: &mut TestAppContext) {
        for unmount in [false, true] {
            let commands = Rc::new(RefCell::new(Vec::new()));
            let observed = commands.clone();
            let (mut selection_state, participant) = cx.update(|cx| {
                let selection_state = WindowSelectionState::default();
                let participant = FakeParticipant::new("scroll", cx);
                participant
                    .selection
                    .subscribe(
                        move |event, _| {
                            if let TextSelectionEvent::AutoScroll(delta) = event {
                                observed.borrow_mut().push(*delta);
                            }
                        },
                        cx,
                    )
                    .detach();
                (selection_state, participant)
            });
            cx.run_until_parked();
            cx.update(|cx| {
                participant.register(
                    &mut selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    0,
                    cx,
                );

                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(1.), px(25.)), cx);
                if unmount {
                    selection_state.finish_frame(cx);
                    selection_state.finish_frame(cx);
                } else {
                    selection_state.clear(cx);
                }
            });
            cx.run_until_parked();
            assert!(commands.borrow().iter().any(Option::is_some));
            assert_eq!(commands.borrow().last(), Some(&None));
        }
    }

    #[gpui::test]
    fn drag_auto_scroll_stops_when_the_content_mask_collapses(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("unused", cx),
        });
        window
            .update(cx, |_, window, cx| {
                let state = cx.new(|_| WindowSelectionState::default());
                let participant = FakeParticipant::new("participant", cx);
                state.update(cx, |state, cx| {
                    participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
                    state.begin(point(px(1.), px(1.)), false, cx);
                });
                // The scrollable ancestor got clipped away mid-drag, so the
                // refreshed registration carries a collapsed content mask.
                let collapsed = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(0.)));
                state.update(cx, |state, cx| {
                    state.register_participant(
                        participant.selection.clone(),
                        TextSelectionRegistration::new(
                            Hitbox {
                                id: HitboxId::placeholder(),
                                bounds: collapsed,
                                content_mask: ContentMask { bounds: collapsed },
                                behavior: HitboxBehavior::Normal,
                            },
                            collapsed,
                        )
                        .with_text_bounds(vec![collapsed]),
                        cx,
                    );
                    state.update_in_window(point(px(1.), px(50.)), window, cx);
                    assert!(!state.auto_scroll.is_active());
                    assert!(state.auto_scroll.last_drag_position.is_none());
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn drag_auto_scroll_starts_at_the_edge_that_hides_text(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("unused", cx),
        });
        let registration = |bounds: Bounds<Pixels>, mask: Bounds<Pixels>| {
            TextSelectionRegistration::new(
                Hitbox {
                    id: HitboxId::placeholder(),
                    bounds,
                    content_mask: ContentMask { bounds: mask },
                    behavior: HitboxBehavior::Normal,
                },
                bounds,
            )
            .with_text_bounds(vec![bounds])
        };
        window
            .update(cx, |_, window, cx| {
                let state = cx.new(|_| WindowSelectionState::default());
                let card = FakeParticipant::new("card", cx);
                let below = FakeParticipant::new("below", cx);
                // A card clips its own text and hides none of it.
                let card_bounds = Bounds::new(point(px(0.), px(40.)), size(px(100.), px(20.)));
                state.update(cx, |state, cx| {
                    state.register_participant(
                        card.selection.clone(),
                        registration(card_bounds, card_bounds),
                        cx,
                    );
                    state.begin(point(px(1.), px(45.)), false, cx);

                    // Nothing is hidden: leaving the card scrolls nothing.
                    state.update_in_window(point(px(1.), px(70.)), window, cx);
                    assert!(!state.auto_scroll.is_active());

                    // The viewport ends at 200 and cuts the text below the card.
                    let cut = Bounds::new(point(px(0.), px(190.)), size(px(100.), px(20.)));
                    let seen = Bounds::new(point(px(0.), px(190.)), size(px(100.), px(10.)));
                    state.register_participant(
                        below.selection.clone(),
                        registration(cut, seen),
                        cx,
                    );
                    state.update_in_window(point(px(1.), px(70.)), window, cx);
                    assert!(!state.auto_scroll.is_active());
                    state.update_in_window(point(px(1.), px(195.)), window, cx);
                    assert!(state.auto_scroll.is_active());
                    assert_eq!(
                        state.auto_scroll.last_drag_position,
                        Some(point(px(1.), px(195.)))
                    );
                    // Back inside the viewport, the scroll stops.
                    state.update_in_window(point(px(1.), px(70.)), window, cx);
                    assert!(!state.auto_scroll.is_active());
                    state.clear(cx);
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn pointer_moves_after_a_click_do_not_auto_scroll(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("unused", cx),
        });
        window
            .update(cx, |_, window, cx| {
                let state = cx.new(|_| WindowSelectionState::default());
                let participant = FakeParticipant::new("participant", cx);
                state.update(cx, |state, cx| {
                    participant.register(state, 0., TextSelectionScopeId::default(), 0, cx);
                    // A click on text keeps its anchor so shift-click can extend it.
                    state.begin(point(px(1.), px(1.)), false, cx);
                    state.end(cx);
                    assert!(state.anchor.is_some());

                    state.update_in_window(point(px(1.), px(50.)), window, cx);
                    assert!(!state.auto_scroll.is_active());
                });
            })
            .unwrap();
    }

    #[gpui::test]
    fn proxy_endpoints_break_equal_position_ties_by_document_order(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let later = FakeParticipant::new("later", cx);
            let earlier = FakeParticipant::new("earlier", cx);
            later.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                2,
                cx,
            );
            earlier.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                1,
                cx,
            );

            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(200.), px(25.)), cx);
            let endpoint = selection_state.snapshot().unwrap().cursor();

            assert_eq!(endpoint.entity_id(), Some(earlier.selection.entity_id()));
        });
    }

    #[gpui::test]
    fn equal_area_hovered_participants_break_ties_by_document_order(cx: &mut TestAppContext) {
        cx.update(|cx| {
            for _ in 0..64 {
                let mut selection_state = WindowSelectionState::default();
                let later = FakeParticipant::new("later", cx);
                let earliest = FakeParticipant::new("earliest", cx);
                let middle = FakeParticipant::new("middle", cx);
                later.register(
                    &mut selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    30,
                    cx,
                );
                earliest.register(
                    &mut selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    10,
                    cx,
                );
                middle.register(
                    &mut selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    20,
                    cx,
                );

                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(8.), px(1.)), cx);

                assert_eq!(
                    selection_state.snapshot().unwrap().anchor().entity_id(),
                    Some(earliest.selection.entity_id())
                );
            }
        });
    }

    #[gpui::test]
    fn text_selection_namespace_is_a_safe_no_op_until_the_element_is_rendered(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("not enabled", cx),
        });
        cx.update(|window, cx| {
            assert!(!TextSelection::has_selection(window, cx));
            assert_eq!(TextSelection::selected_text(window, cx), "");
            TextSelection::clear(window, cx);
            TextSelection::end(window, cx);
            assert!(!TextSelection::has_selection(window, cx));
        });
    }

    #[gpui::test]
    fn unit_selection_element_supports_scope_and_registration_on_the_first_frame(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| FirstFrameScopedSelectionView {
            selection: TextSelectionHandle::new("first frame", cx),
        });
        let selection = cx.update(|_, cx| view.read(cx).selection.clone());

        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let state = WindowSelectionState::existing(window, cx).unwrap();
            assert_eq!(
                state.read(cx).active_scope,
                TextSelectionScopeId::from_raw(23)
            );
            assert!(
                state
                    .read(cx)
                    .participants
                    .borrow()
                    .contains_key(&selection.entity_id())
            );
        });
    }

    #[gpui::test]
    fn lazy_registration_does_not_enable_queries_without_the_element(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, cx| WindowSelectionView {
            selection: TextSelectionHandle::new("registered", cx),
        });
        cx.update(|window, cx| {
            let selection = TextSelectionHandle::new("registered", cx);
            selection.set_local_selection(true, cx);
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(20.)));
            let hitbox = Hitbox {
                id: HitboxId::placeholder(),
                bounds,
                content_mask: ContentMask { bounds },
                behavior: HitboxBehavior::Normal,
            };
            selection.register(
                TextSelectionRegistration::new(hitbox, bounds).with_text_bounds(vec![bounds]),
                window,
                cx,
            );
            assert_eq!(TextSelection::selected_text(window, cx), "");
            assert!(!TextSelection::has_selection(window, cx));
            TextSelection::clear(window, cx);
            assert_eq!(TextSelection::selected_text(window, cx), "");
        });
    }

    struct RetainedSelectionText {
        text: Entity<crate::text::TextViewState>,
        renders: Rc<Cell<usize>>,
        scrollable: bool,
    }

    impl RetainedSelectionText {
        fn new(text: &str, cx: &mut App) -> Entity<Self> {
            let text = cx.new(|cx| crate::text::TextViewState::markdown(text, cx));
            cx.new(|_| Self {
                text,
                renders: Rc::new(Cell::new(0)),
                scrollable: false,
            })
        }
    }

    impl Render for RetainedSelectionText {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div()
                .w(px(240.))
                .h(px(32.))
                .child(crate::text::TextView::new(&self.text).scrollable(self.scrollable))
        }
    }

    struct RetainedSelectionRoot {
        texts: Vec<Entity<RetainedSelectionText>>,
    }

    impl Render for RetainedSelectionRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(TextSelectionLayer)
                .children(self.texts.iter().cloned())
        }
    }

    #[cfg(feature = "gpui-fast")]
    struct RetainedScrollingSelectionRoot {
        text: Entity<RetainedSelectionText>,
        unrelated: Entity<RetainedSelectionText>,
        scroll: gpui::ScrollHandle,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for RetainedScrollingSelectionRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(TextSelectionLayer)
                .child(
                    div()
                        .id("scrolling-texts")
                        .w(px(240.))
                        .h(px(64.))
                        .flex_none()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(div().h(px(352.)).child(self.text.clone())),
                )
                .child(self.unrelated.clone())
        }
    }

    fn draw_selection_frame(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }

    /// Dispatch the gesture and copy in the same update, before either paint
    /// or the TextView's selection subscription can repair its copy cache.
    fn select_retained_texts(
        last: usize,
        release: bool,
        cx: &mut gpui::VisualTestContext,
    ) -> String {
        cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            let mut bounds = state
                .read(cx)
                .participants
                .borrow()
                .values()
                .map(|participant| participant.registration.text_bounds[0])
                .collect::<Vec<_>>();
            bounds.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
            let start = point(bounds[0].left() + px(0.1), bounds[0].center().y);
            let end = point(bounds[last].right() - px(0.1), bounds[last].center().y);
            window.dispatch_event(
                gpui::PlatformInput::MouseDown(MouseDownEvent {
                    position: start,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(MouseMoveEvent {
                    position: end,
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }),
                cx,
            );
            if release {
                window.dispatch_event(
                    gpui::PlatformInput::MouseUp(MouseUpEvent {
                        position: end,
                        button: MouseButton::Left,
                        modifiers: gpui::Modifiers::default(),
                        click_count: 1,
                    }),
                    cx,
                );
            }
            assert!(TextSelection::has_selection(window, cx));
            TextSelection::selected_text(window, cx)
        })
    }

    /// Uses only the original public TextView/selection APIs and real retained
    /// views, so this also runs against the implementation before this fix.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn active_selection_keeps_unrelated_text_views_retained(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (root, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
            texts: ["alpha", "bravo", "charlie"]
                .into_iter()
                .map(|text| RetainedSelectionText::new(text, cx))
                .collect(),
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        assert_eq!(select_retained_texts(0, false, cx).trim(), "alpha");
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        let texts = root.read_with(cx, |root, _| root.texts.clone());
        let unrelated = texts[1].read_with(cx, |text, _| text.renders.clone());
        let before = unrelated.get();
        let first_line = cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            state
                .read(cx)
                .participants
                .borrow()
                .values()
                .map(|participant| participant.registration.text_bounds[0])
                .min_by(|a, b| a.top().partial_cmp(&b.top()).unwrap())
                .unwrap()
        });
        for fraction in [0.2, 0.4, 0.6, 0.8] {
            cx.update(|window, cx| {
                window.dispatch_event(
                    gpui::PlatformInput::MouseMove(MouseMoveEvent {
                        position: point(
                            first_line.left() + first_line.size.width * fraction,
                            first_line.center().y,
                        ),
                        pressed_button: Some(MouseButton::Left),
                        ..Default::default()
                    }),
                    cx,
                );
            });
            draw_selection_frame(cx);
        }
        assert_ne!(
            cx.update(|window, cx| TextSelection::selected_text(window, cx))
                .trim(),
            "alpha"
        );
        assert_eq!(
            unrelated.get(),
            before,
            "active registration redrew an unrelated view"
        );
    }

    #[gpui::test]
    fn active_selection_frame_publication_visits_participants_linearly(cx: &mut TestAppContext) {
        for count in [4, 16] {
            cx.update(crate::init);
            let (_, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
                texts: (0..count)
                    .map(|_| RetainedSelectionText::new("text", cx))
                    .collect(),
            });
            draw_selection_frame(cx);
            draw_selection_frame(cx);
            assert_eq!(select_retained_texts(0, false, cx).trim(), "text");
            draw_selection_frame(cx);
            draw_selection_frame(cx);
            cx.update(|window, cx| {
                let state = WindowSelectionState::existing(window, cx).unwrap();
                state.read(cx).snapshot_visits.set(0);
                window.refresh();
                window.draw(cx).clear(cx);
            });
            cx.run_until_parked();
            cx.update(|window, cx| {
                let state = WindowSelectionState::existing(window, cx).unwrap();
                let visits = state.read(cx).snapshot_visits.get();
                assert!(
                    visits >= count,
                    "the frame must actually visit the participants"
                );
                assert!(
                    visits <= 3 * count,
                    "{count} participants required {visits} snapshot visits"
                );
            });
        }
    }

    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn scrolling_selected_text_does_not_rebuild_unrelated_document_order(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (root, cx) = cx.add_window_view(|_, cx| {
            let scrolling = RetainedSelectionText::new("alpha\n\nbravo\n\ncharlie\n\ndelta", cx);
            scrolling.update(cx, |text, _| text.scrollable = true);
            RetainedSelectionRoot {
                texts: vec![scrolling, RetainedSelectionText::new("unrelated", cx)],
            }
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        assert_eq!(select_retained_texts(0, false, cx).trim(), "alpha");
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        let unrelated = root.read_with(cx, |root, cx| root.texts[1].read(cx).renders.clone());
        let before = unrelated.get();
        let previous_offset = cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            let registration = state
                .read(cx)
                .participants
                .borrow()
                .values()
                .find(|participant| participant.registration.self_scroll)
                .unwrap()
                .registration
                .clone();
            let offset = registration.scroll_offset;
            window.dispatch_event(
                gpui::PlatformInput::Scroll(ScrollEvent {
                    position: registration.bounds.center(),
                    delta: ScrollDelta::Pixels(point(px(0.), px(-20.))),
                    touch_phase: TouchPhase::Moved,
                    ..Default::default()
                }),
                cx,
            );
            offset
        });
        for _ in 0..3 {
            draw_selection_frame(cx);
        }
        cx.update(|window, cx| {
            let state = WindowSelectionState::existing(window, cx).unwrap();
            let participants = state.read(cx).participants.borrow();
            let scrolling = participants
                .values()
                .find(|participant| participant.registration.self_scroll)
                .unwrap();
            assert_ne!(
                scrolling.registration.scroll_offset, previous_offset,
                "the content must actually scroll"
            );
            assert!(!state.read(cx).refresh_held_cursor.get());
        });
        assert_eq!(
            unrelated.get(),
            before,
            "a content scroll must not request a full order rebuild"
        );
    }

    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn ancestor_scrolling_keeps_unrelated_text_views_retained(cx: &mut TestAppContext) {
        for selected in [false, true] {
            cx.update(crate::init);
            let (root, cx) = cx.add_window_view(|_, cx| RetainedScrollingSelectionRoot {
                text: RetainedSelectionText::new("alpha", cx),
                unrelated: RetainedSelectionText::new("unrelated", cx),
                scroll: gpui::ScrollHandle::new(),
            });
            draw_selection_frame(cx);
            draw_selection_frame(cx);
            if selected {
                assert_eq!(select_retained_texts(0, true, cx).trim(), "alpha");
                draw_selection_frame(cx);
                draw_selection_frame(cx);
            }
            let (scroll, renders, text) = root.read_with(cx, |root, cx| {
                (
                    root.scroll.clone(),
                    root.unrelated.read(cx).renders.clone(),
                    root.text.read(cx).text.clone(),
                )
            });
            let before = renders.get();
            let bounds_before = text.read_with(cx, |text, _| text.bounds());
            for _ in 0..4 {
                let previous_offset = scroll.offset();
                cx.update(|window, cx| {
                    window.dispatch_event(
                        gpui::PlatformInput::Scroll(ScrollEvent {
                            position: point(px(20.), px(20.)),
                            delta: ScrollDelta::Pixels(point(px(0.), px(-4.))),
                            touch_phase: TouchPhase::Moved,
                            ..Default::default()
                        }),
                        cx,
                    );
                });
                for _ in 0..3 {
                    draw_selection_frame(cx);
                }
                assert_ne!(scroll.offset(), previous_offset, "the ancestor must scroll");
                assert_eq!(
                    renders.get(),
                    before,
                    "ancestor scrolling rebuilt an unrelated text view (selected: {selected})"
                );
                let copied = cx.update(|window, cx| TextSelection::selected_text(window, cx));
                assert_eq!(copied.trim(), if selected { "alpha" } else { "" });
            }
            assert_ne!(text.read_with(cx, |text, _| text.bounds()), bounds_before);
        }
    }

    #[gpui::test]
    fn retained_text_order_survives_partial_frames_insertion_and_reordering(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        let (root, cx) = cx.add_window_view(|_, cx| RetainedSelectionRoot {
            texts: ["alpha", "bravo", "charlie"]
                .into_iter()
                .map(|text| RetainedSelectionText::new(text, cx))
                .collect(),
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        let words = |text: String| {
            text.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            words(select_retained_texts(2, true, cx)),
            ["alpha", "bravo", "charlie"]
        );
        let texts = root.read_with(cx, |root, _| root.texts.clone());
        for _ in 0..3 {
            texts[1].update(cx, |_, cx| cx.notify());
            draw_selection_frame(cx);
            assert_eq!(
                words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
                ["alpha", "bravo", "charlie"]
            );
        }
        root.update(cx, |root, cx| {
            root.texts
                .insert(1, RetainedSelectionText::new("delta", cx));
            cx.notify();
        });
        for _ in 0..3 {
            draw_selection_frame(cx);
        }
        assert_eq!(
            words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
            ["alpha", "delta", "bravo", "charlie"]
        );
        root.update(cx, |root, cx| {
            root.texts.swap(1, 2);
            cx.notify();
        });
        for _ in 0..3 {
            draw_selection_frame(cx);
        }
        assert_eq!(
            words(cx.update(|window, cx| TextSelection::selected_text(window, cx))),
            ["alpha", "bravo", "delta", "charlie"]
        );
        #[cfg(feature = "gpui-fast")]
        {
            let renders = texts[0].read_with(cx, |text, _| text.renders.clone());
            let before = renders.get();
            for _ in 0..3 {
                draw_selection_frame(cx);
            }
            assert_eq!(renders.get(), before, "order recovery must settle");
        }
        // Keep the endpoint's entity alive after removing its element. A
        // later remount must not resurrect the retired window gesture.
        root.update(cx, |root, cx| {
            root.texts.pop();
            cx.notify();
        });
        draw_selection_frame(cx);
        draw_selection_frame(cx);
        assert!(
            cx.update(|window, cx| TextSelection::selected_text(window, cx))
                .is_empty()
        );
        root.update(cx, |root, cx| {
            root.texts.push(texts[2].clone());
            cx.notify();
        });
        draw_selection_frame(cx);
        assert!(
            cx.update(|window, cx| TextSelection::selected_text(window, cx))
                .is_empty()
        );
    }

    /// A view reading the window's selection state, beside selectable text,
    /// counting its renders.
    #[cfg(feature = "gpui-fast")]
    struct SelectionStateReader {
        renders: Rc<Cell<usize>>,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for SelectionStateReader {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            if let Some(state) = WindowSelectionState::existing(window, cx) {
                let _ = state.read(cx).participants.borrow().len();
            }
            div().size_full()
        }
    }

    /// The selectable text of a [`ToggleSelectionElementView`] beside a
    /// [`SelectionStateReader`].
    #[cfg(feature = "gpui-fast")]
    struct ReaderBesideSelectionView {
        text: gpui::Entity<ToggleSelectionElementView>,
        reader: gpui::Entity<SelectionStateReader>,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for ReaderBesideSelectionView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(self.reader.clone())
                .child(self.text.clone())
        }
    }

    /// Selectable text drawn again, nothing about its selection changed,
    /// writes neither the window's selection state nor its own: a view
    /// reading them is retained, as it would not be had they changed.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn redrawing_selectable_text_leaves_its_readers_retained(cx: &mut TestAppContext) {
        let renders = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view(|_, cx| ReaderBesideSelectionView {
            text: cx.new(|cx| ToggleSelectionElementView {
                enabled: true,
                selection: TextSelectionHandle::new("text", cx),
            }),
            reader: cx.new(|_| SelectionStateReader {
                renders: renders.clone(),
            }),
        });
        let text = cx.update(|_, cx| view.read(cx).text.clone());
        let redraw = |cx: &mut gpui::VisualTestContext| {
            text.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| {
                let _ = window.draw(cx);
                window.simulate_next_frame(cx);
            });
            cx.run_until_parked();
        };
        redraw(cx);
        redraw(cx);
        let before = renders.get();
        for _ in 0..4 {
            redraw(cx);
        }
        assert_eq!(renders.get(), before, "the reader rendered again");
    }

    #[gpui::test]
    fn retained_selection_state_releases_and_does_not_resurrect_selection(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| ToggleSelectionElementView {
            enabled: true,
            selection: TextSelectionHandle::new("local", cx),
        });
        let selection = cx.update(|_, cx| view.read(cx).selection.clone());
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            selection.set_local_selection(true, cx);
            assert!(TextSelection::has_selection(window, cx));

            window.simulate_next_frame(cx);
            assert!(TextSelection::has_selection(window, cx));
            let _ = window.draw(cx);
            assert!(TextSelection::has_selection(window, cx));
        });
        view.update(cx, |view, cx| {
            view.enabled = false;
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert!(!TextSelection::has_selection(window, cx));
            assert_eq!(TextSelection::selected_text(window, cx), "");
            assert!(!selection.has_local_selection(cx));
        });

        view.update(cx, |view, cx| {
            view.enabled = true;
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            assert!(!TextSelection::has_selection(window, cx));
            assert_eq!(TextSelection::selected_text(window, cx), "");
        });
    }

    #[gpui::test]
    fn mounted_selection_element_does_not_keep_an_idle_frame_queue_alive(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            assert_eq!(window.simulate_next_frame(cx), 0);
            assert_eq!(window.simulate_next_frame(cx), 0);
            assert!(live_text_selection_state(window, cx).is_some());
        });
    }

    #[gpui::test]
    fn selection_element_initializes_suppression_and_respects_bubble_suppression(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, _| SelectionElementOnlyView);
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.simulate_mouse_down(
            point(px(1.), px(1.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(px(1.), px(1.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.update(|window, cx| {
            assert!(GlobalState::is_text_selection_suppressed(cx));
            assert!(!TextSelection::has_selection(window, cx));
        });
    }

    #[gpui::test]
    fn frame_sweep_keeps_a_participant_registered_before_the_selection_element_paints(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            let mut selection_state = WindowSelectionState::default();
            let participant = FakeParticipant::new("painted first", cx);
            participant.register(
                &mut selection_state,
                0.,
                TextSelectionScopeId::default(),
                0,
                cx,
            );
            selection_state.begin(point(px(1.), px(1.)), false, cx);
            selection_state.update(point(px(8.), px(1.)), cx);
            selection_state.end(cx);

            selection_state.finish_frame(cx);

            assert_eq!(selection_state.selected_text(cx), "painted first");
            assert!(participant.selection.snapshot(cx).is_some());
        });
    }

    #[gpui::test]
    fn two_selection_elements_schedule_only_one_post_frame_sweep(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
            selection: TextSelectionHandle::new("once", cx),
        });
        cx.update(|window, cx| {
            let selection_state = WindowSelectionState::ensure(window, cx);
            let selection = view.read(cx).selection.clone();
            selection_state.update(cx, |selection_state, cx| {
                FakeParticipant { selection }.register(
                    selection_state,
                    0.,
                    TextSelectionScopeId::default(),
                    0,
                    cx,
                );
                selection_state.begin(point(px(1.), px(1.)), false, cx);
                selection_state.update(point(px(8.), px(1.)), cx);
                selection_state.end(cx);
            });

            let _ = window.draw(cx);
            window.simulate_next_frame(cx);

            let items = selection_state.read(cx).copy_items(cx);
            assert_eq!(resolve_copy_items(items, cx), "once");
        });
    }

    #[gpui::test]
    fn duplicate_selection_elements_gate_real_pointer_gestures_and_reentrant_clear(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
            selection: TextSelectionHandle::new("once", cx),
        });
        let clear_count = Rc::new(Cell::new(0));
        cx.update(|window, cx| {
            let state = WindowSelectionState::ensure(window, cx);
            let state_for_clear = state;
            let count = clear_count.clone();
            let selection = view.read(cx).selection.clone();
            selection
                .subscribe(
                    move |event, cx| {
                        if matches!(event, TextSelectionEvent::Cleared) {
                            count.set(count.get() + 1);
                            let _ = state_for_clear.read(cx).snapshot();
                        }
                    },
                    cx,
                )
                .detach();
            let _ = window.draw(cx);
        });

        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(px(10.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.simulate_mouse_down(
            point(px(70.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        cx.simulate_mouse_up(
            point(px(70.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.update(|window, cx| assert!(TextSelection::has_selection(window, cx)));

        cx.simulate_mouse_down(
            point(px(15.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(px(85.), px(10.)),
            Some(MouseButton::Left),
            gpui::Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(px(85.), px(10.)),
            MouseButton::Left,
            gpui::Modifiers::default(),
        );
        cx.update(|window, cx| assert!(TextSelection::has_selection(window, cx)));
        assert_eq!(clear_count.get(), 3);
    }

    #[gpui::test]
    fn selection_layer_ends_a_mouse_gesture_when_the_release_is_lost(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["alpha bravo charlie delta"], cx)
            .pop()
            .unwrap();
        let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
            selection: TextSelectionHandle::new("", cx),
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let selection = view.read(cx).selection.clone();
            selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
        });
        let start = layout.position_for_index(1).unwrap();
        let selected_to = layout.position_for_index(7).unwrap();
        let beyond = layout.position_for_index(18).unwrap();
        cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(selected_to, MouseButton::Left, gpui::Modifiers::default());
        let before = cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            assert!(snapshot.is_selecting());
            (snapshot.anchor(), snapshot.cursor())
        });
        // No MouseUp: its delivery was consumed by a compositor resize grab.
        cx.simulate_mouse_move(beyond, None, gpui::Modifiers::default());
        cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            assert!(!snapshot.is_selecting());
            assert_eq!((snapshot.anchor(), snapshot.cursor()), before);
        });
    }

    #[gpui::test]
    fn selection_layer_ends_when_a_control_consumes_the_release(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["alpha bravo charlie delta"], cx)
            .pop()
            .unwrap();
        let (view, cx) = cx.add_window_view(|_, cx| MouseUpConsumingView {
            selection: TextSelectionHandle::new("", cx),
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let selection = view.read(cx).selection.clone();
            selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
        });
        let start = layout.position_for_index(1).unwrap();
        let selected_to = layout.position_for_index(7).unwrap();
        cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(selected_to, MouseButton::Left, gpui::Modifiers::default());
        let before = cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            assert!(snapshot.is_selecting());
            (snapshot.anchor(), snapshot.cursor())
        });
        // The control under the pointer stops the release from bubbling.
        cx.simulate_mouse_up(selected_to, MouseButton::Left, gpui::Modifiers::default());
        cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            assert!(!snapshot.is_selecting());
            assert_eq!((snapshot.anchor(), snapshot.cursor()), before);
        });
    }

    #[gpui::test]
    fn selection_layer_ignores_presses_on_the_native_window_frame(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["alpha bravo charlie delta"], cx)
            .pop()
            .unwrap();
        let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
            selection: TextSelectionHandle::new("", cx),
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let selection = view.read(cx).selection.clone();
            selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
        });
        let start = layout.position_for_index(1).unwrap();
        let selected_to = layout.position_for_index(7).unwrap();
        cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(selected_to, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_up(selected_to, MouseButton::Left, gpui::Modifiers::default());
        let selected = cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            (snapshot.anchor(), snapshot.cursor())
        });
        // A press on the native title bar arrives above the client area and
        // the move loop swallows its release.
        let title_bar = point(start.x, px(-12.));
        cx.simulate_mouse_down(title_bar, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(start, MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_move(selected_to, None, gpui::Modifiers::default());
        cx.update(|_, cx| {
            let snapshot = view.read(cx).selection.snapshot(cx).unwrap();
            assert!(!snapshot.is_selecting());
            assert_eq!((snapshot.anchor(), snapshot.cursor()), selected);
        });
    }

    #[gpui::test]
    fn selection_layer_handles_real_double_and_triple_click_events(cx: &mut TestAppContext) {
        let (text, layout) = laid_out_runs(&["alpha beta"], cx).pop().unwrap();
        let (view, cx) = cx.add_window_view(|_, cx| DoubleSelectionElementView {
            selection: TextSelectionHandle::new("", cx),
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            let selection = view.read(cx).selection.clone();
            selection.resolve_content_key_with(|_, _| Some(TextSelectionContentKey::new(17)), cx);
            selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
        });

        let position = layout.position_for_index(7).unwrap();
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
        });
        cx.update(|window, cx| {
            let selection = view.read(cx).selection.clone();
            selection.update_runs(&[text_run(0, text.clone(), layout.clone())], cx);
            assert_eq!(TextSelection::selected_text(window, cx), "beta");
            let snapshot = selection.snapshot(cx).unwrap();
            assert_eq!(
                snapshot.anchor().content_key(),
                Some(TextSelectionContentKey::new(17))
            );
            assert_eq!(
                snapshot.cursor().content_key(),
                Some(TextSelectionContentKey::new(17))
            );
        });

        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count: 3,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count: 3,
        });
        cx.update(|window, cx| {
            let selection = view.read(cx).selection.clone();
            selection.update_runs(&[text_run(0, text, layout)], cx);
            assert_eq!(TextSelection::selected_text(window, cx), "alpha beta");
        });
    }

    /// Each text a [`crate::SelectableText`] of its own, one below the other.
    struct SelectableTextsView {
        texts: Vec<&'static str>,
    }

    impl Render for SelectableTextsView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(
                    div()
                        .w(px(400.))
                        .children(self.texts.iter().enumerate().map(|(ix, text)| {
                            crate::SelectableText::new(("text", ix), *text)
                                .document_order(ix as u64)
                        })),
                )
        }
    }

    /// Two texts contained together, then one contained on its own.
    struct ContainedTextsView;

    impl Render for ContainedTextsView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text = |ix: usize, text: &'static str| {
                crate::SelectableText::new(("text", ix), text).document_order(ix as u64)
            };
            div().size_full().child(TextSelectionLayer).child(
                div()
                    .w(px(400.))
                    .child(
                        div()
                            .child(text(0, "alpha"))
                            .child(text(1, "beta"))
                            .contain_text_selection("first"),
                    )
                    .child(
                        div()
                            .child(text(2, "gamma"))
                            .contain_text_selection("second"),
                    ),
            )
        }
    }

    #[gpui::test]
    fn a_drag_stays_in_the_element_containing_its_start(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| ContainedTextsView);
        painted_selection(cx);

        press_at("alpha", 0, 1, false, cx);
        assert_eq!(drag_to("beta", 2, cx), "alpha\nbe");
        assert_eq!(drag_to("gamma", 3, cx), "alpha\nbeta");
        release(1, cx);
        assert_eq!(painted_selection(cx), "alpha\nbeta");

        press_at("gamma", 3, 1, false, cx);
        assert_eq!(drag_to("alpha", 0, cx), "gam");
        release(1, cx);
        assert_eq!(painted_selection(cx), "gam");
    }

    /// Two contained panes side by side, the left text lower than the right,
    /// the right one's content occluding what is under it.
    struct SideBySidePanesView;

    impl Render for SideBySidePanesView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text = |ix: usize, text: &'static str| {
                crate::SelectableText::new(("text", ix), text).document_order(ix as u64)
            };
            div().size_full().child(TextSelectionLayer).child(
                div()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .w(px(200.))
                            .h(px(200.))
                            .pt(px(40.))
                            .child(text(0, "left pane"))
                            .contain_text_selection("left"),
                    )
                    .child(
                        div()
                            .w(px(200.))
                            .h(px(200.))
                            .child(div().size_full().occlude().child(text(1, "right pane")))
                            .contain_text_selection("right"),
                    ),
            )
        }
    }

    fn press_at_point(position: Point<Pixels>, cx: &mut gpui::VisualTestContext) {
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        });
    }

    #[gpui::test]
    fn a_blank_press_in_a_contained_element_stays_in_it(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SideBySidePanesView);
        painted_selection(cx);

        // Below the right pane's text: anchored at its end, not at the
        // left pane's text, whose top is the nearest above the press.
        press_at_point(point(px(300.), px(150.)), cx);
        assert_eq!(drag_to("right pane", 3, cx), "ht pane");
        assert_eq!(drag_to("left pane", 3, cx), "");
        release(1, cx);

        // Beside the left pane's text, above it.
        press_at_point(point(px(150.), px(10.)), cx);
        assert_eq!(drag_to("left pane", 4, cx), "left");
        assert_eq!(drag_to("right pane", 3, cx), "");
        release(1, cx);
    }

    #[gpui::test]
    fn a_shift_click_after_a_double_click_stays_out_of_other_panes(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SideBySidePanesView);
        painted_selection(cx);

        press_at("left pane", 1, 2, false, cx);
        release(2, cx);
        assert_eq!(painted_selection(cx), "left");

        press_at("right pane", 7, 1, true, cx);
        release(1, cx);
        assert_eq!(painted_selection(cx), "");
    }

    /// Uncontained text around a contained element.
    struct TextAroundContainedView;

    impl Render for TextAroundContainedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text = |ix: usize, text: &'static str| {
                crate::SelectableText::new(("text", ix), text).document_order(ix as u64)
            };
            div().size_full().child(TextSelectionLayer).child(
                div()
                    .w(px(400.))
                    .child(text(0, "before"))
                    .child(
                        div()
                            .pb(px(40.))
                            .child(text(1, "inside"))
                            .contain_text_selection("contained"),
                    )
                    .child(div().h(px(40.)))
                    .child(text(2, "after")),
            )
        }
    }

    #[gpui::test]
    fn a_drag_from_outside_never_reaches_contained_text(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| TextAroundContainedView);
        painted_selection(cx);

        press_at("before", 0, 1, false, cx);
        assert_eq!(drag_to("inside", 3, cx), "before");
        assert_eq!(drag_to("after", 3, cx), "before\naft");
        release(1, cx);
        assert_eq!(painted_selection(cx), "before\naft");

        // On the uncontained blank space between the contained element and
        // `after`: anchored at the end of `before`, the uncontained text
        // above, not in the contained text right above the press.
        let gap = cx.update(|window, cx| {
            let after = painted_position("after", 0, window, cx);
            point(after.x, after.y - px(20.))
        });
        press_at_point(gap, cx);
        assert_eq!(drag_to("inside", 3, cx), "");
        assert_eq!(drag_to("after", 3, cx), "aft");
        release(1, cx);

        // From the contained text, a drag never leaves it.
        press_at("inside", 0, 1, false, cx);
        assert_eq!(drag_to("after", 3, cx), "inside");
        // Above it, the cursor goes to its start.
        assert_eq!(drag_to("before", 2, cx), "");
        release(1, cx);
    }

    #[gpui::test]
    fn a_shift_click_in_another_contained_element_starts_over(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| ContainedTextsView);
        painted_selection(cx);

        press_at("alpha", 0, 1, false, cx);
        release(1, cx);
        press_at("beta", 2, 1, true, cx);
        release(1, cx);
        assert_eq!(painted_selection(cx), "alpha\nbe");

        press_at("gamma", 3, 1, true, cx);
        assert_eq!(painted_selection(cx), "");
        assert_eq!(drag_to("gamma", 1, cx), "am");
        release(1, cx);
        assert_eq!(painted_selection(cx), "am");
    }

    /// A contained element inside another.
    struct NestedContainedView;

    impl Render for NestedContainedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let text = |ix: usize, text: &'static str| {
                crate::SelectableText::new(("text", ix), text).document_order(ix as u64)
            };
            div().size_full().child(TextSelectionLayer).child(
                div()
                    .w(px(400.))
                    .child(text(0, "outer one"))
                    .child(
                        div()
                            .pb(px(40.))
                            .child(text(1, "inner"))
                            .contain_text_selection("inner"),
                    )
                    .child(text(2, "outer two"))
                    .contain_text_selection("outer"),
            )
        }
    }

    #[gpui::test]
    fn nested_contained_elements_keep_their_own_text(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| NestedContainedView);
        painted_selection(cx);

        // The inner element's text is left out of a selection across it.
        press_at("outer one", 0, 1, false, cx);
        assert_eq!(drag_to("outer two", 3, cx), "outer one\nout");
        release(1, cx);

        press_at("inner", 0, 1, false, cx);
        assert_eq!(drag_to("outer two", 3, cx), "inner");
        release(1, cx);

        // Blank space in the inner element, below its text.
        let blank = cx.update(|window, cx| {
            let inner = painted_position("inner", 2, window, cx);
            point(inner.x, inner.y + px(25.))
        });
        press_at_point(blank, cx);
        assert_eq!(drag_to("inner", 2, cx), "ner");
        assert_eq!(drag_to("outer one", 0, cx), "inner");
        release(1, cx);
    }

    /// The middle of the character at `index` of `text`, as it was painted.
    fn painted_position(text: &str, index: usize, window: &Window, cx: &App) -> Point<Pixels> {
        let state = WindowSelectionState::existing(window, cx).unwrap();
        let participants = state.read(cx).participants.borrow();
        participants
            .values()
            .filter_map(|registration| registration.participant.upgrade())
            .find_map(|participant| {
                let runs = participant.read(cx).runs.borrow();
                let run = runs.iter().find(|run| run.text.as_ref() == text)?;
                let position = run.layout.position_for_index(index)?;
                Some(point(
                    position.x + px(1.),
                    position.y + run.layout.line_height() / 2.,
                ))
            })
            .unwrap()
    }

    /// Presses the left button `click_count` times at the character `index`
    /// of `text`, and returns where.
    fn press_at(
        text: &str,
        index: usize,
        click_count: usize,
        shift: bool,
        cx: &mut gpui::VisualTestContext,
    ) -> Point<Pixels> {
        let position = cx.update(|window, cx| painted_position(text, index, window, cx));
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: gpui::Modifiers {
                shift,
                ..Default::default()
            },
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
        position
    }

    /// Drags the pressed button to the character `index` of `text`, and
    /// returns the text selected there.
    fn drag_to(text: &str, index: usize, cx: &mut gpui::VisualTestContext) -> String {
        let position = cx.update(|window, cx| painted_position(text, index, window, cx));
        cx.simulate_event(MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            modifiers: gpui::Modifiers::default(),
        });
        painted_selection(cx)
    }

    fn release(click_count: usize, cx: &mut gpui::VisualTestContext) {
        let position = cx.update(|window, _| window.mouse_position());
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers: gpui::Modifiers::default(),
            button: MouseButton::Left,
            click_count,
        });
    }

    fn painted_selection(cx: &mut gpui::VisualTestContext) -> String {
        cx.update(|window, cx| {
            let _ = window.draw(cx);
            TextSelection::selected_text(window, cx)
        })
    }

    #[gpui::test]
    fn double_click_drag_extends_the_selection_by_words(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView {
            texts: vec!["one two three", "four five six"],
        });
        painted_selection(cx);

        press_at("one two three", 5, 2, false, cx);
        assert_eq!(painted_selection(cx), "two");
        assert_eq!(drag_to("one two three", 9, cx), "two three");
        // Backward, the whole of the word the drag started from stays.
        assert_eq!(drag_to("one two three", 1, cx), "one two");
        assert_eq!(drag_to("four five six", 6, cx), "two three\nfour five");
        release(2, cx);
        assert_eq!(painted_selection(cx), "two three\nfour five");
    }

    #[gpui::test]
    fn a_press_without_a_release_does_not_keep_a_stale_selection(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView {
            texts: vec!["one two three", "four five six"],
        });
        painted_selection(cx);

        press_at("one two three", 0, 1, false, cx);
        assert_eq!(drag_to("one two three", 7, cx), "one two");

        press_at("four five six", 2, 1, false, cx);
        release(1, cx);
        assert_eq!(painted_selection(cx), "");
    }

    #[gpui::test]
    fn triple_click_drag_extends_the_selection_by_lines(cx: &mut TestAppContext) {
        let text = "first line\nsecond line\nthird line";
        let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView { texts: vec![text] });
        painted_selection(cx);

        press_at(text, 13, 3, false, cx);
        assert_eq!(painted_selection(cx), "second line");
        assert_eq!(drag_to(text, 25, cx), "second line\nthird line");
        assert_eq!(drag_to(text, 2, cx), "first line\nsecond line");
        release(3, cx);
        assert_eq!(painted_selection(cx), "first line\nsecond line");
    }

    #[gpui::test]
    fn shift_click_after_a_double_click_extends_by_words(cx: &mut TestAppContext) {
        let text = "one two three";
        let (_, cx) = cx.add_window_view(|_, _| SelectableTextsView { texts: vec![text] });
        painted_selection(cx);

        press_at(text, 5, 2, false, cx);
        release(2, cx);
        press_at(text, 9, 1, true, cx);
        release(1, cx);
        assert_eq!(painted_selection(cx), "two three");
        press_at(text, 1, 1, true, cx);
        release(1, cx);
        assert_eq!(painted_selection(cx), "one two");

        // A plain click ends the word selection: a drag from it is by characters.
        press_at(text, 5, 1, false, cx);
        assert_eq!(drag_to(text, 9, cx), "wo t");
        release(1, cx);
    }

    /// A view showing selectable text, counting its renders.
    #[cfg(feature = "gpui-fast")]
    struct CountedTextView {
        renders: Rc<Cell<usize>>,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for CountedTextView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div()
                .w(px(400.))
                .child(crate::SelectableText::new("counted", "Hello"))
        }
    }

    #[cfg(feature = "gpui-fast")]
    struct LayerOverCountedView {
        text: Entity<CountedTextView>,
        tick: usize,
    }

    #[cfg(feature = "gpui-fast")]
    impl Render for LayerOverCountedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(self.tick.to_string())
                .child(self.text.clone())
                .child(TextSelectionLayer)
        }
    }

    /// The selection layer runs on every frame. It must not mark the state
    /// every selectable text reads as written once it has subscribed, or a
    /// retained view showing selectable text is built again on every frame.
    /// The layer is drawn after the text, so its write follows the read.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn the_selection_layer_leaves_views_with_selectable_text_retained(cx: &mut TestAppContext) {
        let renders = Rc::new(Cell::new(0));
        let (outer, cx) = cx.add_window_view({
            let renders = renders.clone();
            move |_, cx| LayerOverCountedView {
                text: cx.new(|_| CountedTextView { renders }),
                tick: 0,
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let rendered = renders.get();
        for tick in 1..=3 {
            cx.update(|window, cx| {
                outer.update(cx, |outer, cx| {
                    outer.tick = tick;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
            });
        }
        assert_eq!(renders.get(), rendered, "the text view was built again");
    }
}
