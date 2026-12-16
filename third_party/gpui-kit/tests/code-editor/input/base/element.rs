#[cfg(test)]
#[path = "diagnostic_tests.rs"]
mod diagnostic_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{
        Editor, EditorMode, EditorState, FoldPlaceholderRenderer, FoldRange, GutterDecoration,
        GutterDecorationCollection, OverviewRulerDecoration, OverviewRulerDecorationCollection,
        Position, RangeDecoration, Redo, TextDecoration, Undo,
    };
    use crate::input::{InputHit, InputHitArea};
    use crate::{ScrollbarMode, ScrollbarStyles, ScrollbarTheme, Theme};
    use gpui::{
        AppContext as _, Context, EntityInputHandler as _, ListAlignment, ListOffset, ListState,
        Render, TestAppContext, VisualTestContext, div, list,
    };

    struct FontSizeHarness(Entity<crate::input::TextareaState>, Pixels);

    impl Render for FontSizeHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().text_size(self.1).child(
                div()
                    .w(px(240.))
                    .child(crate::input::Textarea::new(&self.0)),
            )
        }
    }

    /// A larger font at the same width re-wraps the text into more rows: an
    /// auto-growing field takes their height without any other redraw.
    #[gpui::test]
    fn auto_grow_textarea_follows_rewrap_at_unchanged_width(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let long = "5277e49f-ad10-4d1c-9ce1-0123456789ab-5277e49f-ad10-4d1c-9ce1-0123456789ab";
        let (view, cx) = cx.add_window_view(move |window, cx| {
            FontSizeHarness(
                cx.new(|cx| {
                    crate::input::TextareaState::new(window, cx)
                        .auto_grow(1, 20)
                        .default_value(long)
                }),
                px(12.),
            )
        });
        let field = view.read_with(cx, |view, _| view.0.clone());
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }
        view.update(cx, |view, cx| {
            view.1 = px(24.);
            cx.notify();
        });
        // Only the event loop and the frames the input itself asks for.
        cx.run_until_parked();
        while cx.update(|window, cx| window.simulate_next_frame(cx)) > 0 {
            cx.run_until_parked();
        }
        let (height, line, wrapped) = field.read_with(cx, |f, _| {
            (
                f.text_bounds().unwrap().size.height,
                f.line_height().unwrap(),
                f.display_map().wrap_row_count(),
            )
        });
        assert!(wrapped > 4, "{wrapped} rows");
        assert!(
            height >= line * wrapped as f32 - px(0.01),
            "{height:?} for {wrapped} rows of {line:?}"
        );
    }

    struct FirstFrameHarness(Option<Entity<crate::input::TextareaState>>);

    impl Render for FirstFrameHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                div().w(px(240.)).children(
                    self.0
                        .clone()
                        .map(|field| crate::input::Textarea::new(&field)),
                ),
            )
        }
    }

    /// A field added to a window already on screen (a new row, a screen that
    /// opens) is laid out at its wrapped height in its first frame, so what
    /// sits below it doesn't move in the next one.
    #[gpui::test]
    fn auto_grow_textarea_has_its_wrapped_height_in_the_first_frame(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let long = "5277e49f-ad10-4d1c-9ce1-0123456789ab-5277e49f-ad10-4d1c-9ce1-0123456789ab";
        let (view, cx) = cx.add_window_view(|_, _| FirstFrameHarness(None));
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
        };
        draw(cx);
        // The field arrives in a window already on screen, as a new row does.
        let field = cx.update(|window, cx| {
            let field = cx.new(|cx| {
                crate::input::TextareaState::new(window, cx)
                    .auto_grow(1, 20)
                    .default_value(long)
            });
            view.update(cx, |view, _| view.0 = Some(field.clone()));
            field
        });
        let mut heights = Vec::new();
        for _ in 0..2 {
            draw(cx);
            heights.push(field.read_with(cx, |f, _| f.text_bounds().unwrap().size.height));
        }
        let (line, wrapped) = field.read_with(cx, |f, _| {
            (f.line_height().unwrap(), f.display_map().wrap_row_count())
        });
        assert!(wrapped > 1, "{wrapped} rows");
        assert!(
            heights[0] >= line * wrapped as f32 - px(0.01),
            "first frame {:?} for {wrapped} rows of {line:?}",
            heights[0]
        );
        assert_eq!(
            heights[0], heights[1],
            "the height moved after the first frame"
        );
    }

    #[test]
    fn line_number_column_stays_at_three_digits_then_grows_up_to_nine() {
        assert_eq!(line_number_len(1), 3);
        assert_eq!(line_number_len(9), 3);
        assert_eq!(line_number_len(10), 3);
        assert_eq!(line_number_len(999), 3);
        assert_eq!(line_number_len(1_000), 4);
        assert_eq!(line_number_len(999_999), 6);
        assert_eq!(line_number_len(9_999_999), 7);
        assert_eq!(line_number_len(10_000_000), 8);
        assert_eq!(line_number_len(999_999_999), 9);
        assert_eq!(line_number_len(1_000_000_000), 9);
    }

    #[test]
    fn displayed_line_number_stays_within_nine_digits() {
        assert_eq!(displayed_line_number(42), 42);
        assert_eq!(displayed_line_number(9_999_999), 9_999_999);
        assert_eq!(displayed_line_number(10_000_000), 10_000_000);
        assert_eq!(displayed_line_number(999_999_999), 999_999_999);
        assert_eq!(displayed_line_number(1_000_000_000), 999_999_999);
    }

    struct DecorationHarness(Entity<EditorState>, Option<Pixels>);

    struct MeasuredLineNumbers(Pixels);

    impl EditorLineNumberRenderer for MeasuredLineNumbers {
        fn measure_line_numbers(&self, _: usize, _: &TextStyle, _: &Window) -> (Pixels, Pixels) {
            // Base must consume externally measured geometry without needing
            // the font or spacing configuration that produced it.
            (px(100.), self.0)
        }

        fn resolve_line_number_baseline_offset(&self, _: &TextStyle, _: &Window) -> Pixels {
            px(0.)
        }

        fn shape_line_number(
            &self,
            number: usize,
            _: bool,
            _: &TextStyle,
            window: &Window,
            _: &App,
        ) -> ShapedLine {
            let mut style = TextStyle::default();
            style.font_family = ".SystemUIFont".into();
            let label: SharedString = number.to_string().into();
            window.text_system().shape_line(
                label.clone(),
                px(32.),
                &[style.to_run(label.len())],
                None,
            )
        }
    }

    #[test]
    fn fit_content_height_ignores_sub_device_pixel_excess() {
        // 5/3: a 20px row in a box taffy snapped to 33 device px (19.8px).
        assert_eq!(fit_content_height(px(20.), px(19.8), 5. / 3.), px(19.8));
        // 1.2: f32 layout gives 59.999996px for three 20px rows.
        assert_eq!(
            fit_content_height(px(60.), px(59.999996), 1.2),
            px(59.999996)
        );
        // A full device pixel more is real overflow.
        assert_eq!(fit_content_height(px(21.), px(19.8), 5. / 3.), px(21.));
        assert_eq!(fit_content_height(px(80.), px(60.), 1.2), px(80.));
        // Short content still fills the viewport.
        assert_eq!(fit_content_height(px(10.), px(60.), 1.), px(60.));
    }

    #[test]
    fn ceil_to_device_pixel_never_shrinks() {
        assert_eq!(ceil_to_device_pixel(px(20.), 1.), px(20.));
        let h = ceil_to_device_pixel(px(20.), 5. / 3.);
        assert!(h >= px(20.), "{h:?}");
        assert_eq!((f32::from(h) * 5. / 3.).round(), 34.);
    }

    struct ScaledTextareaHarness(Entity<crate::input::TextareaState>);

    impl Render for ScaledTextareaHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                div()
                    .w(px(240.))
                    .child(crate::input::Textarea::new(&self.0)),
            )
        }
    }

    fn textarea_layout(
        cx: &mut TestAppContext,
        scale: f32,
        text: &str,
        min_rows: usize,
        max_rows: usize,
    ) -> (Pixels, Pixels, Pixels) {
        cx.update(crate::init);
        let text = text.to_string();
        let (view, cx) = cx.add_window_view(move |window, cx| {
            ScaledTextareaHarness(cx.new(|cx| {
                crate::input::TextareaState::new(window, cx)
                    .auto_grow(min_rows, max_rows)
                    .default_value(text)
            }))
        });
        cx.simulate_scale_factor_change(scale);
        let field = view.read_with(cx, |view, _| view.0.clone());
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }
        field.read_with(cx, |field, _| {
            (
                field.text_bounds().unwrap().size.height,
                field.scroll_size.height,
                field.line_height().unwrap(),
            )
        })
    }

    #[gpui::test]
    fn empty_auto_grow_textarea_fits_its_line_at_fractional_scale(cx: &mut TestAppContext) {
        let (height, scroll, line) = textarea_layout(cx, 5. / 3., "", 1, 8);
        assert!(
            height >= line && height < line * 2.,
            "{height:?} for {line:?}"
        );
        assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
    }

    #[gpui::test]
    fn multi_line_auto_grow_textarea_does_not_scroll_at_1_2(cx: &mut TestAppContext) {
        let (height, scroll, line) = textarea_layout(cx, 1.2, "a\nb\nc", 1, 8);
        assert!(
            height >= line * 3. - px(0.01) && height < line * 4.,
            "{height:?}"
        );
        assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
    }

    #[gpui::test]
    fn auto_grow_textarea_at_its_cap_does_not_scroll(cx: &mut TestAppContext) {
        let (height, scroll, _) = textarea_layout(cx, 5. / 3., "1\n2\n3", 1, 3);
        assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
    }

    #[gpui::test]
    fn auto_grow_textarea_past_its_cap_still_scrolls(cx: &mut TestAppContext) {
        let (height, scroll, line) = textarea_layout(cx, 5. / 3., "1\n2\n3\n4\n5", 1, 3);
        assert!(height < line * 4., "{height:?}");
        assert!(scroll > height, "scrollable {scroll:?} in {height:?}");
    }

    impl Render for DecorationHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(gutter_icon_in_the_atlas())
                .child(match self.1 {
                    Some(gap) => Editor::new(&self.0)
                        .with_line_number_renderer(MeasuredLineNumbers(gap))
                        .into_any_element(),
                    None => Editor::new(&self.0).into_any_element(),
                })
        }
    }

    fn decoration_editor(
        cx: &mut TestAppContext,
        text: &str,
        wrap: bool,
    ) -> (Entity<EditorState>, gpui::WindowHandle<DecorationHarness>) {
        cx.update(crate::init);
        let mut editor = None;
        let window = cx.open_window(size(px(240.), px(140.)), |window, cx| {
            let state = cx.new(|cx| {
                EditorState::new(window, cx)
                    .soft_wrap(wrap)
                    .folding(true)
                    .default_value(text)
            });
            editor = Some(state.clone());
            DecorationHarness(state, None)
        });
        (editor.unwrap(), window)
    }

    const GUTTER_ICON_PATH: &str = "icons/gutter-icon.svg";

    fn gutter_icon_color() -> Hsla {
        gpui::green()
    }

    fn gutter_icon_in_the_atlas() -> impl IntoElement {
        gpui::canvas(
            |_, _, _| {},
            |_, _, window, cx| {
                for (width, height) in (1..=128).flat_map(|side| {
                    [(side, side), (side, side + 1), (side + 1, side)]
                }) {
                    let side = |side: i32| px(side as f32 / window.scale_factor());
                    let _ = window.paint_svg(
                        Bounds::new(point(px(0.), px(0.)), size(side(width), side(height))),
                        GUTTER_ICON_PATH.into(),
                        Some(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16"/></svg>"#),
                        gpui::TransformationMatrix::default(),
                        gpui::transparent_black(),
                        cx,
                    );
                }
            },
        )
        .absolute()
    }

    fn painted_gutter_icons(window: &Window) -> Vec<Bounds<Pixels>> {
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .monochrome_sprites
            .iter()
            .filter(|sprite| sprite.color == gutter_icon_color())
            .map(|sprite| {
                Bounds::new(
                    point(
                        px(sprite.bounds.origin.x.0 / scale),
                        px(sprite.bounds.origin.y.0 / scale),
                    ),
                    size(
                        px(sprite.bounds.size.width.0 / scale),
                        px(sprite.bounds.size.height.0 / scale),
                    ),
                )
            })
            .collect()
    }

    struct Bands {
        icons: bool,
        asked: std::cell::RefCell<Vec<Range<usize>>>,
    }

    impl Bands {
        fn new(icons: bool) -> Rc<Self> {
            Rc::new(Self {
                icons,
                asked: Default::default(),
            })
        }
    }

    impl crate::input::LineDecorationProvider for Bands {
        fn line_decorations(
            &self,
            rows: Range<usize>,
            _: &App,
        ) -> Vec<crate::input::LineDecoration> {
            self.asked.borrow_mut().push(rows.clone());
            rows.map(|row| {
                crate::input::LineDecoration::new(row)
                    .with_background(gpui::red())
                    .with_gutter_icon(GUTTER_ICON_PATH, gutter_icon_color())
            })
            .collect()
        }

        fn has_gutter_icons(&self) -> bool {
            self.icons
        }
    }

    #[gpui::test]
    fn line_decorations_are_asked_for_the_visible_rows_on_every_frame(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"x\n".repeat(100), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let bands = Bands::new(false);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);

            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(bands.clone(), cx);
            });
            window.draw(cx).clear(cx);
            let visible = editor.read(cx).visible_row_range().unwrap();
            assert_eq!(visible.start, 0);
            assert!(visible.end < 100);
            assert_eq!(*bands.asked.borrow(), vec![visible]);

            editor.update(cx, |state, cx| {
                let height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -height * 40.), cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let scrolled = editor.read(cx).visible_row_range().unwrap();
            assert!(scrolled.start >= 39, "{scrolled:?}");
            assert_eq!(bands.asked.borrow().len(), 3);
            assert_eq!(bands.asked.borrow().last(), Some(&scrolled));
        });
    }

    #[gpui::test]
    fn gutter_icons_need_a_provider_that_has_them_and_the_line_numbers(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "a\nb\nc", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let icon_width = |cx: &App| {
                editor
                    .read(cx)
                    .last_layout
                    .as_ref()
                    .unwrap()
                    .gutter_icon_width
            };
            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(false), cx);
            });
            window.draw(cx).clear(cx);
            assert!(painted_gutter_icons(window).is_empty());
            assert_eq!(icon_width(cx), px(0.));

            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(true), cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(painted_gutter_icons(window).len(), 3);
            let line_height = editor.read(cx).last_layout.as_ref().unwrap().line_height;
            assert_eq!(
                icon_width(cx),
                line_height * (GUTTER_ICON_SIZE + GUTTER_ICON_GAP)
            );

            editor.update(cx, |state, cx| state.set_line_number(false, window, cx));
            window.draw(cx).clear(cx);
            assert!(
                painted_gutter_icons(window).is_empty(),
                "no gutter, no icons"
            );
            assert_eq!(icon_width(cx), px(0.));
        });
    }

    #[gpui::test]
    fn line_backgrounds_cover_the_bounds_of_their_rows(cx: &mut TestAppContext) {
        let text = format!("{}\nshort\ntop\nhidden\nend\nlast", "word ".repeat(8));
        let (editor, window) = decoration_editor(cx, &text, true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(2, 4)], cx);
                state.display_map.set_folded(2, true);
                state.create_line_decorations_collection(Bands::new(false), cx);
            });
            window.draw(cx).clear(cx);

            let (layout, bounds, input_bounds) = {
                let state = editor.read(cx);
                (
                    state.last_layout.clone().unwrap(),
                    state.last_bounds.unwrap(),
                    state.input_bounds,
                )
            };
            assert!(layout.visible_buffer_lines.starts_with(&[0, 1, 2, 4]));
            let decorations = TextElement::new(editor.clone()).layout_line_decorations(
                input_bounds.origin.x,
                &bounds,
                &layout,
                cx,
            );
            assert!(decorations.icons.is_empty(), "no provider has gutter icons");
            assert_eq!(
                decorations.backgrounds.len(),
                layout.visible_buffer_lines.len()
            );

            let state = editor.read(cx);
            for (&(top, height, _), &row) in decorations
                .backgrounds
                .iter()
                .zip(&layout.visible_buffer_lines)
            {
                let row_bounds = state.row_bounds(row).unwrap();
                assert_eq!(
                    row_bounds.origin,
                    point(input_bounds.origin.x, bounds.origin.y + top)
                );
                assert_eq!(row_bounds.size, size(input_bounds.size.width, height));
            }
            assert!(decorations.backgrounds[0].1 > layout.line_height, "wrapped");
        });
    }

    #[gpui::test]
    fn line_backgrounds_are_painted_across_their_rows(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "one\ntwo\nthree", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(false), cx);
            });
            window.draw(cx).clear(cx);

            let red = gpui::Background::from(gpui::red());
            let painted = window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == red)
                .map(|quad| quad.bounds)
                .collect::<Vec<_>>();
            let state = editor.read(cx);
            for row in 0..3 {
                let band = state.row_bounds(row).unwrap().scale(window.scale_factor());
                assert!(
                    painted.iter().any(|bounds| bounds.intersect(&band) == band),
                    "row {row}: no red background over {band:?} in {painted:?}"
                );
            }
        });
    }

    #[gpui::test]
    fn gutter_icons_have_a_column_left_of_the_line_numbers(cx: &mut TestAppContext) {
        for rem_size in [16., 24., 32.] {
            for (lines, widest) in [(150, 99), (1_200, 999)] {
                let text = format!("{}\n{}", "wide ".repeat(80), "x\n".repeat(lines));
                let (editor, window) = decoration_editor(cx, &text, false);
                let mut cx = VisualTestContext::from_window(window.into(), cx);
                cx.update(|window, cx| {
                    window.set_rem_size(px(rem_size));
                    let padding = px(6.);
                    editor.update(cx, |state, _| {
                        state.set_editor_paddings(Edges {
                            left: padding,
                            ..Default::default()
                        });
                    });
                    window.draw(cx).clear(cx);
                    let line_number_width = |cx: &App| {
                        editor
                            .read(cx)
                            .last_layout
                            .as_ref()
                            .unwrap()
                            .line_number_width
                    };
                    let plain = line_number_width(cx);

                    let collection = editor.update(cx, |state, cx| {
                        let height = state.last_layout.as_ref().unwrap().line_height;
                        state.set_scroll_offset(point(px(0.), -height * (lines - 4) as f32), cx);
                        state.create_line_decorations_collection(Bands::new(true), cx)
                    });
                    window.draw(cx).clear(cx);
                    window.draw(cx).clear(cx);
                    assert!(editor.read(cx).visible_row_range().unwrap().start > widest);

                    let slot = line_number_width(cx) - plain;
                    let input_bounds = editor.read(cx).input_bounds;
                    let state = editor.read(cx);
                    let layout = state.last_layout.as_ref().unwrap();
                    let row_centers = layout
                        .visible_buffer_lines
                        .iter()
                        .map(|&row| {
                            state.row_bounds(row).unwrap().top() + layout.line_height.half()
                        })
                        .collect::<Vec<_>>();
                    let icon_size = layout.line_height * GUTTER_ICON_SIZE;
                    let icons_x = |window: &Window| {
                        let icons = painted_gutter_icons(window);
                        assert!(!icons.is_empty());
                        for icon in &icons {
                            assert!(
                                icon.left() >= input_bounds.left() - padding - px(1.)
                                    && icon.right() <= input_bounds.left() + slot + px(1.),
                                "{icon:?} is not in the column left of {lines} line numbers"
                            );
                            assert!(
                                (icon.size.width - icon_size).abs() <= px(1.)
                                    && icon.size.width == icon.size.height,
                                "{icon:?} is not a square of {icon_size:?} at rem {rem_size}"
                            );
                            assert!(
                                row_centers
                                    .iter()
                                    .any(|&center| (icon.center().y - center).abs() <= px(1.)),
                                "{icon:?} is not centered on a row at rem {rem_size}"
                            );
                        }
                        icons.iter().map(|icon| icon.left()).collect::<Vec<_>>()
                    };
                    let unscrolled = icons_x(window);

                    editor.update(cx, |state, cx| {
                        let offset = state.scroll_handle.offset();
                        state.set_scroll_offset(point(px(-200.), offset.y), cx);
                    });
                    window.draw(cx).clear(cx);
                    window.draw(cx).clear(cx);
                    assert!(editor.read(cx).scroll_handle.offset().x < px(0.));
                    assert_eq!(icons_x(window), unscrolled);

                    collection.clear(cx);
                    window.draw(cx).clear(cx);
                    assert_eq!(line_number_width(cx), plain);
                });
            }
        }
    }

    #[gpui::test]
    fn gutter_icons_keep_to_the_outer_edge_of_a_right_gutter(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"x\n".repeat(20), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_gutter_side(Side::Right, cx);
                state.create_line_decorations_collection(Bands::new(true), cx);
            });
            window.draw(cx).clear(cx);

            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let input_bounds = state.input_bounds;
            let slot = layout.gutter_icon_width;
            assert!(slot > px(0.));
            let (numbers_x, _) = gutter_column(layout, true, GutterColumn::LineNumbers);
            assert_eq!(
                numbers_x,
                layout.gutter_origin_x + LINE_NUMBER_RIGHT_MARGIN + FOLD_ICON_HITBOX_WIDTH
            );
            let icons = painted_gutter_icons(window);
            assert!(!icons.is_empty());
            for icon in &icons {
                assert!(
                    icon.left() >= input_bounds.right() - slot - px(1.),
                    "{icon:?} is not in the column right of the line numbers"
                );
                assert!(
                    (icon.right() - input_bounds.right()).abs() <= px(1.),
                    "{icon:?} is not at the outer edge"
                );
            }

            editor.update(cx, |state, cx| state.set_gutter_side(Side::Left, cx));
            window.draw(cx).clear(cx);
            let layout = editor.read(cx).last_layout.clone().unwrap();
            let (numbers_x, _) = gutter_column(&layout, true, GutterColumn::LineNumbers);
            assert!((numbers_x - layout.gutter_icon_width).abs() < px(0.01));
        });
    }

    #[gpui::test]
    fn rows_below_a_multiline_inline_completion_are_bounded_where_painted(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "one\ntwo\nthree\nfour", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(false), cx);
                state.set_cursor_position(lsp_types::Position::new(0, 3), window, cx);
            });
            window.draw(cx).clear(cx);
            let before: Vec<_> = (0..4)
                .map(|row| editor.read(cx).row_bounds(row).unwrap())
                .collect();
            let version = editor.read(cx).display_map().version();

            editor.update(cx, |state, cx| {
                state.extras.inline_completion.item = Some(lsp_types::InlineCompletionItem {
                    insert_text: "\nghost\nghost".into(),
                    filter_text: None,
                    range: None,
                    command: None,
                    insert_text_format: None,
                });
                cx.notify();
            });
            window.draw(cx).clear(cx);

            let (layout, bounds, input_bounds) = {
                let state = editor.read(cx);
                let map = state.display_map();
                assert_eq!(map.version(), version);
                assert_eq!(map.display_row_count(), 4);
                assert_eq!(map.buffer_line_to_display_row_range(2), Some(2..3));
                (
                    state.last_layout.clone().unwrap(),
                    state.last_bounds.unwrap(),
                    state.input_bounds,
                )
            };
            let ghost = layout.line_height * 2.;
            assert_eq!(editor.read(cx).row_bounds(0), Some(before[0]));
            for row in 1..4 {
                let bounds = editor.read(cx).row_bounds(row).unwrap();
                assert_eq!(bounds.origin.y, before[row].origin.y + ghost, "row {row}");
                assert_eq!(bounds.size, before[row].size);
            }

            let decorations = TextElement::new(editor.clone()).layout_line_decorations(
                input_bounds.origin.x,
                &bounds,
                &layout,
                cx,
            );
            for (&(top, height, _), row) in decorations.backgrounds.iter().zip(0..4) {
                let row_bounds = editor.read(cx).row_bounds(row).unwrap();
                assert_eq!(row_bounds.origin.y, bounds.origin.y + top);
                assert_eq!(row_bounds.size.height, height);
            }
        });
    }

    #[gpui::test]
    fn the_text_is_clipped_to_its_side_of_the_gutter(cx: &mut TestAppContext) {
        let text = format!("{}\n", "word ".repeat(40)).repeat(3);
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_decorations_collection(
                    vec![TextDecoration::new(
                        0..text.len(),
                        HighlightStyle {
                            background_color: Some(gpui::red()),
                            underline: Some(UnderlineStyle {
                                color: Some(gpui::red()),
                                thickness: px(1.),
                                wavy: false,
                            }),
                            ..Default::default()
                        },
                    )],
                    cx,
                );
            });

            for (line_number, side, placement) in [
                (true, Side::Left, ScrollbarPlacement::BottomRight),
                (true, Side::Right, ScrollbarPlacement::BottomRight),
                (true, Side::Left, ScrollbarPlacement::BottomLeft),
                (true, Side::Right, ScrollbarPlacement::BottomLeft),
                (false, Side::Left, ScrollbarPlacement::BottomRight),
                (false, Side::Right, ScrollbarPlacement::BottomRight),
            ] {
                editor.update(cx, |state, cx| {
                    state.set_line_number(line_number, window, cx);
                    state.set_gutter_side(side, cx);
                    state.set_scrollbar_placement(placement, cx);
                    state.set_scroll_offset(point(px(-100.), px(0.)), cx);
                });
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let gutter = editor_gutter_bounds(
                    state.input_bounds,
                    layout.line_number_width,
                    px(0.),
                    state.editor_paddings,
                    side,
                )
                .scale(window.scale_factor());

                let red = gpui::Background::from(gpui::red());
                let backgrounds = window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| quad.background == red)
                    .map(|quad| (quad.bounds, quad.content_mask.bounds))
                    .collect::<Vec<_>>();
                let underlines = window
                    .painted_underlines()
                    .into_iter()
                    .filter(|underline| underline.color == gpui::red())
                    .map(|underline| (underline.bounds, underline.content_mask.bounds))
                    .collect::<Vec<_>>();
                for painted in [backgrounds, underlines] {
                    assert!(
                        painted.iter().any(|(bounds, _)| bounds.intersects(&gutter)),
                        "{side:?} gutter, line numbers {line_number}, {placement:?}: the text runs under the gutter"
                    );
                    for (bounds, mask) in painted {
                        let shown = bounds.intersect(&mask).intersect(&gutter);
                        assert!(
                            shown.size.width < gpui::ScaledPixels::from(1.),
                            "{side:?} gutter, line numbers {line_number}, {placement:?}: {bounds:?} under {mask:?} shows through the gutter {gutter:?}"
                        );
                    }
                }
            }
        });
    }

    #[gpui::test]
    fn a_gutter_on_the_right_leaves_the_text_at_the_left_edge(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"word ".repeat(40), true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let left = editor.read(cx).last_layout.clone().unwrap();
            editor.update(cx, |state, cx| state.set_gutter_side(Side::Right, cx));
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let right = state.last_layout.clone().unwrap();
            let width = state.input_bounds.size.width;

            assert!(left.line_number_width > px(0.));
            assert_eq!(right.line_number_width, left.line_number_width);
            assert_eq!(left.text_origin_x, left.line_number_width);
            assert_eq!(left.gutter_origin_x, px(0.));
            assert_eq!(right.text_origin_x, px(0.));
            assert_eq!(right.gutter_origin_x, width - right.line_number_width);
            assert!(right.wrap_width.is_some());
            assert_eq!(right.wrap_width, left.wrap_width);
            assert!(right.lines[0].wrapped_lines.len() > 1);
            assert_eq!(
                right.lines[0].wrapped_lines.len(),
                left.lines[0].wrapped_lines.len()
            );
        });
    }

    const GUTTER_ORDERS: [[GutterColumn; 4]; 6] = {
        use GutterColumn::*;
        [
            [FoldIcons, LineNumbers, Icons, Decorations],
            [FoldIcons, Icons, LineNumbers, Decorations],
            [LineNumbers, FoldIcons, Icons, Decorations],
            [LineNumbers, Icons, FoldIcons, Decorations],
            [Icons, FoldIcons, LineNumbers, Decorations],
            [Icons, LineNumbers, FoldIcons, Decorations],
        ]
    };

    fn inset_from_text(
        order: &[GutterColumn],
        column: GutterColumn,
        width: impl Fn(GutterColumn) -> Pixels,
    ) -> Pixels {
        order
            .iter()
            .take_while(|&&other| other != column)
            .fold(LINE_NUMBER_RIGHT_MARGIN, |inset, &other| {
                inset + width(other)
            })
    }

    #[test]
    fn a_gutter_order_lists_every_column_once() {
        use GutterColumn::*;
        assert_eq!(
            GutterColumn::order([]),
            [FoldIcons, LineNumbers, Icons, Decorations]
        );
        assert_eq!(
            GutterColumn::order([Icons]),
            [Icons, FoldIcons, LineNumbers, Decorations]
        );
        assert_eq!(
            GutterColumn::order([LineNumbers, LineNumbers, Icons, LineNumbers]),
            [LineNumbers, Icons, FoldIcons, Decorations]
        );
        assert_eq!(
            GutterColumn::order([Decorations, FoldIcons]),
            [Decorations, FoldIcons, LineNumbers, Icons]
        );
        for order in GUTTER_ORDERS {
            assert_eq!(GutterColumn::order(order), order);
        }
    }

    #[gpui::test]
    fn the_gutter_decoration_strip_is_a_gutter_column(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "one\ntwo\nthree", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let _strip = editor.update(cx, |state, cx| {
                state.create_gutter_decorations_collection(vec![GutterDecoration::new(0..3)], cx)
            });
            let strip = px(3.);
            for side in [Side::Left, Side::Right] {
                for (order, outermost) in [(vec![], true), (vec![GutterColumn::Decorations], false)]
                {
                    editor.update(cx, |state, cx| {
                        state.set_gutter_side(side, cx);
                        state.set_gutter_order(order, cx);
                    });
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    let layout = state.last_layout.as_ref().unwrap();
                    assert_eq!(
                        layout.gutter_decorations_width,
                        strip + GUTTER_DECORATION_GAP
                    );
                    let x = gutter_decorations_x(layout, true, strip);
                    let gutter =
                        layout.gutter_origin_x..layout.gutter_origin_x + layout.line_number_width;
                    let from_text = if side.is_left() {
                        gutter.end - (x + strip)
                    } else {
                        x - gutter.start
                    };
                    if outermost {
                        assert_eq!(from_text, layout.line_number_width - strip, "{side:?}");
                    } else {
                        assert_eq!(from_text, LINE_NUMBER_RIGHT_MARGIN, "{side:?}");
                    }
                }
            }
        });
    }

    fn record_fold_icons(
        editor: &Entity<EditorState>,
        cx: &mut App,
    ) -> Rc<std::cell::RefCell<Vec<Bounds<Pixels>>>> {
        let icons = Rc::new(std::cell::RefCell::new(Vec::new()));
        let record = icons.clone();
        editor.update(cx, |state, _| {
            let mut style = state.editor_style.clone();
            style.fold_icon_renderer = Some(Rc::new(move |_, _| {
                let record = record.clone();
                gpui::canvas(
                    move |bounds, _, _| record.borrow_mut().push(bounds),
                    |_, _, _, _| {},
                )
                .size_full()
                .into_any_element()
            }));
            state.set_editor_style(style);
        });
        icons
    }

    #[gpui::test]
    fn a_right_gutter_is_mirrored(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "a\n  b\nc\n".repeat(40).as_str(), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let icons = record_fold_icons(&editor, cx);
            let paddings = Edges {
                top: px(2.),
                right: px(7.),
                bottom: px(5.),
                left: px(7.),
            };
            editor.update(cx, |state, cx| {
                state.set_editor_paddings(paddings);
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 1)], cx);
                state.create_line_decorations_collection(Bands::new(true), cx);
            });

            let measure = |side: Side,
                           order: [GutterColumn; 4],
                           folding: bool,
                           window: &mut Window,
                           cx: &mut App| {
                editor.update(cx, |state, cx| {
                    state.set_gutter_side(side, cx);
                    state.set_gutter_order(order, cx);
                    state.set_folding(folding, window, cx);
                    state.set_selected_range(0..0, cx);
                });
                icons.borrow_mut().clear();
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.clone().unwrap();
                let input_bounds = state.input_bounds;
                let from_outer = |x: Pixels, width: Pixels| {
                    if side.is_left() {
                        x - (input_bounds.left() - paddings.left)
                    } else {
                        input_bounds.right() + paddings.right - (x + width)
                    }
                };
                let at = |x: Pixels, width: Pixels| from_outer(input_bounds.left() + x, width);

                let gutter = editor_gutter_bounds(
                    input_bounds,
                    layout.line_number_width,
                    px(0.),
                    paddings,
                    side,
                );
                let (numbers_x, numbers_width) =
                    gutter_column(&layout, folding, GutterColumn::LineNumbers);
                let (fold_x, _) = gutter_column(&layout, folding, GutterColumn::FoldIcons);
                assert!(layout.gutter_icon_width > px(0.));
                let gutter_icon = *painted_gutter_icons(window)
                    .first()
                    .expect("a gutter icon is painted");
                let gutter_icon = from_outer(gutter_icon.left(), gutter_icon.size.width);
                let mut spans = vec![
                    layout.gutter_icon_width,
                    from_outer(gutter.left(), gutter.size.width),
                    gutter.size.width,
                    at(numbers_x, numbers_width),
                    numbers_width,
                ];
                for width in [px(5.5), px(11.), numbers_width] {
                    spans.push(at(line_number_x(&layout, folding, width), width));
                }
                if folding {
                    spans.push(at(fold_x, FOLD_ICON_HITBOX_WIDTH));
                    let icon = *icons.borrow().first().expect("a fold icon is laid out");
                    spans.push(from_outer(icon.left(), icon.size.width));
                }
                let text_gap = if side.is_left() {
                    layout.text_origin_x - (layout.gutter_origin_x + layout.line_number_width)
                } else {
                    layout.gutter_origin_x - (layout.text_origin_x + layout.text_width)
                };
                (spans, gutter_icon, text_gap, layout.text_width)
            };

            for (order, folding) in GUTTER_ORDERS
                .into_iter()
                .flat_map(|order| [(order, true), (order, false)])
            {
                let (left, left_icon, left_gap, left_width) =
                    measure(Side::Left, order, folding, window, cx);
                let (right, right_icon, right_gap, right_width) =
                    measure(Side::Right, order, folding, window, cx);
                assert!(
                    (left_icon - right_icon).abs() <= px(1.),
                    "{order:?} with folding {folding}: the gutter icon is {left_icon:?} from the edge on the left, {right_icon:?} on the right"
                );
                assert_eq!(left.len(), right.len());
                for (ix, (left, right)) in left.iter().zip(&right).enumerate() {
                    assert!(
                        (*left - *right).abs() < px(0.01),
                        "span {ix}, {order:?} with folding {folding}: {left:?} on the left, {right:?} on the right"
                    );
                }
                assert_eq!(left_gap, px(0.));
                assert_eq!(right_gap, px(0.));
                assert_eq!(left_width, right_width);
            }
        });
    }

    #[gpui::test]
    fn the_gutter_order_counts_from_the_text(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "a\n  b\nc", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let icons = record_fold_icons(&editor, cx);
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 1)], cx);
                state.create_line_decorations_collection(Bands::new(true), cx);
            });
            for side in [Side::Left, Side::Right] {
                for order in GUTTER_ORDERS {
                    editor.update(cx, |state, cx| {
                        state.set_gutter_side(side, cx);
                        state.set_gutter_order(order, cx);
                        state.set_selected_range(0..0, cx);
                    });
                    icons.borrow_mut().clear();
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    let layout = state.last_layout.clone().unwrap();
                    let input_bounds = state.input_bounds;
                    let from_text = |x: Pixels, width: Pixels| {
                        if side.is_left() {
                            input_bounds.left() + layout.text_origin_x - (x + width)
                        } else {
                            x - (input_bounds.left() + layout.text_origin_x + layout.text_width)
                        }
                    };
                    let numbers_width = line_number_column_width(&layout, true);
                    let digit = numbers_width / 3.;
                    let number = from_text(
                        input_bounds.left() + line_number_x(&layout, true, digit),
                        digit,
                    );
                    let icon = *icons.borrow().first().expect("a fold icon is laid out");
                    let icon = from_text(icon.left(), icon.size.width);
                    let icon_inset = (FOLD_ICON_HITBOX_WIDTH - FOLD_ICON_WIDTH).half();

                    let gutter_icon = *painted_gutter_icons(window)
                        .first()
                        .expect("a gutter icon is painted");
                    let gutter_icon_width = gutter_icon.size.width;
                    let gutter_icon = from_text(gutter_icon.left(), gutter_icon_width);
                    let slot = layout.gutter_icon_width;
                    assert!(slot > gutter_icon_width);

                    let width = |column| match column {
                        GutterColumn::FoldIcons => FOLD_ICON_HITBOX_WIDTH,
                        GutterColumn::LineNumbers => numbers_width,
                        GutterColumn::Icons => slot,
                        GutterColumn::Decorations => px(0.),
                    };
                    let number_from_text =
                        inset_from_text(&order, GutterColumn::LineNumbers, width);
                    let icon_from_text =
                        inset_from_text(&order, GutterColumn::FoldIcons, width) + icon_inset;
                    let numbers_inside =
                        number_from_text < inset_from_text(&order, GutterColumn::Icons, width);
                    let gutter_icon_from_text = inset_from_text(&order, GutterColumn::Icons, width)
                        + if numbers_inside {
                            slot - gutter_icon_width
                        } else {
                            px(0.)
                        };
                    assert!(
                        (gutter_icon - gutter_icon_from_text).abs() <= px(1.),
                        "{side:?} gutter, {order:?}: the gutter icon is {gutter_icon:?} from the text"
                    );
                    assert!(
                        (number - number_from_text).abs() < px(0.01),
                        "{side:?} gutter, {order:?}: the line number is {number:?} from the text"
                    );
                    assert!(
                        (icon - icon_from_text).abs() <= px(0.5),
                        "{side:?} gutter, {order:?}: the fold icon is {icon:?} from the text"
                    );
                }
            }
        });
    }

    #[gpui::test]
    fn a_click_lands_on_the_fold_icon_or_the_line_number_in_every_gutter(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "abc\n  b\nc", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|_, cx| {
            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(true), cx);
            });
        });
        for side in [Side::Left, Side::Right] {
            for order in GUTTER_ORDERS {
                let (on_number, on_icon) = cx.update(|window, cx| {
                    editor.update(cx, |state, cx| {
                        state.display_map.clear_folds();
                        state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 1)], cx);
                        state.set_gutter_side(side, cx);
                        state.set_gutter_order(order, cx);
                        state.set_selected_range(2..2, cx);
                    });
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    let layout = state.last_layout.as_ref().unwrap();
                    let input_bounds = state.input_bounds;
                    let numbers_width = line_number_column_width(layout, true);
                    assert!(layout.gutter_icon_width > px(0.));
                    let width = |column| match column {
                        GutterColumn::FoldIcons => FOLD_ICON_HITBOX_WIDTH,
                        GutterColumn::LineNumbers => numbers_width,
                        GutterColumn::Icons => layout.gutter_icon_width,
                        GutterColumn::Decorations => layout.gutter_decorations_width,
                    };
                    let numbers_inset = inset_from_text(&order, GutterColumn::LineNumbers, width);
                    let fold_inset = inset_from_text(&order, GutterColumn::FoldIcons, width);
                    let center = |inset: Pixels, width: Pixels| {
                        let inset = inset + width.half();
                        if side.is_left() {
                            input_bounds.left() + layout.text_origin_x - inset
                        } else {
                            input_bounds.left() + layout.text_origin_x + layout.text_width + inset
                        }
                    };
                    let y = input_bounds.top() + layout.line_height.half();
                    (
                        point(center(numbers_inset, numbers_width), y),
                        point(center(fold_inset, FOLD_ICON_HITBOX_WIDTH), y),
                    )
                });

                cx.simulate_click(on_number, gpui::Modifiers::default());
                editor.read_with(&cx, |state, _| {
                    let at = if side.is_left() { 0 } else { 3 };
                    assert_eq!(state.selected_range(), at..at, "{side:?} gutter, {order:?}");
                    assert!(
                        !state.display_map.is_folded_at(0),
                        "{side:?} gutter, {order:?}"
                    );
                });

                cx.update(|window, cx| window.draw(cx).clear(cx));
                cx.simulate_click(on_icon, gpui::Modifiers::default());
                editor.read_with(&cx, |state, _| {
                    assert!(
                        state.display_map.is_folded_at(0),
                        "{side:?} gutter, {order:?}"
                    );
                });
            }
        }
    }

    #[gpui::test]
    fn horizontal_scrollbar_does_not_claim_clicks_in_the_right_gutter(cx: &mut TestAppContext) {
        let text = format!("{}\n", "long line ".repeat(30)).repeat(40);
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let click = cx.update(|window, cx| {
            Theme::global_mut(cx).scrollbar =
                ScrollbarTheme::new().with_mode(ScrollbarMode::Always);
            editor.update(cx, |state, cx| {
                state.set_gutter_side(Side::Right, cx);
                state.set_scrollbar_placement(ScrollbarPlacement::BottomLeft, cx);
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let (numbers_x, numbers_width) = gutter_column(layout, true, GutterColumn::LineNumbers);
            point(
                state.input_bounds.left() + numbers_x + numbers_width.half(),
                state.input_bounds.bottom() - px(2.),
            )
        });
        cx.simulate_click(click, gpui::Modifiers::default());
        editor.read_with(&cx, |state, _| {
            assert_ne!(
                state.selected_range(),
                0..0,
                "the click must reach the editor"
            );
        });
    }

    #[gpui::test]
    fn a_scrollbar_beside_the_gutter_stays_at_the_outer_edge(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"x\n".repeat(50), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let paddings = Edges {
                top: px(2.),
                right: px(3.),
                bottom: px(5.),
                left: px(7.),
            };
            editor.update(cx, |state, _| state.set_editor_paddings(paddings));
            for (gutter, scrollbar) in [
                (Side::Left, ScrollbarPlacement::BottomLeft),
                (Side::Right, ScrollbarPlacement::BottomLeft),
                (Side::Right, ScrollbarPlacement::BottomRight),
            ] {
                editor.update(cx, |state, cx| {
                    state.set_gutter_side(gutter, cx);
                    state.set_scrollbar_placement(scrollbar, cx);
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let input_bounds = state.input_bounds;
                let viewport = state.editor_scrollbar_snapshot.get().unwrap().layout.bounds;
                assert_eq!(
                    viewport.right(),
                    input_bounds.right() + paddings.right,
                    "{gutter:?} gutter, {scrollbar:?} scrollbar"
                );
                let left = if scrollbar.is_left() {
                    input_bounds.left() - paddings.left
                } else {
                    input_bounds.left()
                };
                assert_eq!(
                    viewport.left(),
                    left,
                    "{gutter:?} gutter, {scrollbar:?} scrollbar"
                );
            }
        });
    }

    #[gpui::test]
    fn the_text_keeps_clear_of_a_scrollbar_on_the_left(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"word ".repeat(40), true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_editor_paddings(Edges {
                    top: px(4.),
                    right: px(10.),
                    bottom: px(4.),
                    left: px(6.),
                });
                state.set_gutter_side(Side::Right, cx);
                state.set_scrollbar_placement(ScrollbarPlacement::BottomLeft, cx);
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let input_bounds = state.input_bounds;
            let scrollbar = state.editor_scrollbar_snapshot.get().unwrap().layout.bounds;

            assert!(
                input_bounds.left() + layout.text_origin_x >= scrollbar.left() + Scrollbar::width(),
                "the text starts under the scrollbar"
            );
            assert_eq!(
                layout.gutter_origin_x,
                input_bounds.size.width - layout.line_number_width
            );
            assert_eq!(
                layout.text_origin_x + layout.text_width,
                layout.gutter_origin_x
            );
            assert_eq!(layout.wrap_width, Some(layout.text_width - RIGHT_MARGIN));
        });
    }

    #[gpui::test]
    fn the_text_keeps_clear_of_the_whole_track_of_a_scrollbar_on_the_left(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"word\n".repeat(40), true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        for track_width in [None, Some(px(24.))] {
            let in_text = cx.update(|window, cx| {
                Theme::global_mut(cx).scrollbar = ScrollbarTheme::new()
                    .with_mode(ScrollbarMode::Always)
                    .with_styles(
                        ScrollbarStyles::default().when_some(track_width, |styles, width| {
                            styles.track(|track| track.width(width))
                        }),
                    );
                editor.update(cx, |state, cx| {
                    state.set_gutter_side(Side::Right, cx);
                    state.set_scrollbar_placement(ScrollbarPlacement::BottomLeft, cx);
                    state.set_selected_range(4..4, cx);
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let input_bounds = state.input_bounds;
                let scrollbar = state.editor_scrollbar_snapshot.get().unwrap().layout.bounds;

                assert_eq!(scrollbar.left(), input_bounds.left());
                assert!(
                    layout.text_origin_x >= track_width.unwrap_or(Scrollbar::width()),
                    "{track_width:?} track: the text starts under the scrollbar"
                );
                input_bounds.origin + point(layout.text_origin_x + px(1.), layout.line_height * 0.5)
            });

            cx.simulate_click(in_text, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| {
                assert_eq!(state.selected_range(), 0..0, "{track_width:?} track");
            });
        }
    }

    #[gpui::test]
    fn a_click_lands_in_the_text_beside_a_gutter_on_either_side(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "abcdef\nab", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        for (side, gutter_click) in [(Side::Left, 7), (Side::Right, 9)] {
            let (in_text, in_gutter) = cx.update(|window, cx| {
                editor.update(cx, |state, cx| {
                    state.set_gutter_side(side, cx);
                    state.set_selected_range(0..0, cx);
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let input_bounds = state.input_bounds;
                let x = layout.lines[0]
                    .position_for_index(3, layout, false)
                    .unwrap()
                    .x;
                (
                    input_bounds.origin + point(layout.text_origin_x + x, layout.line_height * 0.5),
                    input_bounds.origin
                        + point(
                            layout.gutter_origin_x + layout.line_number_width.half(),
                            layout.line_height * 1.5,
                        ),
                )
            });

            cx.simulate_click(in_text, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| {
                assert_eq!(state.selected_range(), 3..3, "{side:?} gutter");
            });

            cx.simulate_click(in_gutter, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| {
                assert_eq!(
                    state.selected_range(),
                    gutter_click..gutter_click,
                    "{side:?} gutter"
                );
            });
        }
    }

    #[gpui::test]
    fn the_caret_and_the_ime_bounds_follow_the_text_beside_a_right_gutter(cx: &mut TestAppContext) {
        let text = "wide ".repeat(80);
        let (editor, window) = decoration_editor(cx, &format!("abcdef\n{text}"), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_gutter_side(Side::Right, cx);
                state.focus(window, cx);
                state.set_selected_range(3..3, cx);
            });
            window.draw(cx).clear(cx);
            let (layout, bounds, input_bounds) = {
                let state = editor.read(cx);
                (
                    state.last_layout.clone().unwrap(),
                    state.last_bounds.unwrap(),
                    state.input_bounds,
                )
            };
            let x = layout.lines[0]
                .position_for_index(3, &layout, false)
                .unwrap()
                .x;
            assert_eq!(
                layout.cursor_bounds.unwrap().left(),
                input_bounds.left() + x
            );
            let ime = editor
                .update(cx, |state, cx| {
                    state.bounds_for_range(3..4, bounds, window, cx)
                })
                .unwrap();
            assert_eq!(ime.left(), input_bounds.left() + x);
            let range = editor.read(cx).range_to_bounds(&(3..4)).unwrap();
            assert_eq!(range.left(), input_bounds.left() + x);

            editor.update(cx, |state, cx| {
                let end = state.text.len();
                state.set_selected_range(end..end, cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let caret = layout.cursor_bounds.unwrap();
            assert!(state.scroll_handle.offset().x < px(0.));
            assert!(caret.right() <= input_bounds.left() + layout.gutter_origin_x);
            assert!(
                caret.left() > input_bounds.left() + layout.gutter_origin_x - RIGHT_MARGIN * 2.
            );
        });
    }

    #[gpui::test]
    fn a_tab_indicator_is_clipped_to_its_tab(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut editor = None;
        let window = cx.open_window(size(px(240.), px(140.)), |window, cx| {
            let state = cx.new(|cx| {
                EditorState::new(window, cx)
                    .show_whitespaces(true)
                    .tab_size(crate::input::TabSize {
                        tab_size: 2,
                        hard_tabs: true,
                    })
                    .default_value("a\tb\nname\tvalue")
            });
            editor = Some(state.clone());
            DecorationHarness(state, None)
        });
        let editor = editor.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            for (line, tab_ix) in [(0, 1), (1, 4)] {
                let line_layout = &layout.lines[line];
                let wrapped = &line_layout.wrapped_lines[0];
                let (_, x, width) = line_layout
                    .whitespace_chars
                    .iter()
                    .copied()
                    .find(|(_, _, width)| width.is_some())
                    .expect("the tab is marked");
                let width = width.unwrap();
                assert_eq!(x, wrapped.x_for_index(tab_ix));
                assert!(width > px(0.));
                assert_eq!(
                    x + width,
                    wrapped.x_for_index(tab_ix + 1),
                    "the indicator on line {line} ends where the next character starts"
                );
            }
        });
    }

    #[gpui::test]
    fn text_origin_offset_tracks_rendered_gutter_and_scrolling(cx: &mut TestAppContext) {
        let line = format!("{}\n", "source text ".repeat(20));
        let text = line.repeat(80);
        cx.update(crate::init);
        cx.open_window(size(px(240.), px(140.)), |window, cx| {
            let _editor = cx.new(|cx| {
                let state = EditorState::new(window, cx);
                assert_eq!(state.text_origin_offset(), None);
                state
            });
            gpui::EmptyView
        });
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_scroll_bounce(false, cx);
                state.set_editor_paddings(Edges {
                    left: px(11.),
                    ..Default::default()
                });
            });

            for font_size in [14., 18., 24.] {
                window.set_rem_size(px(font_size));
                for (numbers, folding) in
                    [(false, false), (true, false), (true, true), (false, false)]
                {
                    editor.update(cx, |state, cx| {
                        state.set_line_number(numbers, window, cx);
                        state.set_folding(folding, window, cx);
                        state.set_scroll_offset(Point::default(), cx);
                    });
                    window.draw(cx).clear(cx);
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    let offset = state.text_origin_offset().unwrap();
                    let first = state.range_to_bounds(&(0..3)).unwrap();
                    assert!(
                        (first.origin.x - state.input_bounds().left() - offset).abs() < px(0.001)
                    );
                    assert!(first.size.width > px(0.));
                    if numbers || folding {
                        assert!(offset > LINE_NUMBER_RIGHT_MARGIN);
                    } else {
                        assert_eq!(offset, LINE_NUMBER_RIGHT_MARGIN);
                    }

                    let height = state.line_height().unwrap();
                    editor.update(cx, |state, cx| {
                        state.set_scroll_offset(point(px(-25.), -height * 10.), cx);
                    });
                    window.draw(cx).clear(cx);
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    assert!(state.scroll_offset().x < px(0.));
                    assert!(state.scroll_offset().y < px(0.));
                    assert_eq!(state.text_origin_offset(), Some(offset));
                    let row = state.visible_row_range().unwrap().start;
                    assert!(row > 0);
                    let start = row * line.len();
                    let visible = state.range_to_bounds(&(start..start + 3)).unwrap();
                    // Screen coordinates use f32; allow only subpixel roundoff.
                    assert!(
                        (visible.origin.x
                            - (state.input_bounds().left() + offset + state.scroll_offset().x))
                            .abs()
                            < px(0.001)
                    );
                    // Subtracting scrolled f32 coordinates can round differently.
                    assert!((visible.size.width - first.size.width).abs() < px(0.001));
                }
            }

            let without = editor.read(cx).text_origin_offset().unwrap();
            let collection = editor.update(cx, |state, cx| {
                state.create_gutter_decorations_collection(Vec::new(), cx)
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let with = state.text_origin_offset().unwrap();
            assert!(
                with > without,
                "decoration lanes contribute to the text origin"
            );
            let row = state.visible_row_range().unwrap().start;
            let start = row * line.len();
            assert!(
                (state.range_to_bounds(&(start..start + 3)).unwrap().origin.x
                    - (state.input_bounds().left() + with + state.scroll_offset().x))
                    .abs()
                    < px(0.001)
            );
            collection.dispose(cx);
            window.draw(cx).clear(cx);
            assert_eq!(editor.read(cx).text_origin_offset(), Some(without));
        });
    }

    /// A list as tall as the window, whose second item is an input that
    /// starts 180 px down, so its bottom is cut off by the window's edge.
    struct RevealHarness {
        input: Entity<crate::input::InputState>,
        list: ListState,
        show_input: bool,
    }

    impl Render for RevealHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let input = self.input.clone();
            let show_input = self.show_input;
            list(self.list.clone(), move |ix, _, _| {
                if ix == 0 {
                    div().h(px(180.)).into_any_element()
                } else {
                    div()
                        .when(show_input, |this| this.child(input.clone()))
                        .into_any_element()
                }
            })
            .size_full()
        }
    }

    #[gpui::test]
    fn focused_input_asks_its_scroll_container_to_reveal_it(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let list_state = ListState::new(2, ListAlignment::Top, px(0.));
        let mut input = None;
        let window = cx.open_window(size(px(240.), px(200.)), |window, cx| {
            let state = cx.new(|cx| crate::input::InputState::new(window, cx));
            input = Some(state.clone());
            RevealHarness {
                input: state,
                list: list_state.clone(),
                show_input: true,
            }
        });
        let input = input.unwrap();
        let view = window.root(cx).unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
        };
        let revealed = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let bounds = input.read(cx).input_bounds();
                bounds.top() >= px(0.) && bounds.bottom() <= window.viewport_size().height
            })
        };
        let at_top = || {
            list_state.logical_scroll_top().item_ix == 0
                && list_state.logical_scroll_top().offset_in_item == px(0.)
        };

        draw(&mut cx);
        assert!(at_top());
        assert!(!revealed(&mut cx));

        // Gaining focus reveals the input.
        cx.update(|window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
        draw(&mut cx);
        draw(&mut cx);
        assert!(!at_top());
        assert!(revealed(&mut cx));

        // Scrolling away while focused is left alone.
        list_state.scroll_to(ListOffset::default());
        draw(&mut cx);
        draw(&mut cx);
        assert!(at_top());

        // A temporarily unmounted input does not prepaint while unfocused.
        // Its blur event must still reset the reveal cache before remounting.
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.show_input = false;
                window.blur(cx);
                cx.notify();
            });
        });
        draw(&mut cx);
        input.read_with(&cx, |state, _| assert!(state.revealed_viewport.is_none()));
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.show_input = true;
                input.update(cx, |state, cx| state.focus(window, cx));
                cx.notify();
            });
        });
        draw(&mut cx);
        draw(&mut cx);
        assert!(!at_top());
        assert!(revealed(&mut cx));

        list_state.scroll_to(ListOffset::default());
        draw(&mut cx);
        draw(&mut cx);
        assert!(at_top());

        // A smaller visible area (an on-screen keyboard) reveals it again.
        cx.simulate_resize(size(px(240.), px(195.)));
        draw(&mut cx);
        draw(&mut cx);
        assert!(!at_top());
        assert!(revealed(&mut cx));
    }

    struct TextareaHarness(Entity<crate::input::TextareaState>);

    #[gpui::test]
    fn scroll_bounce_keeps_the_scrollbar_viewport_fixed(cx: &mut TestAppContext) {
        let text = (0..60)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let viewport = editor
                .read(cx)
                .editor_scrollbar_snapshot
                .get()
                .unwrap()
                .layout
                .bounds;
            let text_origin = editor.read(cx).last_bounds.unwrap().origin;
            editor.update(cx, |state, cx| {
                state.set_scroll_bounce(true, cx);
                state.on_scroll_wheel(
                    &gpui::ScrollEvent {
                        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(60.))),
                        touch_phase: gpui::TouchPhase::Started,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let stretch = state.overscroll.offset();
            assert!(stretch > 0.);
            assert_eq!(
                state.editor_scrollbar_snapshot.get().unwrap().layout.bounds,
                viewport
            );
            assert_eq!(
                state.last_bounds.unwrap().origin.y,
                text_origin.y + px(stretch)
            );
        });
    }

    /// A scrollbar supplied through `set_scrollbar_renderer` gets the editor's own
    /// scroll range through the standard ScrollbarHandle contract, so a
    /// scrollbar can drag to the same end as wheel scrolling.
    #[gpui::test]
    fn scrollbar_renderer_receives_the_editors_scroll_range(cx: &mut TestAppContext) {
        use crate::ScrollbarHandle as _;

        let text = (0..60)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (editor, window) = decoration_editor(cx, &text, true);
        let presented = std::rc::Rc::new(std::cell::RefCell::new(None));
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_scroll_bounce(false, cx);
                state.set_editor_paddings(Edges {
                    top: px(10.),
                    bottom: px(10.),
                    ..Default::default()
                });
                let presented = presented.clone();
                state.set_scrollbar_renderer(Some(std::rc::Rc::new(move |context, _, _| {
                    *presented.borrow_mut() = Some(context.clone());
                    Scrollbar::vertical(&context)
                        .mode(crate::ScrollbarMode::Always)
                        .into_any_element()
                })));
            });
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                state.on_scroll_wheel(
                    &gpui::ScrollEvent {
                        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-10_000.))),
                        touch_phase: gpui::TouchPhase::Moved,
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
        });

        let context = presented.borrow().clone().unwrap();
        let track = context.viewport_bounds();
        let wheel_end = context.offset();
        assert!(wheel_end.y < px(0.));
        assert_eq!(
            track.size.height - context.scroll_viewport_size().height,
            px(20.)
        );
        cx.update(|window, cx| {
            context.set_offset(Point::default());
            window.refresh();
            window.draw(cx).clear(cx);
        });

        let grab = point(track.right() - px(5.), track.top() + px(10.));
        let end = point(grab.x, track.bottom() - px(1.));
        cx.simulate_mouse_down(grab, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(
            end,
            Some(gpui::MouseButton::Left),
            gpui::Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(end, gpui::MouseButton::Left, gpui::Modifiers::default());

        assert_eq!(
            editor.read_with(&cx, |state, _| state.scroll_offset()),
            wheel_end
        );
        assert_eq!(
            context.content_size().height - track.size.height,
            -wheel_end.y
        );
    }

    impl Render for TextareaHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    /// A textarea 100 px down a taller bouncing scroll area.
    struct NestedTextarea(Entity<crate::input::TextareaState>, gpui::ScrollHandle);
    use gpui::StatefulInteractiveElement as _;

    impl Render for NestedTextarea {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::ScrollBounce::new(
                "outer",
                &self.1,
                div()
                    .id("outer-viewport")
                    .w(px(240.))
                    .h(px(300.))
                    .overflow_y_scroll()
                    .track_scroll(&self.1)
                    .child(div().h(px(100.)))
                    .child(div().h(px(120.)).child(self.0.clone()))
                    .child(div().h(px(600.))),
            )
            .enabled(true)
        }
    }

    #[gpui::test]
    fn a_textarea_keeps_its_scroll_from_the_area_around_it(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let outer = gpui::ScrollHandle::new();
        let mut textarea = None;
        let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
            let state =
                cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
            textarea = Some(state.clone());
            NestedTextarea(state, outer.clone())
        });
        let textarea = textarea.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let swipe = |cx: &mut VisualTestContext, y: f32| {
            cx.simulate_event(gpui::ScrollEvent {
                position: point(px(100.), px(y)),
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
                touch_phase: gpui::TouchPhase::Moved,
                ..Default::default()
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        swipe(&mut cx, 160.);
        let scrolled = cx.update(|_, cx| textarea.read(cx).scroll_handle.offset().y);
        assert!(scrolled < px(0.), "the textarea scrolls");
        assert_eq!(outer.offset().y, px(0.), "the area around it does not");
        swipe(&mut cx, 40.);
        assert_eq!(outer.offset().y, px(-40.), "outside the textarea it does");
    }

    /// A textarea 100 px down a taller plain scroll area.
    struct PlainNestedTextarea(Entity<crate::input::TextareaState>, gpui::ScrollHandle);

    impl Render for PlainNestedTextarea {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("outer-viewport")
                .w(px(240.))
                .h(px(300.))
                .overflow_y_scroll()
                .track_scroll(&self.1)
                .child(div().h(px(100.)))
                .child(div().h(px(120.)).child(self.0.clone()))
                .child(div().h(px(600.)))
        }
    }

    fn nested_textarea<R: Render>(
        cx: &mut TestAppContext,
        bounce: bool,
        root: impl FnOnce(Entity<crate::input::TextareaState>, gpui::ScrollHandle) -> R,
    ) -> (
        Entity<crate::input::TextareaState>,
        gpui::ScrollHandle,
        VisualTestContext,
    ) {
        cx.update(crate::init);
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let outer = gpui::ScrollHandle::new();
        let mut textarea = None;
        let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
            let state = cx.new(|cx| {
                crate::input::TextareaState::new(window, cx)
                    .scroll_bounce(bounce)
                    .default_value(text)
            });
            textarea = Some(state.clone());
            root(state, outer.clone())
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (textarea.unwrap(), outer, cx)
    }

    fn swipe_at_textarea(cx: &mut VisualTestContext, dy: f32, touch_phase: gpui::TouchPhase) {
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(100.), px(160.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
            touch_phase,
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn a_textarea_at_its_end_lets_the_wheel_scroll_the_area_around_it(cx: &mut TestAppContext) {
        let (textarea, outer, mut cx) = nested_textarea(cx, false, PlainNestedTextarea);
        swipe_at_textarea(&mut cx, -40., gpui::TouchPhase::Moved);
        let scrolled = cx.update(|_, cx| textarea.read(cx).scroll_handle.offset().y);
        assert!(scrolled < px(0.), "the textarea scrolls first");
        assert_eq!(outer.offset().y, px(0.), "the area around it does not");
        // Until the area around it moves, so the textarea stays under the
        // pointer.
        for _ in 0..40 {
            swipe_at_textarea(&mut cx, -40., gpui::TouchPhase::Moved);
            if outer.offset().y < px(0.) {
                break;
            }
        }
        assert!(
            outer.offset().y < px(0.),
            "at its end the area around it scrolls: {:?}",
            outer.offset().y
        );
        let end = cx.update(|_, cx| textarea.read(cx).scroll_handle.offset().y);
        let outer_end = outer.offset().y;
        swipe_at_textarea(&mut cx, 40., gpui::TouchPhase::Moved);
        let back = cx.update(|_, cx| textarea.read(cx).scroll_handle.offset().y);
        assert!(back > end, "scrolling back moves the textarea again");
        assert_eq!(outer.offset().y, outer_end, "and not the area around it");
    }

    #[gpui::test]
    fn a_textarea_at_its_end_lets_the_wheel_scroll_a_bouncing_area_around_it(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let outer = gpui::ScrollHandle::new();
        let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
            let state =
                cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
            NestedTextarea(state, outer.clone())
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for _ in 0..40 {
            cx.simulate_event(gpui::ScrollEvent {
                position: point(px(100.), px(160.)),
                delta: gpui::ScrollDelta::Lines(point(0., -3.)),
                ..Default::default()
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        assert!(
            outer.offset().y < px(0.),
            "at its end the area around it scrolls: {:?}",
            outer.offset().y
        );
    }

    #[gpui::test]
    fn a_bouncing_textarea_keeps_its_gesture_and_hands_on_the_next(cx: &mut TestAppContext) {
        use gpui::TouchPhase::{Ended, Moved, Started};
        let (textarea, outer, mut cx) = nested_textarea(cx, true, NestedTextarea);
        swipe_at_textarea(&mut cx, -40., Started);
        for _ in 0..40 {
            swipe_at_textarea(&mut cx, -40., Moved);
        }
        let (end, stretch) = cx.update(|_, cx| {
            let state = textarea.read(cx);
            (state.scroll_handle.offset().y, state.overscroll.offset())
        });
        assert!(end < px(0.), "the textarea scrolled to its end");
        assert!(stretch < 0., "the rest of the gesture stretched its edge");
        assert_eq!(outer.offset().y, px(0.), "the area around it kept still");

        swipe_at_textarea(&mut cx, 0., Ended);
        for _ in 0..120 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let stretch = cx.update(|_, cx| textarea.read(cx).overscroll.offset());
        assert_eq!(stretch, 0., "the edge sprang back");

        swipe_at_textarea(&mut cx, -40., Started);
        swipe_at_textarea(&mut cx, -40., Moved);
        assert!(
            outer.offset().y < px(0.),
            "a new gesture from the end scrolls the area around it: {:?}",
            outer.offset().y
        );
        let stretch = cx.update(|_, cx| textarea.read(cx).overscroll.offset());
        assert_eq!(stretch, 0., "and does not stretch the textarea");
    }

    #[gpui::test]
    fn set_scroll_offset_past_the_end_is_clamped(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut textarea = None;
        let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
            let state =
                cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
            textarea = Some(state.clone());
            TextareaHarness(state)
        });
        let textarea = textarea.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            textarea.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
            });
            window.draw(cx).clear(cx);

            let state = textarea.read(cx);
            let painted = state
                .editor_scrollbar_snapshot
                .get()
                .unwrap()
                .cursor_scroll_offset;
            let furthest = (state.input_bounds.size.height - state.scroll_size.height).min(px(0.));
            assert!(furthest < px(0.));
            assert_eq!(painted.y, furthest);

            let layout = state.last_layout.as_ref().unwrap();
            let rows = viewport_visible_lines(state.input_bounds.size.height, layout.line_height);
            assert!(layout.visible_range.len() >= rows);
        });
    }

    #[gpui::test]
    fn set_scroll_offset_past_the_end_is_clamped_in_a_code_editor(cx: &mut TestAppContext) {
        let text = (1..=40)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
            });
            window.draw(cx).clear(cx);

            let state = editor.read(cx);
            let painted = state
                .editor_scrollbar_snapshot
                .get()
                .unwrap()
                .cursor_scroll_offset;
            // The furthest offset includes the room below the last line.
            let furthest = state.input_bounds.size.height - state.scroll_size.height;
            assert!(-furthest > state.input_bounds.size.height);
            assert_eq!(painted.y, furthest);
        });
    }

    #[gpui::test]
    fn scrolling_to_the_end_after_folding_keeps_the_last_line_in_view(cx: &mut TestAppContext) {
        let text = (0..80)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                state.set_scroll_beyond_last_line(Some(0), window, cx);
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 61)], cx);
                assert!(state.set_folded(0, true, cx));
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx);
            });
            window.draw(cx).clear(cx);

            let state = editor.read(cx);
            let line_height = state.last_layout.as_ref().unwrap().line_height;
            assert_eq!(state.scroll_size.height, line_height * 20);
            let last_row = state.row_bounds(79).expect("last line is laid out");
            assert!(state.input_bounds.contains(&last_row.center()));
        });
    }

    #[gpui::test]
    fn selection_paths_follow_the_input_and_its_menu_focus(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "alpha beta", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let menu_focus = cx.focus_handle();
            let other_focus = cx.focus_handle();
            editor.update(cx, |state, cx| {
                state.set_selected_range(0..5, cx);
                state.focus(window, cx);
            });

            let selection_paths = |window: &mut Window, cx: &mut App| {
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.clone().unwrap();
                let mut bounds = state.input_bounds;
                TextElement::new(editor.clone()).layout_selections(&layout, &mut bounds, window, cx)
            };
            let focused_paths = selection_paths(window, cx).len();
            assert!(focused_paths > 0);

            editor.update(cx, |state, cx| {
                state.set_selection_focus(Some(menu_focus.clone()), cx);
            });
            menu_focus.focus(window, cx);
            assert!(!editor.read(cx).focus_handle.is_focused(window));
            assert_eq!(selection_paths(window, cx).len(), focused_paths);
            // The opening frame can still use the input's old focus. Check
            // another frame with the menu already focused as well.
            assert_eq!(selection_paths(window, cx).len(), focused_paths);

            other_focus.focus(window, cx);
            assert!(selection_paths(window, cx).is_empty());
            assert_eq!(editor.read(cx).selected_range(), 0..5);

            menu_focus.focus(window, cx);
            editor.update(cx, |state, cx| state.set_selection_focus(None, cx));
            assert!(selection_paths(window, cx).is_empty());
            editor.update(cx, |state, cx| state.focus(window, cx));
            assert_eq!(selection_paths(window, cx).len(), focused_paths);

            // Retaining the input must not keep a removed menu alive.
            let weak_menu = menu_focus.downgrade();
            editor.update(cx, |state, cx| {
                state.set_selection_focus(Some(menu_focus.clone()), cx);
            });
            menu_focus.focus(window, cx);
            drop(menu_focus);
            assert!(weak_menu.upgrade().is_none());
            assert!(selection_paths(window, cx).is_empty());
        });
    }

    #[derive(Clone, Default)]
    struct ActiveLineNumbers(Rc<std::cell::RefCell<Vec<usize>>>);

    impl EditorLineNumberRenderer for ActiveLineNumbers {
        fn measure_line_numbers(
            &self,
            digit_count: usize,
            body_style: &TextStyle,
            window: &Window,
        ) -> (Pixels, Pixels) {
            ().measure_line_numbers(digit_count, body_style, window)
        }

        fn shape_line_number(
            &self,
            number: usize,
            is_active: bool,
            body_style: &TextStyle,
            window: &Window,
            cx: &App,
        ) -> ShapedLine {
            if is_active {
                self.0.borrow_mut().push(number);
            }
            ().shape_line_number(number, is_active, body_style, window, cx)
        }
    }

    struct ActiveLineHarness(Entity<EditorState>, ActiveLineNumbers);

    impl Render for ActiveLineHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(Editor::new(&self.0).with_line_number_renderer(self.1.clone()))
        }
    }

    #[gpui::test]
    fn active_line_follows_the_input_and_its_menu_focus(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for only_when_focused in [false, true] {
            let numbers = ActiveLineNumbers::default();
            let mut editor = None;
            let window = cx.open_window(size(px(240.), px(140.)), |window, cx| {
                let state = cx.new(|cx| {
                    EditorState::new(window, cx)
                        .active_line_only_when_focused(only_when_focused)
                        .default_value("one\ntwo\nthree")
                });
                editor = Some(state.clone());
                ActiveLineHarness(state, numbers.clone())
            });
            let editor = editor.unwrap();
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            cx.update(|window, cx| {
                let menu_focus = cx.focus_handle();
                let other_focus = cx.focus_handle();
                let active = |window: &mut Window, cx: &mut App| {
                    window.draw(cx).clear(cx);
                    numbers.0.borrow_mut().clear();
                    window.draw(cx).clear(cx);
                    numbers.0.borrow().clone()
                };

                editor.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(1, 0), window, cx);
                    state.focus(window, cx);
                });
                assert_eq!(active(window, cx), vec![2]);

                other_focus.focus(window, cx);
                let unfocused: Vec<usize> = if only_when_focused { vec![] } else { vec![2] };
                assert_eq!(active(window, cx), unfocused, "{only_when_focused}");

                editor.update(cx, |state, cx| {
                    state.set_selection_focus(Some(menu_focus.clone()), cx);
                });
                menu_focus.focus(window, cx);
                assert_eq!(active(window, cx), vec![2]);

                other_focus.focus(window, cx);
                editor.update(cx, |state, cx| {
                    state.set_active_line_only_when_focused(false, window, cx);
                });
                assert_eq!(active(window, cx), vec![2]);
            });
        }
    }

    /// Paints an input moved by its parent, then counts the views a draw with
    /// nothing else to do builds: a notify during a draw only marks a view
    /// dirty, for the next draw. Only GPUI Fast reuses a clean view.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn an_input_moved_by_its_parent_is_dirty_only_while_focused(cx: &mut TestAppContext) {
        use std::{cell::Cell, rc::Rc};

        struct Moved {
            input: Entity<crate::input::InputState>,
            top: Rc<Cell<f32>>,
            width: Rc<Cell<f32>>,
        }

        impl Render for Moved {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().pt(px(self.top.get())).child(
                    div()
                        .w(px(self.width.get()))
                        .child(crate::input::Input::new(&self.input)),
                )
            }
        }

        cx.update(crate::init);
        let (top, width) = (Rc::new(Cell::new(0.)), Rc::new(Cell::new(200.)));
        let mut input = None;
        let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
            let state = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
            input = Some(state.clone());
            Moved {
                input: state,
                top: top.clone(),
                width: width.clone(),
            }
        });
        let input = input.unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        let dirty_after_painting_at = |y: f32, cx: &mut VisualTestContext| {
            top.set(y);
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                let built = window.layout_stats().views_built;
                window.draw(cx).clear(cx);
                window.layout_stats().views_built - built
            })
        };

        for y in [10., 20., 30., 10.] {
            assert_eq!(
                dirty_after_painting_at(y, &mut cx),
                0,
                "moved to {y}, not focused"
            );
        }

        width.set(240.);
        assert_ne!(dirty_after_painting_at(30., &mut cx), 0, "a new size");

        cx.update(|window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
        dirty_after_painting_at(30., &mut cx);
        assert_ne!(dirty_after_painting_at(40., &mut cx), 0, "moved, focused");
    }

    /// A wheel over a list builds the view holding it again, and draws the
    /// page around that view from the last frame. The page was checked before
    /// the view in it painted, so an input in that view writing its layout
    /// while painting would read as a change to what the page read, and the
    /// page would be built again on the next frame. Only GPUI Fast draws a
    /// view around another.
    #[cfg(feature = "gpui-fast")]
    #[gpui::test]
    fn drawing_an_input_leaves_the_view_around_it_clean(cx: &mut TestAppContext) {
        use gpui::{
            InteractiveElement as _, ScrollDelta, ScrollEvent, StatefulInteractiveElement as _,
        };
        use std::{cell::Cell, rc::Rc};

        struct Form(Entity<crate::input::InputState>);

        impl Render for Form {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(div().w(px(200.)).child(crate::input::Input::new(&self.0)))
                    .child(
                        div()
                            .id("list")
                            .h(px(200.))
                            .overflow_y_scroll()
                            .child(div().h(px(1000.))),
                    )
            }
        }

        struct Page(Entity<Form>, Rc<Cell<usize>>);

        impl Render for Page {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.1.set(self.1.get() + 1);
                div().size_full().child(self.0.clone())
            }
        }

        cx.update(crate::init);
        let renders = Rc::new(Cell::new(0));
        let window = cx.open_window(size(px(400.), px(300.)), |window, cx| {
            let input = cx.new(|cx| crate::input::InputState::new(window, cx).default_value("a"));
            Page(cx.new(|_| Form(input)), renders.clone())
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        // The input's first layout notifies it, for a second frame.
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }

        let page_renders = renders.get();
        for wheel in 0..3 {
            // A test window draws as soon as the wheel leaves it dirty.
            cx.simulate_event(ScrollEvent {
                position: point(px(100.), px(150.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-8.))),
                ..Default::default()
            });
            cx.run_until_parked();
            // The next frame, with nothing dirty.
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(renders.get(), page_renders, "wheel {wheel}");
        }
    }

    #[gpui::test]
    fn a_focused_input_reports_a_moved_caret_to_the_platform(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "alpha beta", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            // `invalidate_character_coordinates` asks for the caret on the
            // next frame, which is what tells the platform where it is.
            let frame = |window: &mut Window, cx: &mut App| {
                window.draw(cx).clear(cx);
                window.simulate_next_frame(cx)
            };
            frame(window, cx);
            assert_eq!(frame(window, cx), 0, "not focused");
            editor.update(cx, |state, cx| state.focus(window, cx));
            assert_eq!(frame(window, cx), 1, "focused");
            assert_eq!(frame(window, cx), 0, "the caret stands still");
            editor.update(cx, |state, cx| state.set_selected_range(5..5, cx));
            assert_eq!(frame(window, cx), 1, "the caret moved");
            assert_eq!(frame(window, cx), 0, "the caret stands still");

            cx.focus_handle().focus(window, cx);
            assert_eq!(frame(window, cx), 0, "not focused");
            editor.update(cx, |state, cx| state.focus(window, cx));
            assert_eq!(frame(window, cx), 1, "focused again");
        });
    }

    #[gpui::test]
    fn horizontal_scroll_is_clamped_before_text_and_caret_layout(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "short text", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.clone().unwrap();
            let input_bounds = state.input_bounds;
            let scroll_size = input_bounds.size;
            let element = TextElement::new(editor.clone());
            let mut bounds = input_bounds;
            let (baseline, _, _, _) =
                element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);

            // Both a stale offset after deletion and a deferred scroll target must
            // be limited before either text or carets are positioned this frame.
            for deferred in [None, Some(point(px(-80.), px(0.)))] {
                editor.update(cx, |state, _| {
                    state.scroll_handle.set_offset(point(px(-40.), px(0.)));
                    state.deferred_scroll_offset = deferred;
                });
                let mut bounds = input_bounds;
                let (carets, offset, _, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);
                assert_eq!(offset.x, px(0.));
                assert_eq!(bounds.origin.x, input_bounds.origin.x);
                assert_eq!(carets.len(), baseline.len());
                for (caret, original) in carets.iter().zip(&baseline) {
                    assert_eq!(caret.bounds.origin.x, original.bounds.origin.x);
                }
                editor.update(cx, |state, cx| {
                    state.scroll_size = scroll_size;
                    state.update_scroll_offset(Some(offset), cx);
                    assert_eq!(state.scroll_handle.offset().x, offset.x);
                });
            }
        });
    }

    /// Scroll to the far right and assert the caret at `end` lands inside the
    /// viewport, so the line ending there can be revealed completely.
    fn assert_horizontal_scroll_reaches_line_end(
        editor: &Entity<EditorState>,
        end: usize,
        _window: &mut Window,
        cx: &mut App,
    ) {
        let (layout, input_bounds, scroll_size) = {
            let state = editor.read(cx);
            (
                state.last_layout.clone().expect("layout"),
                state.input_bounds,
                state.scroll_size,
            )
        };

        editor.update(cx, |state, cx| {
            state.set_selected_range(end..end, cx);
            state.deferred_scroll_offset = Some(point(px(-1_000_000.), px(0.)));
        });

        let element = TextElement::new(editor.clone());
        let mut bounds = input_bounds;
        let (carets, offset, _, _) =
            element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);
        let caret = carets.first().expect("a caret").bounds;
        assert!(
            caret.left() <= input_bounds.right() + px(1.),
            "scrolling to the end ({offset:?}) leaves the caret at {caret:?} past {:?}",
            input_bounds.right()
        );
    }

    #[gpui::test]
    fn horizontal_scroll_extent_excludes_placeholder(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let empty_width = editor.read(cx).scroll_size.width;

            for placeholder in ["W".repeat(300), "Short hint".to_string()] {
                editor.update(cx, |state, cx| {
                    state.set_placeholder(placeholder, window, cx);
                });
                window.draw(cx).clear(cx);
                assert_eq!(
                    editor.read(cx).scroll_size.width,
                    empty_width,
                    "placeholder must not create horizontal scrollable content"
                );
            }
        });
    }

    #[gpui::test]
    fn horizontal_scroll_extent_covers_the_widest_laid_out_line(cx: &mut TestAppContext) {
        // The first line is longest by bytes, but the second renders wider.
        let narrow = format!("e{}", "\u{301}".repeat(200));
        let wide = "W".repeat(300);
        let text = format!("{narrow}\n{wide}");
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_horizontal_scroll_reaches_line_end(&editor, text.len(), window, cx);

            // Editing the wider line invalidates the cached measurement.
            let wider = "W".repeat(400);
            let edited = format!("{narrow}\n{wider}");
            editor.update(cx, |state, cx| state.set_value(edited.as_str(), window, cx));
            window.draw(cx).clear(cx);
            assert_horizontal_scroll_reaches_line_end(&editor, edited.len(), window, cx);

            // A larger font must widen the extent instead of reusing the old
            // measurement.
            let before = editor.read(cx).scroll_size.width;
            window.set_rem_size(px(24.));
            window.draw(cx).clear(cx);
            let after = editor.read(cx).scroll_size.width;
            assert!(
                after > before,
                "growing the font should widen the scroll extent: {after} > {before}"
            );
            assert_horizontal_scroll_reaches_line_end(&editor, edited.len(), window, cx);
        });
    }

    #[gpui::test]
    fn aligned_horizontal_scroll_clamps_deferred_targets(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let mut layout = editor.read(cx).last_layout.clone().unwrap();
            let input_bounds = editor.read(cx).input_bounds;
            let element = TextElement::new(editor.clone());

            for alignment in [TextAlign::Left, TextAlign::Right, TextAlign::Center] {
                layout.text_align = alignment;
                for overflow in [px(0.), px(120.)] {
                    let scroll_size =
                        size(input_bounds.size.width + overflow, input_bounds.size.height);
                    let minimum = if alignment == TextAlign::Left {
                        -overflow
                    } else {
                        -overflow - CURSOR_WIDTH
                    };
                    editor.update(cx, |state, _| {
                        state.text_align = alignment;
                        state.last_selected_range = Some(*state.active_selection());
                        state.deferred_scroll_offset = Some(point(minimum, px(0.)));
                    });
                    let mut bounds = input_bounds;
                    let (expected, _, _, _) =
                        element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);

                    for target in [minimum - px(100.), px(100.)] {
                        editor.update(cx, |state, _| {
                            state.deferred_scroll_offset = Some(point(target, px(0.)));
                        });
                        let mut bounds = input_bounds;
                        let (carets, offset, _, _) = element.layout_cursors(
                            &layout,
                            &mut bounds,
                            scroll_size,
                            false,
                            false,
                            cx,
                        );
                        let expected_offset = if target < minimum { minimum } else { px(0.) };
                        assert_eq!(offset.x, expected_offset);
                        assert_eq!(bounds.left(), input_bounds.left() + expected_offset);
                        if target < minimum {
                            assert_eq!(carets[0].bounds, expected[0].bounds);
                        }
                        if alignment == TextAlign::Right {
                            assert!(carets[0].bounds.right() <= input_bounds.right());
                        }
                        editor.update(cx, |state, cx| {
                            state.scroll_size = scroll_size;
                            state.update_scroll_offset(Some(offset), cx);
                            assert_eq!(state.scroll_handle.offset().x, expected_offset);
                        });
                    }
                }
            }
        });
    }

    #[gpui::test]
    fn deferred_horizontal_scroll_moves_every_caret(cx: &mut TestAppContext) {
        use super::super::{cursor::CursorSelection, selection::CursorId};

        let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let layout = editor.read(cx).last_layout.clone().unwrap();
            let input_bounds = editor.read(cx).input_bounds;
            let scroll_size = size(input_bounds.size.width + px(120.), input_bounds.size.height);
            let element = TextElement::new(editor.clone());

            for offsets in [[0, 2, 4], [0, 4, 2], [4, 0, 2]] {
                editor.update(cx, |state, _| {
                    state.selections.replace_all(
                        offsets
                            .into_iter()
                            .enumerate()
                            .map(|(id, offset)| {
                                CursorSelection::new(CursorId::new(id), offset, offset)
                            })
                            .collect(),
                    );
                    state.last_selected_range = Some(*state.active_selection());
                    state.scroll_handle.set_offset(point(px(0.), px(0.)));
                    state.deferred_scroll_offset = None;
                });
                let mut bounds = input_bounds;
                let (baseline, _, _, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);
                editor.update(cx, |state, _| {
                    state.deferred_scroll_offset = Some(point(px(-60.), px(0.)));
                });
                let mut bounds = input_bounds;
                let (carets, offset, _, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, false, false, cx);
                assert_eq!(offset.x, px(-60.));
                assert_eq!(carets.len(), 3);
                for (caret, original) in carets.iter().zip(baseline) {
                    assert_eq!(caret.bounds.left(), original.bounds.left() - px(60.));
                }
            }
        });
    }

    #[gpui::test]
    fn gutter_typography_updates_wrapping_scrollbars_and_pointer_coordinates(
        cx: &mut TestAppContext,
    ) {
        let assert_widths_match = |actual: Pixels, expected: Pixels| {
            // Bounds widths subtract absolute f32 coordinates, so moving the
            // gutter can change rounding even when glyph metrics are unchanged.
            // A 0.001px floor covers that cancellation while still rejecting
            // changes large enough to affect the editor's visible geometry.
            let tolerance =
                (actual.abs().max(expected.abs()).max(px(1.)) * (4. * f32::EPSILON)).max(px(0.001));
            assert!(
                (actual - expected).abs() <= tolerance,
                "{actual:?} != {expected:?} (roundoff tolerance: {tolerance:?})",
            );
        };

        let (editor, window) = decoration_editor(cx, &"hello world ".repeat(40), true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let (baseline_width, baseline_wrap, body_height, body_glyph_width) =
            cx.update(|window, cx| {
                editor.update(cx, |state, cx| state.set_selected_range(0..0, cx));
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                (
                    layout.line_number_width,
                    layout.wrap_width.unwrap(),
                    layout.line_height,
                    state.range_to_bounds(&(0..1)).unwrap().size.width,
                )
            });

        let mut previous: Option<(Pixels, Pixels, Pixels, Bounds<Pixels>)> = None;
        for gap in [px(0.), px(12.), px(24.), px(0.)] {
            window
                .update(&mut cx, |view, _, cx| {
                    view.1 = Some(gap);
                    cx.notify();
                })
                .unwrap();
            let (column_width, wrap_width, scrollbar_bounds, click_position) =
                cx.update(|window, cx| {
                    window.draw(cx).clear(cx);
                    let state = editor.read(cx);
                    let layout = state.last_layout.as_ref().unwrap();
                    assert_eq!(layout.line_height, body_height);
                    assert_widths_match(
                        state.range_to_bounds(&(0..1)).unwrap().size.width,
                        body_glyph_width,
                    );
                    assert!(layout.line_number_width > baseline_width);
                    assert!(layout.wrap_width.unwrap() < baseline_wrap);

                    let column_width = layout.line_number_width - gap - FOLD_ICON_HITBOX_WIDTH;
                    let mut number_style = TextStyle::default();
                    number_style.font_family = ".SystemUIFont".into();
                    // Assert actual painted labels fit, rather than assuming a
                    // punctuation glyph represents this font's digit advances.
                    for number in ["1", "10", "123", "444", "888", "999"] {
                        let number = window.text_system().shape_line(
                            number.into(),
                            px(32.),
                            &[number_style.to_run(number.len())],
                            None,
                        );
                        assert_widths_match(column_width.max(number.width), column_width);
                    }

                    let caret = state.prepaint_caret_geometry().unwrap().cursor_bounds();
                    (
                        column_width,
                        layout.wrap_width.unwrap(),
                        state.editor_scrollbar_snapshot.get().unwrap().layout.bounds,
                        point(caret.left() + px(1.), caret.center().y),
                    )
                });

            if let Some((previous_gap, previous_column, previous_wrap, previous_scrollbar)) =
                previous
            {
                // A new gap changes wrapping, but the number/folding lane and
                // scrollbar origin must not drift along with the blank space.
                assert_widths_match(column_width, previous_column);
                assert_widths_match(wrap_width + gap, previous_wrap + previous_gap);
                assert_widths_match(scrollbar_bounds.origin.x, previous_scrollbar.origin.x);
                assert_widths_match(scrollbar_bounds.size.width, previous_scrollbar.size.width);
                assert_eq!(scrollbar_bounds.origin.y, previous_scrollbar.origin.y);
                assert_eq!(scrollbar_bounds.size.height, previous_scrollbar.size.height);
            }
            previous = Some((gap, column_width, wrap_width, scrollbar_bounds));

            cx.simulate_click(click_position, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| assert_eq!(state.selected_range(), 0..0));
        }

        window
            .update(&mut cx, |view, _, cx| {
                view.1 = Some(px(12.));
                cx.notify();
            })
            .unwrap();
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.set_line_number(false, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(
                editor
                    .read(cx)
                    .last_layout
                    .as_ref()
                    .unwrap()
                    .line_number_width,
                px(12.) + FOLD_ICON_HITBOX_WIDTH,
            );
            editor.update(cx, |state, cx| state.set_folding(false, window, cx));
            window.draw(cx).clear(cx);
            assert_eq!(
                editor
                    .read(cx)
                    .last_layout
                    .as_ref()
                    .unwrap()
                    .line_number_width,
                px(12.)
            );
        });
    }

    #[gpui::test]
    fn row_bounds_cover_soft_wrapped_rows_that_are_laid_out(cx: &mut TestAppContext) {
        let text = format!(
            "{}\nshort\ntop\nhidden\nend\n{}",
            "word ".repeat(8),
            "x\n".repeat(60)
        );
        let (editor, window) = decoration_editor(cx, &text, true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let unpainted = cx.new(|cx| EditorState::new(window, cx).default_value("a"));
            assert!(
                unpainted.read(cx).row_bounds(0).is_none(),
                "nothing laid out"
            );

            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(2, 4)], cx);
                state.display_map.set_folded(2, true);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let wrapped = state.row_bounds(0).unwrap();
                assert_eq!(
                    wrapped.origin,
                    point(
                        state.input_bounds.origin.x,
                        state.last_bounds.unwrap().origin.y + layout.visible_top
                    )
                );
                assert_eq!(wrapped.size.width, state.input_bounds.size.width);
                assert!(wrapped.size.height > layout.line_height, "{wrapped:?}");

                let next = state.row_bounds(1).unwrap();
                assert_eq!(next.origin.y, wrapped.bottom());
                assert_eq!(next.size.height, layout.line_height);
                assert!(state.row_bounds(3).is_none(), "folded away");
                assert_eq!(
                    state.row_bounds(4).unwrap().origin.y,
                    state.row_bounds(2).unwrap().bottom()
                );
            }

            editor.update(cx, |state, cx| {
                let height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -height * 30.), cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let visible = state.visible_row_range().unwrap();
            assert!(state.row_bounds(0).is_none(), "scrolled out of view");
            assert!(state.row_bounds(visible.start + 1).is_some());
        });
    }

    #[gpui::test]
    fn the_display_row_map_is_what_the_layout_draws(cx: &mut TestAppContext) {
        // A soft-wrapped first line, a folded one, and a last line that wraps
        // as the first does but is never laid out.
        let text = format!(
            "{}\nshort\ntop\nhidden\nend\n{}{}",
            "word ".repeat(8),
            "x\n".repeat(40),
            "word ".repeat(8)
        );
        let last = 45;
        let (editor, window) = decoration_editor(cx, &text, true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let unpainted = cx.new(|cx| EditorState::new(window, cx).default_value("a\nb"));
            assert_eq!(
                unpainted.read(cx).display_map().display_row_count(),
                0,
                "nothing laid out"
            );

            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(2, 4)], cx);
                state.display_map.set_folded(2, true);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                let line_height = state.line_height().unwrap();
                let map: &crate::input::DisplayMap = state.display_map();
                assert!(map.buffer_line_to_display_row_range(3).is_none());
                for line in [0, 1, 2, 4, last] {
                    let point = crate::input::BufferPoint::new(line, 0);
                    let display = map.buffer_pos_to_display_pos(point);
                    assert_eq!(map.display_pos_to_buffer_pos(display), point);
                }
                let wrapped = state
                    .display_map()
                    .buffer_line_to_display_row_range(0)
                    .unwrap();
                assert_eq!(wrapped.start, 0);
                assert!(wrapped.len() > 1, "{wrapped:?}");
                assert_eq!(
                    state.row_bounds(0).unwrap().size.height,
                    line_height * wrapped.len() as f32
                );
                assert_eq!(
                    state
                        .display_map()
                        .buffer_line_to_display_row_range(1)
                        .unwrap(),
                    wrapped.end..wrapped.end + 1
                );
                let top = state
                    .display_map()
                    .buffer_line_to_display_row_range(2)
                    .unwrap();
                assert_eq!(
                    state
                        .display_map()
                        .buffer_line_to_display_row_range(4)
                        .unwrap()
                        .start,
                    top.end
                );

                let below = state
                    .display_map()
                    .buffer_line_to_display_row_range(last)
                    .unwrap();
                assert_eq!(below.len(), wrapped.len());
                assert_eq!(below.end, map.display_row_count());
                assert!(state.row_bounds(last).is_none(), "not laid out");

                for line in [0, 1, 2, 4, 5, last] {
                    for row in map.buffer_line_to_display_row_range(line).unwrap() {
                        assert_eq!(map.display_row_to_buffer_line(row), line);
                    }
                }
                assert!(map.buffer_line_to_display_row_range(last + 1).is_none());
            }

            // Laid out at last, the line takes the rows the map gave it. A
            // scroll moves no row, so the version stays.
            let version = editor.read(cx).display_map().version();
            editor.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-10_000.)), cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                assert_eq!(state.display_map().version(), version);
                let line_height = state.line_height().unwrap();
                let below = state
                    .display_map()
                    .buffer_line_to_display_row_range(last)
                    .unwrap();
                let bounds = state.row_bounds(last).unwrap();
                assert_eq!(bounds.size.height, line_height * below.len() as f32);
                assert_eq!(
                    bounds.origin.y - state.last_bounds.unwrap().origin.y - state.scroll_offset().y,
                    line_height * below.start as f32
                );
            }

            // Without soft wrap every line is one row, and the version moved.
            editor.update(cx, |state, cx| state.set_soft_wrap(false, window, cx));
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                assert_ne!(state.display_map().version(), version);
                assert_eq!(
                    state
                        .display_map()
                        .buffer_line_to_display_row_range(0)
                        .unwrap(),
                    0..1
                );
                assert_eq!(state.display_map().display_row_to_buffer_line(5), 6);
            }

            // So does opening a fold, an edit, and closing a fold.
            let version = editor.read(cx).display_map().version();
            editor.update(cx, |state, cx| {
                state.display_map.set_folded(2, false);
                cx.notify();
            });
            assert_ne!(editor.read(cx).display_map().version(), version);
            let version = editor.read(cx).display_map().version();
            editor.update(cx, |state, cx| state.insert("x", window, cx));
            assert_ne!(editor.read(cx).display_map().version(), version);
            let version = editor.read(cx).display_map().version();
            editor.update(cx, |state, cx| {
                state.display_map.set_folded(2, true);
                cx.notify();
            });
            assert!(editor.read(cx).display_map().is_folded_at(2));
            assert_ne!(editor.read(cx).display_map().version(), version);
        });
    }

    /// Hands out the spacers it holds, and counts how often it was asked.
    #[derive(Default)]
    struct HeldSpacers {
        spacers: std::cell::RefCell<Vec<crate::input::Spacer>>,
        asked: std::cell::Cell<usize>,
    }

    impl crate::input::SpacerProvider for HeldSpacers {
        fn spacers(&self, lines: Range<usize>, _: &App) -> Vec<crate::input::Spacer> {
            self.asked.set(self.asked.get() + 1);
            self.spacers
                .borrow()
                .iter()
                .filter(|spacer| lines.contains(&spacer.line()))
                .cloned()
                .collect()
        }
    }

    /// Five short lines, the second long enough to wrap when `wrap` is on, then
    /// twenty more and an empty one; padded by `spacers`.
    fn spaced_editor(
        cx: &mut TestAppContext,
        wrap: bool,
        spacers: Vec<crate::input::Spacer>,
    ) -> (
        Entity<EditorState>,
        gpui::WindowHandle<DecorationHarness>,
        Rc<HeldSpacers>,
    ) {
        let text = format!(
            "one\n{}\nthree\nfour\nfive\n{}",
            "word ".repeat(8),
            "x\n".repeat(20)
        );
        let (editor, window) = decoration_editor(cx, &text, wrap);
        let held = Rc::new(HeldSpacers::default());
        *held.spacers.borrow_mut() = spacers;
        cx.update(|cx| {
            editor.update(cx, |state, cx| {
                state.set_spacer_provider(Some(held.clone()), cx);
            });
        });
        (editor, window, held)
    }

    /// The display row a laid-out caret or element stands on.
    fn row_at(state: &EditorState, y: Pixels) -> usize {
        let layout = state.last_layout.as_ref().unwrap();
        let top = state.last_bounds.unwrap().origin.y + state.scroll_offset().y;
        ((y - top) / layout.line_height).floor() as usize
    }

    /// The display rows of a visible line's text.
    fn text_rows(state: &EditorState, line: usize) -> Range<usize> {
        state
            .display_map()
            .buffer_line_to_display_row_range(line)
            .unwrap()
    }

    #[gpui::test]
    fn spacer_rows_are_display_rows_that_push_every_row_below_them(cx: &mut TestAppContext) {
        use crate::input::{BufferPoint, DisplayPoint, Spacer};
        for wrap in [false, true] {
            let (editor, window, _) = spaced_editor(
                cx,
                wrap,
                vec![
                    Spacer::above(0, 1),
                    Spacer::below(0, 2),
                    Spacer::below(1, 3),
                    Spacer::below(25, 4),
                ],
            );
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let (line_height, wrapped, starts, scroll_height) = {
                    let state = editor.read(cx);
                    let line_height = state.line_height().unwrap();
                    let wrapped = text_rows(state, 1).len();
                    assert_eq!(wrapped > 1, wrap);
                    assert_eq!(state.display_map().display_row_count(), 25 + wrapped + 10);
                    let starts: Vec<usize> =
                        (0..5).map(|line| text_rows(state, line).start).collect();
                    assert_eq!(starts, [1, 4, 7 + wrapped, 8 + wrapped, 9 + wrapped]);
                    for row in 0..state.display_map().display_row_count() + 2 {
                        let spacer = [0, 2, 3].contains(&row)
                            || (4 + wrapped..7 + wrapped).contains(&row)
                            || (31 + wrapped..35 + wrapped).contains(&row);
                        assert_eq!(
                            state.display_map().is_spacer_row(row),
                            spacer,
                            "row {row}, wrap {wrap}"
                        );
                    }
                    let map = state.display_map();
                    assert_eq!(map.display_row_to_buffer_line(0), 0);
                    assert_eq!(map.display_row_to_buffer_line(3), 0);
                    assert_eq!(map.display_row_to_buffer_line(6 + wrapped), 1);
                    let last_row = map.display_pos_to_buffer_pos(DisplayPoint::new(3 + wrapped, 0));
                    assert_eq!(
                        map.display_pos_to_buffer_pos(DisplayPoint::new(6 + wrapped, 0)),
                        last_row
                    );
                    assert_eq!(
                        map.display_pos_to_buffer_pos(DisplayPoint::new(0, 0)),
                        BufferPoint::new(0, 0)
                    );

                    // Every laid-out row is drawn at its display row, its height its own.
                    let top = state.last_bounds.unwrap().origin.y;
                    let laid_out = &state.last_layout.as_ref().unwrap().visible_buffer_lines;
                    assert!(laid_out.contains(&1));
                    for &line in laid_out {
                        let start = text_rows(state, line).start;
                        let bounds = state.row_bounds(line).unwrap();
                        assert_eq!(bounds.origin.y - top, line_height * start);
                        assert_eq!(
                            bounds.size.height,
                            line_height * text_rows(state, line).len()
                        );
                    }
                    (line_height, wrapped, starts, state.scroll_size.height)
                };

                // The caret on the last line is scrolled into view past every spacer.
                editor.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(25, 0), window, cx);
                });
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                {
                    // The caret is laid out where it is painted.
                    let state = editor.read(cx);
                    let caret = state.last_layout.as_ref().unwrap().cursor_bounds.unwrap();
                    let shown = caret.center();
                    assert!(state.input_bounds.contains(&shown), "{caret:?}");
                    assert_eq!(row_at(state, shown.y), 30 + wrapped);
                }

                // Without the provider the rows close up, and the scroll height
                // is ten rows shorter.
                editor.update(cx, |state, cx| state.set_spacer_provider(None, cx));
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                assert_eq!(state.display_map().display_row_count(), 25 + wrapped);
                assert_eq!(text_rows(state, 1).start, starts[1] - 3);
                assert_eq!(scroll_height - state.scroll_size.height, line_height * 10);
            });
        }
    }

    #[gpui::test]
    fn a_spacer_background_stays_on_its_rows_when_scrolled(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        let color = gpui::hsla(0., 1., 0.5, 1.);
        let (editor, window, _) =
            spaced_editor(cx, false, vec![Spacer::below(1, 2).with_background(color)]);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            for scroll in [px(0.), px(-30.)] {
                editor.update(cx, |state, cx| {
                    state.set_scroll_offset(point(px(0.), scroll), cx)
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                assert_eq!(state.scroll_offset().y, scroll);
                let layout = state.last_layout.as_ref().unwrap();
                let rows = state
                    .display_map
                    .spacer_backgrounds(0..state.display_map.buffer_line_count())
                    .collect();
                let placed = place_spacer_backgrounds(layout, rows, None);
                let top = state.row_bounds(1).unwrap().bottom() - state.last_bounds.unwrap().top();
                assert_eq!(placed, [(top, layout.line_height * 2, color)], "{scroll:?}");
            }
        });
    }

    #[gpui::test]
    fn the_caret_and_a_click_never_stand_on_a_spacer_row(cx: &mut TestAppContext) {
        use crate::input::{MoveDown, MoveUp, Spacer};
        for wrap in [false, true] {
            let (editor, window, _) = spaced_editor(
                cx,
                wrap,
                vec![
                    Spacer::below(0, 2),
                    Spacer::above(1, 1),
                    Spacer::below(25, 3),
                ],
            );
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            let (above_one, below_zero) = cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let wrapped = text_rows(editor.read(cx), 1).len();
                let line = |editor: &Entity<EditorState>, cx: &App| {
                    editor.read(cx).cursor_position().line as usize
                };

                editor.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(0, 1), window, cx);
                    state.down(&MoveDown, window, cx);
                });
                assert_eq!(line(&editor, cx), 1, "past the rows between lines 0 and 1");
                window.draw(cx).clear(cx);
                {
                    let state = editor.read(cx);
                    let caret = state.last_layout.as_ref().unwrap().cursor_bounds.unwrap();
                    assert_eq!(row_at(state, caret.center().y), 4);
                }
                for _ in 0..wrapped {
                    editor.update(cx, |state, cx| state.down(&MoveDown, window, cx));
                }
                assert_eq!(line(&editor, cx), 2);
                editor.update(cx, |state, cx| state.up(&MoveUp, window, cx));
                assert_eq!(line(&editor, cx), 1);
                for _ in 0..wrapped {
                    editor.update(cx, |state, cx| state.up(&MoveUp, window, cx));
                }
                assert_eq!(line(&editor, cx), 0);

                // Down from the last line, with spacers below it, stays on it.
                editor.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(25, 0), window, cx);
                    state.down(&MoveDown, window, cx);
                });
                assert_eq!(line(&editor, cx), 25);

                // A block selection takes the rows of text and none of the spacers.
                if !wrap {
                    editor.update(cx, |state, cx| {
                        state.build_columnar_selection(
                            crate::input::state::ColumnarPoint::new(1, 0),
                            crate::input::state::ColumnarPoint::new(6, 0),
                            cx,
                        );
                        let ranges: Vec<_> =
                            state.selections.iter().map(|s| (s.start, s.end)).collect();
                        assert_eq!(ranges, vec![(1, 2), (5, 6)]);
                    });
                }

                editor.update(cx, |state, cx| {
                    state.set_cursor_position(Position::new(0, 0), window, cx);
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let origin = state.last_bounds.unwrap().origin;
                // The x of the third character of a line, on the row `row`.
                let at = |line: usize, row: f32| {
                    let x = layout.text_origin_x
                        + layout
                            .line(line)
                            .unwrap()
                            .position_for_index(2, layout, false)
                            .unwrap()
                            .x;
                    origin + point(x, layout.line_height * row)
                };
                (at(1, 3.5), at(0, 1.5))
            });

            // A click on a spacer row is a click on the row of text beside it.
            cx.simulate_click(below_zero, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| {
                assert_eq!(state.selected_range(), 2..2, "wrap {wrap}");
            });
            cx.simulate_click(above_one, gpui::Modifiers::default());
            editor.read_with(&cx, |state, _| {
                assert_eq!(state.selected_range(), 6..6, "wrap {wrap}");
            });
        }
    }

    #[gpui::test]
    fn bands_and_fold_icons_stand_on_text_rows_only(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        for wrap in [false, true] {
            let (editor, window, _) = spaced_editor(
                cx,
                wrap,
                vec![
                    Spacer::below(0, 2).with_background(gpui::blue()),
                    Spacer::above(2, 1),
                    Spacer::below(2, 1),
                ],
            );
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            cx.update(|window, cx| {
                let icons = record_fold_icons(&editor, cx);
                editor.update(cx, |state, cx| {
                    state.apply_highlighter_fold_candidates(vec![FoldRange::new(2, 4)], cx);
                    state.create_line_decorations_collection(Bands::new(false), cx);
                });
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                let line_height = layout.line_height;
                let start = |line| text_rows(state, line).start;

                // A band for every laid-out line, on its text rows.
                for (ix, (band_top, height)) in layout.row_extents().enumerate() {
                    let line = layout.visible_buffer_lines[ix];
                    assert_eq!(band_top, line_height * start(line));
                    assert_eq!(height, line_height * text_rows(state, line).len());
                }

                // The fold icon of line 2 is on its row, not on the spacer above it.
                let icon = *icons.borrow().first().expect("a fold icon is laid out");
                assert_eq!(row_at(state, icon.center().y), start(2));

                // A spacer's background covers its rows and nothing else.
                let backgrounds: Vec<_> = state.display_map.spacer_backgrounds(0..26).collect();
                assert_eq!(backgrounds, vec![(1..3, gpui::blue())]);
                assert_eq!(start(1), 3);
            });
        }
    }

    #[gpui::test]
    fn ranges_are_laid_out_on_text_rows_only(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        for wrap in [false, true] {
            let (editor, window, _) = spaced_editor(
                cx,
                wrap,
                vec![
                    Spacer::above(0, 1),
                    Spacer::below(1, 2),
                    Spacer::above(2, 1),
                ],
            );
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                // From the middle of line 0 to the middle of line 2: a selection, a
                // search match and a colour box are all laid out this way.
                let end = state.text.line_start_offset(2) + 3;
                let corners =
                    TextElement::<EditorMode>::layout_range_corners(&(1..end), layout).unwrap();
                let rows: Vec<usize> = corners
                    .iter()
                    .map(|corners| (corners.top_left.y / layout.line_height).round() as usize)
                    .collect();
                let expected: Vec<usize> = [0, 1, 2]
                    .into_iter()
                    .flat_map(|line| text_rows(state, line))
                    .collect();
                assert_eq!(rows, expected, "wrap {wrap}");
                assert!(
                    rows.iter()
                        .all(|&row| !state.display_map().is_spacer_row(row))
                );
                assert_eq!(rows[0], 1);
            });
        }
    }

    #[gpui::test]
    fn spacers_beside_a_right_gutter_and_a_left_scroll_bar(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        let (editor, window, _) = spaced_editor(cx, true, vec![Spacer::below(0, 3)]);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let in_text = cx.update(|window, cx| {
            let icons = record_fold_icons(&editor, cx);
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(1, 3)], cx);
                state.set_gutter_side(Side::Right, cx);
                state.set_scrollbar_placement(ScrollbarPlacement::BottomLeft, cx);
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let icon = *icons.borrow().first().expect("a fold icon is laid out");
            assert!(icon.left() > state.input_bounds.left() + layout.text_width);
            assert_eq!(row_at(state, icon.center().y), 4);
            let x = layout.text_origin_x
                + layout.lines[1]
                    .position_for_index(2, layout, false)
                    .unwrap()
                    .x;
            state.last_bounds.unwrap().origin + point(x, layout.line_height * 4.5)
        });
        cx.simulate_click(in_text, gpui::Modifiers::default());
        editor.read_with(&cx, |state, _| {
            assert_eq!(state.selected_range(), 6..6);
        });
    }

    #[gpui::test]
    fn spacers_are_asked_for_when_the_rows_move(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        let (editor, window, held) = spaced_editor(
            cx,
            true,
            vec![
                Spacer::below(1, 2),
                Spacer::below(3, 5),
                Spacer::below(40, 9),
            ],
        );
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 1);
            // Line 40 does not exist.
            assert_eq!(editor.read(cx).display_map.spacer_row_count(), 7);

            // A frame, or a scroll, moves no row.
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(-40.)), cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 1);

            // An edit, a rewrap, a fold and a refresh do. The spacers are placed
            // again at once, before the provider is asked: a line that now wraps
            // to more rows has no spacer inside it.
            editor.update(cx, |state, cx| {
                state.set_cursor_position(Position::new(1, 0), window, cx);
                state.insert("more ".repeat(8), window, cx);
            });
            {
                let state = editor.read(cx);
                assert_eq!(
                    text_rows(state, 1).len(),
                    state.display_map.visible_wrap_row_count_for_buffer_line(1)
                );
                assert!(text_rows(state, 1).len() > 2);
            }
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 2);
            editor.update(cx, |state, cx| state.set_soft_wrap(false, window, cx));
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 3);
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(2, 4)], cx);
                state.display_map.set_folded(2, true);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 4);
            // Line 3 is folded away, and its spacers with it.
            assert_eq!(editor.read(cx).display_map.spacer_row_count(), 2);
            // The same answer leaves the version; cached rows stay valid.
            let version = editor.read(cx).display_map().version();
            editor.update(cx, |state, cx| state.refresh_spacers(cx));
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 5);
            assert_eq!(editor.read(cx).display_map().version(), version);

            // A different one moves it, without asking the provider anew.
            *held.spacers.borrow_mut() = vec![Spacer::below(1, 4)];
            editor.update(cx, |state, cx| state.refresh_spacers(cx));
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            assert_eq!(held.asked.get(), 6);
            assert_ne!(editor.read(cx).display_map().version(), version);
            assert_eq!(editor.read(cx).display_map.spacer_row_count(), 4);
        });
    }

    #[gpui::test]
    fn the_display_map_version_moves_with_the_wrap_width(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"word ".repeat(16), true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
        };
        let read = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let map = editor.read(cx).display_map();
                (map.version(), map.display_row_count())
            })
        };
        draw(&mut cx);
        let (version, rows) = read(&mut cx);
        assert!(rows > 1, "{rows}");

        draw(&mut cx);
        assert_eq!(read(&mut cx), (version, rows));

        cx.simulate_resize(size(px(480.), px(140.)));
        draw(&mut cx);
        let (wider, fewer) = read(&mut cx);
        assert!(fewer < rows, "{fewer} < {rows}");
        assert_ne!(wider, version);
    }

    #[gpui::test]
    fn custom_gutter_gaps_keep_reordered_columns_and_hit_testing_aligned(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "a\n  b\nc", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|_, cx| {
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 1)], cx);
                state.create_line_decorations_collection(Bands::new(true), cx);
            });
        });
        for gap in [px(0.), px(12.), px(24.)] {
            window
                .update(&mut cx, |view, _, cx| {
                    view.1 = Some(gap);
                    cx.notify();
                })
                .unwrap();
            cx.update(|window, cx| {
                for side in [Side::Left, Side::Right] {
                    for order in GUTTER_ORDERS {
                        editor.update(cx, |state, cx| {
                            state.set_gutter_side(side, cx);
                            state.set_gutter_order(order, cx);
                        });
                        window.draw(cx).clear(cx);
                        let state = editor.read(cx);
                        let layout = state.last_layout.as_ref().unwrap();
                        assert_eq!(layout.gutter_gap, gap);
                        assert!(layout.gutter_icon_width > px(0.));
                        let y = state.row_bounds(1).unwrap().center().y;
                        let mut inset = gap;
                        for column in order {
                            let (x, width) = gutter_column(layout, true, column);
                            if width == px(0.) {
                                continue;
                            }
                            let from_text = if side.is_left() {
                                layout.text_origin_x - (x + width)
                            } else {
                                x - layout.text_origin_x - layout.text_width
                            };
                            assert!(
                                (from_text - inset).abs() < px(0.001),
                                "{gap:?} {side:?} {column:?}"
                            );
                            let hit = state
                                .hit_test(point(state.input_bounds.left() + x + width.half(), y))
                                .unwrap();
                            assert_eq!(hit_column(hit), Some(column));
                            assert_eq!(hit.row, Some(1));
                            inset += width;
                        }
                    }
                }
            });
        }
    }

    #[gpui::test]
    fn editor_line_number_gutter_resizes_with_document_lines(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, &"x\n".repeat(8), false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let narrow = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;

            let longer_text = "x\n".repeat(99);
            editor.update(cx, |state, cx| {
                state.set_value(longer_text.as_str(), window, cx)
            });
            window.draw(cx).clear(cx);
            let middle = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;
            assert_eq!(middle, narrow, "one to three digits must share a width");

            let longest_text = "x\n".repeat(999);
            editor.update(cx, |state, cx| {
                state.set_value(longest_text.as_str(), window, cx)
            });
            window.draw(cx).clear(cx);
            let wide = editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width;

            assert!(
                wide > narrow,
                "more line-number digits must widen the gutter"
            );
        });
    }

    #[gpui::test]
    fn geometric_decorations_clip_scrolled_viewport_and_cull_offscreen_ranges(
        cx: &mut TestAppContext,
    ) {
        let text = "abcdefghij\n".repeat(100);
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![
                        RangeDecoration::new(0..text.len()).with_style(RangeDecorationStyle::Fill),
                        RangeDecoration::new(0..text.len()),
                        RangeDecoration::new(0..3),
                        RangeDecoration::new(text.len() - 3..text.len()),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                let height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -height * 40.), cx);
            });
            // Deferred scroll is committed by prepaint and reflected next frame.
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            assert!(layout.visible_range_offset.start > 0);
            assert!(layout.visible_range_offset.end < text.len());
            let all =
                TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout).unwrap();
            let clipped = TextElement::<EditorMode>::layout_range_corners(
                &layout.visible_range_offset,
                layout,
            )
            .unwrap();
            assert_eq!(all, clipped);
            assert!(!all.is_empty());
            assert!(TextElement::<EditorMode>::layout_range_corners(&(0..3), layout).is_none());
            // Also execute the production path building seam, not just the corner helper.
            let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                layout,
                &state.input_bounds,
                window,
                state.input_bounds,
                cx,
            );
            assert_eq!(fills.len(), 1);
            assert_eq!(frames.len(), 1);
        });
    }

    #[gpui::test]
    fn geometric_decorations_use_shaped_wrap_boundaries_and_newline_cells(cx: &mut TestAppContext) {
        let text = "    héllo world héllo world héllo world héllo world\n\nlast";
        let (editor, window) = decoration_editor(cx, text, true);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let first = &layout.lines[0];
            assert!(first.wrapped_lines.len() > 1);
            assert!(first.wrap_indent > px(0.));
            let boundary = first.wrapped_lines[0].len;
            let first_row =
                TextElement::<EditorMode>::layout_range_corners(&(0..boundary), layout).unwrap();
            assert_eq!(
                first_row.len(),
                1,
                "a wrap end must not open the next visual row"
            );
            assert_eq!(first_row[0].top_right.x, first.wrapped_lines[0].width);
            let rest =
                TextElement::<EditorMode>::layout_range_corners(&(boundary..first.len()), layout)
                    .unwrap();
            assert_eq!(rest.len(), first.wrapped_lines.len() - 1);
            assert_eq!(rest[0].top_left.y, layout.visible_top + layout.line_height);
            for (index, corners) in rest.iter().enumerate() {
                assert_eq!(
                    corners.top_right.x,
                    first.wrap_indent + first.wrapped_lines[index + 1].width
                );
                assert_eq!(
                    corners.bottom_left.y - corners.top_left.y,
                    layout.line_height
                );
            }
            let blank_offset = text.find("\n\n").unwrap() + 1;
            let blank = TextElement::<EditorMode>::layout_range_corners(
                &(blank_offset..blank_offset + 1),
                layout,
            )
            .unwrap();
            assert_eq!(blank.len(), 1);
            assert_eq!(
                blank[0].top_right.x - blank[0].top_left.x,
                layout.space_width
            );
            // A later-line decoration cannot paint the first row via saturating_sub.
            let last_offset = text.rfind("last").unwrap();
            let last =
                TextElement::<EditorMode>::layout_range_corners(&(last_offset..text.len()), layout)
                    .unwrap();
            assert_eq!(last.len(), 1);
            assert!(last[0].top_left.y > rest.last().unwrap().top_left.y);
        });
    }

    #[gpui::test]
    fn geometric_decorations_include_crlf_boundaries(cx: &mut TestAppContext) {
        let text = "one\r\ntwo\r\nthree";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![
                        RangeDecoration::new(0..8),
                        RangeDecoration::new(3..5),
                        RangeDecoration::new(4..5),
                        RangeDecoration::new(5..8),
                        RangeDecoration::new(9..10),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            // Shaping retains '\r'; only '\n' needs an additional newline cell.
            assert_eq!(layout.lines[0].len(), "one\r".len());
            assert_eq!(layout.visible_line_byte_offsets, vec![0, 5, 10]);
            let spanning =
                TextElement::<EditorMode>::layout_range_corners(&(0..8), layout).unwrap();
            assert_eq!(spanning.len(), 2);
            for range in [3..5, 4..5, 9..10] {
                let corners =
                    TextElement::<EditorMode>::layout_range_corners(&range, layout).unwrap();
                assert_eq!(corners.len(), 1);
                assert!(corners[0].top_right.x > corners[0].top_left.x);
            }
            let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                layout,
                &state.input_bounds,
                window,
                state.input_bounds,
                cx,
            );
            assert!(fills.is_empty());
            assert_eq!(frames.len(), 5);
        });
    }

    #[gpui::test]
    fn gutter_decorations_reserve_a_strip_and_mark_lines_and_boundaries(cx: &mut TestAppContext) {
        let text = "one\ntwo\nthree\nfour";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let gutter_width = |cx: &App| {
                editor
                    .read(cx)
                    .last_layout
                    .as_ref()
                    .unwrap()
                    .line_number_width
            };
            window.draw(cx).clear(cx);
            let without = gutter_width(cx);
            let collection = editor.update(cx, |state, cx| {
                state.create_gutter_decorations_collection(Vec::new(), cx)
            });
            window.draw(cx).clear(cx);
            assert_eq!(
                gutter_width(cx),
                without + px(3.) + GUTTER_DECORATION_GAP,
                "an empty collection still reserves the strip"
            );

            let two = text.find("two").unwrap();
            let four = text.find("four").unwrap();
            collection.set(
                vec![
                    GutterDecoration::new(two..four).with_color(gpui::red()),
                    GutterDecoration::new(four..four),
                    GutterDecoration::new(text.len()..text.len()),
                ],
                cx,
            );
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                let rows: Vec<_> = state
                    .extras
                    .gutter_decorations(0..usize::MAX)
                    .into_iter()
                    .map(|decoration| {
                        decoration_rows(&state.text, &state.display_map, decoration.range())
                    })
                    .collect();
                // A range ending at a line's start leaves that line alone, and the
                // end of a document without a final newline is below its last line.
                assert_eq!(
                    rows,
                    vec![
                        DecorationRows::Lines {
                            rows: 1..3,
                            folded_start: false
                        },
                        DecorationRows::Boundary(3),
                        DecorationRows::Boundary(4),
                    ]
                );
                let layout = state.last_layout.as_ref().unwrap();
                let line_height = layout.line_height;
                let bounds = state.input_bounds;
                let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
                    bounds.origin.x,
                    &bounds,
                    &bounds,
                    layout,
                    None,
                    cx,
                );
                assert_eq!(
                    marks[0].bounds,
                    Bounds::new(
                        point(bounds.origin.x, bounds.origin.y + line_height),
                        size(px(3.), line_height * 2.)
                    )
                );
                assert_eq!(marks[0].background, gpui::red().into());
                assert_eq!(
                    marks[1].bounds.center().y,
                    bounds.origin.y + line_height * 3.
                );
                assert_eq!(
                    marks[2].bounds.center().y,
                    bounds.origin.y + line_height * 4.
                );
            }

            collection.dispose(cx);
            window.draw(cx).clear(cx);
            assert_eq!(gutter_width(cx), without, "no collection, no strip");
        });
    }

    #[gpui::test]
    fn a_folded_line_shows_its_placeholder_right_after_the_text_and_unfolds_on_click(
        cx: &mut TestAppContext,
    ) {
        let text = "top {\nhidden\n}\nlast";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let drawn = Rc::new(std::cell::RefCell::new(Vec::new()));
        let at = cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                let drawn = drawn.clone();
                let renderer: FoldPlaceholderRenderer = Rc::new(move |line| {
                    drawn.borrow_mut().push(line);
                    div().w(px(20.)).h(px(10.)).into_any_element()
                });
                state.set_fold_placeholder_renderer(Some(renderer), cx);
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
            });
            window.draw(cx).clear(cx);
            assert!(drawn.borrow().is_empty(), "no placeholder for an open fold");

            editor.update(cx, |state, _| state.display_map.set_folded(0, true));
            window.draw(cx).clear(cx);
            assert_eq!(*drawn.borrow(), vec![0]);

            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let line = layout.line(0).unwrap();
            let end = state.input_bounds.origin.x
                + layout.line_number_width
                + line.wrapped_lines[0].width;
            point(
                end + px(10.),
                state.input_bounds.origin.y + layout.line_height.half(),
            )
        });

        // The 10 px placeholder sits in the middle of the row; the row's top
        // edge above it is still text.
        let above = point(at.x, at.y - px(6.));
        cx.simulate_mouse_down(above, MouseButton::Left, gpui::Modifiers::default());
        cx.update(|_, cx| assert!(editor.read(cx).display_map.is_folded_at(0)));
        cx.simulate_mouse_down(at, MouseButton::Left, gpui::Modifiers::default());
        cx.update(|_, cx| assert!(!editor.read(cx).display_map.is_folded_at(0)));
    }

    #[gpui::test]
    fn gutter_decorations_starting_in_a_fold_mark_its_row_and_the_rest(cx: &mut TestAppContext) {
        let text = "top\nhidden one\nhidden two\nend\nlast";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let hidden = 4..text.find("end").unwrap();
            let into_end = 4..text.find("last").unwrap();
            let boundary = text.find("hidden two").unwrap();
            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
                state.display_map.set_folded(0, true);
                state.create_gutter_decorations_collection(
                    vec![
                        GutterDecoration::new(hidden)
                            .with_color(gpui::red())
                            .with_folded_color(gpui::blue()),
                        GutterDecoration::new(into_end)
                            .with_color(gpui::red())
                            .with_folded_color(gpui::blue()),
                        GutterDecoration::new(boundary..boundary),
                        GutterDecoration::new(0..text.len()),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let rows: Vec<_> = state
                .extras
                .gutter_decorations(0..usize::MAX)
                .into_iter()
                .map(|decoration| {
                    decoration_rows(&state.text, &state.display_map, decoration.range())
                })
                .collect();
            // Rows 0, 1 and 2 show "top" (the fold), "end" and "last".
            let lines =
                |rows: Range<usize>, folded_start| DecorationRows::Lines { rows, folded_start };
            assert_eq!(
                rows,
                vec![
                    lines(0..1, true),
                    lines(0..2, true),
                    lines(0..1, true),
                    lines(0..3, false),
                ]
            );
            let layout = state.last_layout.as_ref().unwrap();
            let line_height = layout.line_height;
            let bounds = state.input_bounds;
            let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
                bounds.origin.x,
                &bounds,
                &bounds,
                layout,
                None,
                cx,
            );
            let colors: Vec<_> = marks.iter().map(|mark| mark.background).collect();
            assert_eq!(
                colors[..3],
                [gpui::blue().into(), gpui::blue().into(), gpui::red().into()],
                "the fold's row takes the folded color and the rest of the range its own"
            );
            assert_eq!(marks[0].bounds.size.height, line_height);
            assert_eq!(marks[2].bounds.top(), bounds.origin.y + line_height);
            assert_eq!(marks[2].bounds.size.height, line_height);
        });
    }

    #[gpui::test]
    fn gutter_decorations_only_lay_out_the_visible_rows(cx: &mut TestAppContext) {
        let text = "x\n".repeat(100);
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let line = |n: usize| n * 2;
            editor.update(cx, |state, cx| {
                let mut decorations: Vec<_> = (0..100)
                    .map(|n| GutterDecoration::new(line(n)..line(n + 1)))
                    .collect();
                decorations.push(GutterDecoration::new(line(40)..line(40)));
                state.create_gutter_decorations_collection(decorations, cx);
            });
            window.draw(cx).clear(cx);
            editor.update(cx, |state, cx| {
                let height = state.last_layout.as_ref().unwrap().line_height;
                state.set_scroll_offset(point(px(0.), -height * 40.), cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            assert_eq!(layout.visible_range.start, 40);
            let span = visible_buffer_span(&state.text, &state.display_map, &layout.visible_range);
            let found = state.extras.gutter_decorations(span.start..span.end + 1);
            assert!(found.len() < 20, "queried {} of 101 marks", found.len());
            assert!(
                found
                    .iter()
                    .any(|decoration| decoration.range() == &(line(40)..line(40))),
                "a boundary at the first visible line's start is found"
            );
            assert!(
                found
                    .iter()
                    .all(|decoration| decoration.range().start >= line(39))
            );

            // Prepaint keeps `bounds.origin.y` unscrolled and translates rows via `display_row_y`.
            let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
                state.input_bounds.origin.x,
                &state.input_bounds,
                &state.input_bounds,
                layout,
                None,
                cx,
            );
            assert!(!marks.is_empty() && marks.len() <= found.len());
            assert!(marks.iter().all(|mark| {
                mark.bounds.bottom() >= state.input_bounds.top()
                    && mark.bounds.top() <= state.input_bounds.bottom()
            }));
        });
    }

    #[gpui::test]
    fn default_decoration_collections_address_no_editor(cx: &mut TestAppContext) {
        assert_eq!(GutterDecoration::default().range(), &(0..0));
        assert_eq!(
            OverviewRulerDecoration::default().lane(),
            OverviewRulerLane::Center
        );
        cx.update(|cx| {
            let gutter = GutterDecorationCollection::default();
            gutter.set(vec![GutterDecoration::new(0..1)], cx);
            gutter.append(vec![GutterDecoration::new(1..2)], cx);
            assert!(gutter.get_ranges(cx).is_empty());
            gutter.clear(cx);
            gutter.dispose(cx);

            let ruler = OverviewRulerDecorationCollection::default();
            ruler.set(vec![OverviewRulerDecoration::new(0..1)], cx);
            assert!(ruler.get_ranges(cx).is_empty());
            ruler.dispose(cx);
        });
    }

    #[gpui::test]
    fn overview_ruler_marks_follow_the_content_height_and_merge(cx: &mut TestAppContext) {
        let text = "x\n".repeat(99) + "x";
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let line = |n: usize| n * 2;
            let (green, red, blue) = (gpui::green(), gpui::red(), gpui::blue());
            editor.update(cx, |state, cx| {
                state.create_overview_ruler_decorations_collection(
                    vec![
                        OverviewRulerDecoration::new(line(0)..line(50))
                            .with_lane(OverviewRulerLane::Left)
                            .with_color(green),
                        OverviewRulerDecoration::new(line(80)..line(80))
                            .with_lane(OverviewRulerLane::Left)
                            .with_color(red),
                        OverviewRulerDecoration::new(line(50)..line(60))
                            .with_lane(OverviewRulerLane::Left)
                            .with_color(green),
                        OverviewRulerDecoration::new(line(10)..line(11)).with_color(blue),
                    ],
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let snapshot = state.editor_scrollbar_snapshot.get().unwrap();
            let layout = &snapshot.layout;
            let content_height = layout.scroll_size.height + layout.bounds.size.height
                - layout.scroll_viewport_size.height;
            assert!(content_height > layout.bounds.size.height);
            let y = |row: usize| {
                layout.bounds.top()
                    + (snapshot.padding_top + snapshot.line_height * row as f32)
                        * (layout.bounds.size.height / content_height)
            };
            let track_left = layout.bounds.right() - Scrollbar::width();
            let third = Scrollbar::width() / 3.;

            let marks = layout_overview_ruler(state, &snapshot, Scrollbar::width());
            assert_eq!(marks.len(), 3, "touching marks of one color merge");
            // Left lane, in document order: the merged run, then the boundary.
            assert_eq!(
                marks[0].bounds,
                Bounds::new(point(track_left, y(0)), size(third, y(60) - y(0)))
            );
            assert_eq!(marks[0].background, green.into());
            assert_eq!(marks[1].bounds.size.height, MIN_OVERVIEW_RULER_MARK_HEIGHT);
            assert!((marks[1].bounds.center().y - y(80)).abs() < px(0.01));
            assert_eq!(marks[1].background, red.into());
            // The center lane is the default.
            assert_eq!(marks[2].bounds.left(), track_left + third);
            assert_eq!(marks[2].bounds.size.height, MIN_OVERVIEW_RULER_MARK_HEIGHT);

            // A wider themed track moves and widens the lanes with it.
            let wide = layout_overview_ruler(state, &snapshot, px(21.));
            assert_eq!(wide[0].bounds.left(), layout.bounds.right() - px(21.));
            assert_eq!(wide[0].bounds.size.width, px(7.));
        });
    }

    #[gpui::test]
    fn overview_ruler_marks_follow_a_left_scrollbar(cx: &mut TestAppContext) {
        let text = "x\n".repeat(99) + "x";
        let (editor, window) = decoration_editor(cx, &text, false);
        let presented = Rc::new(std::cell::Cell::new(None));
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                state.create_overview_ruler_decorations_collection(
                    vec![
                        OverviewRulerDecoration::new(0..10)
                            .with_lane(OverviewRulerLane::Left)
                            .with_color(gpui::green()),
                    ],
                    cx,
                );
                state.set_scrollbar_placement(ScrollbarPlacement::BottomLeft, cx);
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let snapshot = state.editor_scrollbar_snapshot.get().unwrap();
            let marks = layout_overview_ruler(state, &snapshot, Scrollbar::width());
            assert_eq!(marks.len(), 1);
            assert_eq!(marks[0].bounds.left(), snapshot.layout.bounds.left());
            assert_eq!(marks[0].bounds.size.width, Scrollbar::width() / 3.);

            editor.update(cx, |state, _| {
                let presented = presented.clone();
                state.set_scrollbar_renderer(Some(Rc::new(move |context, _, _| {
                    presented.set(Some(context.placement()));
                    Scrollbar::vertical(&context).into_any_element()
                })));
            });
            window.draw(cx).clear(cx);
        });
        assert_eq!(presented.get(), Some(ScrollbarPlacement::BottomLeft));
    }

    #[gpui::test]
    fn overview_ruler_marks_follow_edits_folds_and_new_decorations(cx: &mut TestAppContext) {
        let text = "x\n".repeat(99) + "x";
        let (editor, window) = decoration_editor(cx, &text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let line = |n: usize| n * 2;
            let ruler = editor.update(cx, |state, cx| {
                state.create_overview_ruler_decorations_collection(
                    vec![OverviewRulerDecoration::new(line(50)..line(51))],
                    cx,
                )
            });
            let top = |window: &mut Window, cx: &mut App| {
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let snapshot = state.editor_scrollbar_snapshot.get().unwrap();
                let marks = layout_overview_ruler(state, &snapshot, Scrollbar::width());
                assert_eq!(marks.len(), 1);
                marks[0].bounds.top()
            };
            let start = top(window, cx);
            assert_eq!(top(window, cx), start, "nothing changed, nothing moves");

            editor.update(cx, |state, cx| {
                state.replace_text_in_range(Some(0..0), &"y\n".repeat(10), window, cx)
            });
            let edited = top(window, cx);
            assert!(
                edited > start,
                "ten lines inserted above move the mark down"
            );

            editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 30)], cx);
                state.display_map.set_folded(0, true);
                cx.notify();
            });
            let folded = top(window, cx);
            assert!(folded < edited, "folding rows above moves the mark up");

            ruler.set(vec![OverviewRulerDecoration::new(line(90)..line(91))], cx);
            assert!(
                top(window, cx) > folded,
                "new decorations replace the old marks"
            );
        });
    }

    #[gpui::test]
    fn geometric_decorations_project_folds_without_changing_tracked_ranges(
        cx: &mut TestAppContext,
    ) {
        let text = "top\nhidden one\nhidden two\nend\nlast";
        let (editor, window) = decoration_editor(cx, text, false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let hidden = 4..text.find("end").unwrap();
            let collection = editor.update(cx, |state, cx| {
                state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
                state.display_map.set_folded(0, true);
                state.create_range_decorations_collection(
                    vec![RangeDecoration::new(hidden.clone())],
                    cx,
                )
            });
            window.draw(cx).clear(cx);
            {
                let state = editor.read(cx);
                let layout = state.last_layout.as_ref().unwrap();
                assert_eq!(layout.visible_buffer_lines, vec![0, 3, 4]);
                assert!(TextElement::<EditorMode>::layout_range_corners(&hidden, layout).is_none());
                let (_, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                    layout,
                    &state.input_bounds,
                    window,
                    state.input_bounds,
                    cx,
                );
                assert!(frames.is_empty());
                let spanning =
                    TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout)
                        .unwrap();
                assert_eq!(spanning.len(), 3);
                assert_eq!(spanning[1].top_left.y, spanning[0].bottom_left.y);
            }
            assert_eq!(collection.get_ranges(cx), vec![hidden.clone()]);
            editor.update(cx, |state, cx| {
                state.display_map.set_folded(0, false);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            let revealed =
                TextElement::<EditorMode>::layout_range_corners(&hidden, layout).unwrap();
            assert_eq!(revealed.len(), 2);
            assert_eq!(collection.get_ranges(cx), vec![hidden]);
        });
    }

    #[gpui::test]
    fn geometric_decorations_track_edits_history_replacement_and_owner_lifetime(
        cx: &mut TestAppContext,
    ) {
        let (editor, window) = decoration_editor(cx, "abc def", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let (first, second) = editor.update(cx, |state, cx| {
                (
                    state.create_range_decorations_collection(vec![RangeDecoration::new(4..7)], cx),
                    state.create_range_decorations_collection(vec![RangeDecoration::new(0..3)], cx),
                )
            });
            editor.update(cx, |state, cx| {
                state.set_selected_range(0..0, cx);
                state.replace_text_in_range(None, "\n", window, cx);
            });
            assert_eq!(first.get_ranges(cx), vec![5..8]);
            editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
            assert_eq!(first.get_ranges(cx), vec![4..7]);
            editor.update(cx, |state, cx| state.redo(&Redo, window, cx));
            assert_eq!(first.get_ranges(cx), vec![5..8]);
            first.clear(cx);
            assert_eq!(second.get_ranges(cx), vec![1..4]);
            first.append(vec![RangeDecoration::new(5..8)], cx);
            editor.update(cx, |state, cx| state.replace_all("formatted", window, cx));
            assert_eq!(first.get_ranges(cx), vec![0..9]);
            editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
            // Annotations are transformed, not snapshotted in undo history.
            assert_eq!(first.get_ranges(cx), vec![0..8]);
            editor.update(cx, |state, cx| state.set_value("new", window, cx));
            assert_eq!(first.get_ranges(cx), vec![0..3]);
            let clone = first.clone();
            first.dispose(cx);
            clone.append(vec![RangeDecoration::new(0..1)], cx);
            assert!(clone.get_ranges(cx).is_empty());
            assert_eq!(second.get_ranges(cx), vec![0..3]);
            editor.update(cx, |state, cx| state.set_value("", window, cx));
            assert!(second.get_ranges(cx).is_empty());
            window.draw(cx).clear(cx);
        });
    }

    #[test]
    fn frame_outline_is_continuous_across_different_line_widths() {
        let corners = [
            Corners {
                top_left: point(px(2.), px(0.)),
                top_right: point(px(20.), px(0.)),
                bottom_left: point(px(2.), px(10.)),
                bottom_right: point(px(20.), px(10.)),
            },
            Corners {
                top_left: point(px(0.), px(10.)),
                top_right: point(px(12.), px(10.)),
                bottom_left: point(px(0.), px(20.)),
                bottom_right: point(px(12.), px(20.)),
            },
        ];

        assert_eq!(
            frame_outline_points(&corners),
            vec![
                point(px(2.), px(0.)),
                point(px(20.), px(0.)),
                point(px(20.), px(10.)),
                point(px(12.), px(10.)),
                point(px(12.), px(20.)),
                point(px(0.), px(20.)),
                point(px(0.), px(10.)),
                point(px(2.), px(10.)),
                point(px(2.), px(0.)),
            ]
        );
    }

    #[test]
    fn frame_outline_keeps_horizontal_space_between_the_stroke_and_text() {
        let corners = [Corners {
            top_left: point(px(2.), px(0.)),
            top_right: point(px(20.), px(0.)),
            bottom_left: point(px(2.), px(10.)),
            bottom_right: point(px(20.), px(10.)),
        }];

        assert_eq!(
            pad_frame_corners(&corners, px(1.)),
            vec![Corners {
                top_left: point(px(1.), px(0.)),
                top_right: point(px(21.), px(0.)),
                bottom_left: point(px(1.), px(10.)),
                bottom_right: point(px(21.), px(10.)),
            }]
        );

        let points = frame_outline_points(&corners);
        assert_eq!(points.first(), points.last());
    }

    #[test]
    fn frame_outline_stroke_is_aligned_to_physical_pixels_at_each_scale_factor() {
        let points = vec![point(px(0.2), px(1.8)), point(px(10.7), px(20.3))];

        for (scale_factor, expected_width, expected_points) in [
            (
                1.,
                px(1.),
                vec![point(px(0.5), px(1.5)), point(px(10.5), px(20.5))],
            ),
            (
                1.5,
                px(2. / 3.),
                vec![
                    point(px(1. / 3.), px(5. / 3.)),
                    point(px(11.), px(61. / 3.)),
                ],
            ),
            (
                2.,
                px(1.),
                vec![point(px(0.), px(2.)), point(px(10.5), px(20.5))],
            ),
        ] {
            let (width, snapped) = snap_frame_outline(&points, px(1.), scale_factor);
            assert_eq!(width, expected_width);
            assert_eq!(snapped, expected_points);
        }
    }

    #[test]
    fn frame_outline_keeps_its_vertical_edges_inside_the_content_mask() {
        let points = vec![
            point(px(9.5), px(2.5)),
            point(px(20.5), px(2.5)),
            point(px(20.5), px(10.5)),
            point(px(9.5), px(10.5)),
            point(px(9.5), px(2.5)),
        ];
        let mask = Bounds::new(point(px(10.), px(0.)), size(px(10.), px(20.)));

        assert_eq!(
            clamp_frame_to_content_mask(points, px(1.), mask),
            vec![
                point(px(10.5), px(2.5)),
                point(px(19.5), px(2.5)),
                point(px(19.5), px(10.5)),
                point(px(10.5), px(10.5)),
                point(px(10.5), px(2.5)),
            ]
        );
    }

    #[test]
    fn test_plain_text_decorations_include_unstyled_gaps() {
        let decoration = HighlightStyle {
            background_color: Some(gpui::red()),
            ..Default::default()
        };
        let styles = compose_decorations(Vec::new(), [(2..5, decoration)], 0..10).unwrap();

        assert_eq!(
            styles
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![0..2, 2..5, 5..10]
        );
        assert_eq!(styles[0].1, HighlightStyle::default());
        assert_eq!(styles[1].1.background_color, Some(gpui::red()));
        assert_eq!(styles[2].1, HighlightStyle::default());
    }

    #[test]
    fn test_first_decoration_collection_has_precedence() {
        let first = [TextDecoration::new(
            0..4,
            HighlightStyle {
                background_color: Some(gpui::red()),
                ..Default::default()
            },
        )];
        let second = [TextDecoration::new(
            0..4,
            HighlightStyle {
                background_color: Some(gpui::blue()),
                ..Default::default()
            },
        )];

        let styles =
            compose_decoration_collections(Vec::new(), [&first[..], &second[..]], 0..4).unwrap();

        assert_eq!(styles.len(), 1);
        assert_eq!(styles[0].1.background_color, Some(gpui::red()));
    }

    #[test]
    fn test_decorations_override_syntax_highlights() {
        let syntax = vec![(
            0..8,
            HighlightStyle {
                color: Some(gpui::blue()),
                ..Default::default()
            },
        )];
        let decoration = HighlightStyle {
            color: Some(gpui::red()),
            font_style: Some(gpui::FontStyle::Italic),
            ..Default::default()
        };

        let styles = compose_decorations(syntax, [(2..6, decoration)], 0..8).unwrap();

        assert_eq!(styles[1].0, 2..6);
        assert_eq!(styles[1].1.color, Some(gpui::red()));
        assert_eq!(styles[1].1.font_style, Some(gpui::FontStyle::Italic));
    }

    #[test]
    fn later_highlight_layer_wins_over_earlier_one() {
        let syntax = HighlightStyle {
            color: Some(gpui::blue()),
            font_weight: Some(gpui::FontWeight::BOLD),
            ..Default::default()
        };
        let decoration = HighlightStyle {
            color: Some(gpui::red()),
            ..Default::default()
        };

        let styles = combine_highlights([(0..8, syntax)], [(2..6, decoration)]);

        assert_eq!(styles.len(), 3);
        assert_eq!(styles[0], (0..2, syntax));
        assert_eq!(styles[1].0, 2..6);
        assert_eq!(styles[1].1.color, Some(gpui::red()));
        assert_eq!(styles[1].1.font_weight, Some(gpui::FontWeight::BOLD));
        assert_eq!(styles[2], (6..8, syntax));

        // Precedence follows the order layers are passed in, not where a
        // layer starts: the later, wider layer wins over the earlier one.
        let wider = HighlightStyle {
            color: Some(gpui::green()),
            ..Default::default()
        };
        let styles = combine_highlights([], [(2..6, decoration), (0..8, wider)]);
        assert!(
            styles
                .iter()
                .all(|(_, style)| style.color == Some(gpui::green()))
        );
    }

    #[test]
    fn decoration_color_is_stable_across_compositions() {
        // Each syntax run contributes an active style id, so the ids in a
        // composition change with the number of runs before the decoration.
        // GPUI folds those ids from a `HashSet`; with a syntax color and a
        // decoration color over the same bytes, the winner depends on hash
        // order. Varying the run count changes the active id pair, and an
        // identical composition must always produce the same color.
        let syntax_style = HighlightStyle {
            color: Some(gpui::blue()),
            ..Default::default()
        };
        let decoration = HighlightStyle {
            color: Some(gpui::red()),
            ..Default::default()
        };

        for run_count in 1..=512 {
            let syntax = (0..run_count)
                .map(|ix| (ix..ix + 1, syntax_style))
                .collect::<Vec<_>>();
            let decorated_at = run_count - 1;
            let styles = compose_decorations(
                syntax,
                [(decorated_at..decorated_at + 1, decoration)],
                0..run_count,
            )
            .unwrap();
            let decorated = styles
                .iter()
                .find(|(range, _)| range.contains(&decorated_at))
                .expect("decorated run");
            assert_eq!(
                decorated.1.color,
                Some(gpui::red()),
                "run_count = {run_count}"
            );
        }
    }

    #[test]
    fn test_editor_scrollbar_layout_uses_current_scroll_size() {
        let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));
        let paddings = Edges {
            top: px(2.),
            right: px(3.),
            bottom: px(5.),
            left: px(7.),
        };

        let layout = EditorScrollbarLayout::new(
            input_bounds,
            px(40.),
            size(px(1000.), px(200.)),
            paddings,
            ScrollbarPlacement::BottomRight,
        );

        assert_eq!(
            layout.bounds,
            Bounds::new(point(px(51.), px(18.)), size(px(262.), px(87.)))
        );
        assert_eq!(layout.scroll_size, size(px(972.), px(200.)));
        assert_eq!(layout.scroll_viewport_size, size(px(262.), px(80.)));

        let layout_without_gutter = EditorScrollbarLayout::new(
            input_bounds,
            px(0.),
            size(px(500.), px(120.)),
            paddings,
            ScrollbarPlacement::BottomRight,
        );

        assert_eq!(
            layout_without_gutter.bounds,
            Bounds::new(point(px(10.), px(18.)), size(px(303.), px(87.)))
        );
        assert_eq!(layout_without_gutter.scroll_size, size(px(513.), px(120.)));
        assert_eq!(
            layout_without_gutter.scroll_viewport_size,
            size(px(303.), px(80.))
        );
    }

    #[test]
    fn test_editor_scrollbar_layout_on_the_left_covers_the_gutter() {
        let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));
        let paddings = Edges {
            top: px(2.),
            right: px(3.),
            bottom: px(5.),
            left: px(7.),
        };

        let layout = EditorScrollbarLayout::new(
            input_bounds,
            px(40.),
            size(px(1000.), px(200.)),
            paddings,
            ScrollbarPlacement::BottomLeft,
        );

        assert_eq!(
            layout.bounds,
            Bounds::new(point(px(3.), px(18.)), size(px(310.), px(87.)))
        );
        assert_eq!(layout.scroll_size, size(px(1020.), px(200.)));
        assert_eq!(
            EditorScrollbarLayout::new(
                input_bounds,
                px(40.),
                size(px(1000.), px(200.)),
                paddings,
                ScrollbarPlacement::TopLeft,
            ),
            layout
        );
    }

    #[test]
    fn test_editor_gutter_covers_the_complete_fixed_column() {
        let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));

        assert_eq!(
            editor_gutter_bounds(
                input_bounds,
                px(48.),
                px(16.),
                Edges {
                    top: px(2.),
                    right: px(3.),
                    bottom: px(5.),
                    left: px(7.),
                },
                Side::Left,
            ),
            Bounds::new(point(px(3.), px(18.)), size(px(55.), px(103.)))
        );
        assert_eq!(
            editor_gutter_bounds(
                input_bounds,
                px(48.),
                px(16.),
                Edges {
                    top: px(2.),
                    right: px(3.),
                    bottom: px(5.),
                    left: px(7.),
                },
                Side::Right,
            ),
            Bounds::new(point(px(262.), px(18.)), size(px(51.), px(103.)))
        );
    }

    #[test]
    fn test_vertical_scroll_offset_is_clamped_to_current_viewport() {
        assert_eq!(
            clamp_vertical_scroll_offset(px(-260.), px(340.), px(160.)),
            px(-180.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(-40.), px(340.), px(160.)),
            px(-40.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(20.), px(340.), px(160.)),
            px(0.)
        );
        assert_eq!(
            clamp_vertical_scroll_offset(px(-40.), px(100.), px(160.)),
            px(0.)
        );
    }

    #[test]
    fn test_runs_for_range() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        // use hello this-is-test
        let runs = vec![
            // use
            TextRun {
                len: 3,
                ..run.clone()
            },
            // \s
            TextRun {
                len: 1,
                ..run.clone()
            },
            // hello
            TextRun {
                len: 5,
                ..run.clone()
            },
            // \s
            TextRun {
                len: 1,
                ..run.clone()
            },
            // this-is-test
            TextRun { len: 12, ..run },
        ];

        #[track_caller]
        fn assert_runs(actual: Vec<TextRun>, expected: &[usize]) {
            let left = actual.iter().map(|run| run.len).collect::<Vec<_>>();
            assert_eq!(left, expected);
        }

        assert_runs(runs_for_range(&runs, 0, &(0..0)), &[]);
        assert_runs(runs_for_range(&runs, 0, &(0..100)), &[3, 1, 5, 1, 12]);

        assert_runs(runs_for_range(&runs, 0, &(0..6)), &[3, 1, 2]);
        assert_runs(runs_for_range(&runs, 0, &(1..6)), &[2, 1, 2]);
        assert_runs(runs_for_range(&runs, 0, &(3..10)), &[1, 5, 1]);
        assert_runs(runs_for_range(&runs, 0, &(5..8)), &[3]);
        assert_runs(runs_for_range(&runs, 3, &(0..3)), &[1, 2]);
        assert_runs(runs_for_range(&runs, 3, &(2..10)), &[4, 1, 3]);
        assert_runs(runs_for_range(&runs, 9, &(0..8)), &[1, 7]);
    }

    #[test]
    fn indexed_runs_match_a_scan_from_the_first_run() {
        let lens = [3, 0, 1, 5, 0, 0, 1, 12, 7, 0, 2];
        let runs: Vec<TextRun> = lens
            .iter()
            .map(|&len| TextRun {
                len,
                font: gpui::font(".SystemUIFont"),
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            })
            .collect();
        let total: usize = lens.iter().sum();
        let index = RunIndex::new(&runs);
        let lens = |runs: Vec<TextRun>| runs.iter().map(|run| run.len).collect::<Vec<_>>();
        for line_offset in 0..=total {
            for start in 0..=total + 2 {
                for end in start..=total + 2 {
                    assert_eq!(
                        lens(index.runs_for_range(line_offset, &(start..end))),
                        lens(runs_for_range(&runs, line_offset, &(start..end))),
                        "offset {line_offset}, range {start}..{end}"
                    );
                }
            }
        }
        assert!(RunIndex::new(&[]).runs_for_range(4, &(0..3)).is_empty());
    }

    #[test]
    fn test_split_runs_preserve_ime_underline_across_highlight_boundaries() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };

        let runs = [0..4, 4..10]
            .into_iter()
            .flat_map(|range| {
                split_run_for_ime_underline(
                    TextStyle::default().to_run(range.len()),
                    range,
                    Some(2..7),
                    Some(underline),
                )
            })
            .collect::<Vec<_>>();

        assert_eq!(
            runs.iter()
                .map(|run| (run.len, run.underline.is_some()))
                .collect::<Vec<_>>(),
            vec![(2, false), (2, true), (3, true), (3, false)]
        );
    }

    #[test]
    fn test_split_run_applies_ime_underline_without_highlighting() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };

        let runs = split_run_for_ime_underline(
            TextStyle::default().to_run(10),
            0..10,
            Some(2..7),
            Some(underline),
        );

        assert_eq!(
            runs.iter()
                .map(|run| (run.len, run.underline.is_some()))
                .collect::<Vec<_>>(),
            vec![(2, false), (5, true), (3, false)]
        );
        assert!(
            split_run_for_ime_underline(TextStyle::default().to_run(0), 0..0, None, None)
                .is_empty()
        );
    }

    #[test]
    fn test_masked_ime_underline_splits_on_mask_char_boundaries() {
        let underline = UnderlineStyle {
            thickness: px(1.),
            color: Some(gpui::black()),
            wavy: false,
        };
        let text = Rope::from("abcdef");
        let mask_len = MASK_CHAR.len_utf8();

        assert_eq!(
            ime_marked_display_range(&text, Some(4..6), false),
            Some(4..6)
        );
        assert_eq!(ime_marked_display_range(&text, None, true), None);
        assert_eq!(
            ime_marked_display_range(&text, Some(4..6), true),
            Some(4 * mask_len..6 * mask_len)
        );

        let display_text = MASK_CHAR.to_string().repeat(text.chars().count());
        let runs = split_run_for_ime_underline(
            TextStyle::default().to_run(display_text.len()),
            0..display_text.len(),
            ime_marked_display_range(&text, Some(4..6), true),
            Some(underline),
        );

        let mut offset = 0;
        for run in &runs {
            assert!(display_text.is_char_boundary(offset));
            offset += run.len;
        }
        assert_eq!(offset, display_text.len());
    }

    #[test]
    fn test_placeholder_line_runs() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs = vec![
            TextRun {
                len: 2,
                ..run.clone()
            },
            TextRun {
                len: 2,
                ..run.clone()
            },
            TextRun { len: 1, ..run },
        ];

        let placeholder_runs = placeholder_line_runs("ab\n\nc", &runs);

        let lines = placeholder_runs
            .iter()
            .map(|(line, _)| *line)
            .collect::<Vec<_>>();
        assert_eq!(lines, vec!["ab", "", "c"]);

        let run_lengths = placeholder_runs
            .iter()
            .map(|(_, line_runs)| line_runs.iter().map(|run| run.len).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(run_lengths, vec![vec![2], vec![], vec![1]]);
    }

    #[test]
    fn test_align_runs_to_char_boundaries() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::blue(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = |lens: &[usize]| {
            lens.iter()
                .map(|&len| TextRun { len, ..run.clone() })
                .collect::<Vec<_>>()
        };
        let lens = |runs: &[TextRun]| runs.iter().map(|run| run.len).collect::<Vec<_>>();

        // "你好，世界" is 15 bytes; boundaries at 0, 3, 6, 9, 12, 15.
        let text = "你好，世界";

        // Aligned runs pass through untouched.
        assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 12])), None);

        // A mid-char boundary (4) snaps up to the next boundary (6).
        let aligned = align_runs_to_char_boundaries(text, &runs(&[4, 11])).unwrap();
        assert_eq!(lens(&aligned), vec![6, 9]);

        // Several boundaries inside the same char collapse into one run.
        let aligned = align_runs_to_char_boundaries(text, &runs(&[1, 1, 13])).unwrap();
        assert_eq!(lens(&aligned), vec![3, 12]);

        // Overshooting runs are capped at the text length.
        let aligned = align_runs_to_char_boundaries(text, &runs(&[3, 20])).unwrap();
        assert_eq!(lens(&aligned), vec![3, 12]);

        // Undershooting runs keep the shortfall (the tail is left unshaped,
        // matching `runs_for_range` clipping).
        assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 3])), None);
    }

    #[test]
    fn test_clip_styles_to_ranges() {
        let style = HighlightStyle::default();
        let styles = vec![(0..4, style), (4..10, style), (12..20, style)];

        // Ranges with a gap (a folded region) drop the gap coverage and split
        // styles that span a range edge.
        let clipped = clip_styles_to_ranges(styles.clone(), &[2..6, 14..18]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![2..4, 4..6, 14..18]
        );

        // Styles fully inside the ranges are unchanged.
        let clipped = clip_styles_to_ranges(styles.clone(), &[0..20]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![0..4, 4..10, 12..20]
        );

        // A single style spanning several ranges splits into one piece per range.
        let clipped = clip_styles_to_ranges(vec![(0..30, style)], &[5..10, 20..25]);
        assert_eq!(
            clipped
                .iter()
                .map(|(range, _)| range.clone())
                .collect::<Vec<_>>(),
            vec![5..10, 20..25]
        );

        assert!(clip_styles_to_ranges(styles, &[]).is_empty());
    }

    #[test]
    fn test_split_runs_by_bg_segments() {
        let run = TextRun {
            len: 0,
            font: gpui::font(".SystemUIFont"),
            color: gpui::blue(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let runs = vec![
            TextRun {
                len: 5,
                ..run.clone()
            },
            TextRun {
                len: 7,
                ..run.clone()
            },
            TextRun { len: 24, ..run },
        ];

        let bg_segments = vec![(8..12, gpui::red()), (12..18, gpui::blue())];
        let result = split_runs_by_bg_segments(5, &runs, &bg_segments);
        assert_eq!(
            result.iter().map(|run| run.len).collect::<Vec<_>>(),
            vec![3, 2, 2, 5, 1, 23]
        );
        assert_eq!(result[0].color, gpui::blue());
        assert_eq!(result[1].color, gpui::black());
        assert_eq!(result[2].color, gpui::black());
        assert_eq!(result[3].color, gpui::black());
        assert_eq!(result[4].color, gpui::black());
        assert_eq!(result[5].color, gpui::blue());
    }

    #[test]
    fn test_empty_bottom_height_outside_code_editor() {
        // Single-line / plain-text / auto-grow modes never reserve empty
        // bottom space, regardless of any override.
        for override_rows in [None, Some(0), Some(3), Some(99)] {
            assert_eq!(
                empty_bottom_height(false, override_rows, px(800.), px(20.)),
                px(0.),
            );
        }
    }

    #[test]
    fn test_empty_bottom_height_code_editor_default() {
        // `None`: roughly half the viewport, floored at
        // `BOTTOM_MARGIN_ROWS * line_height` so the empty area never
        // collapses to "less than a few lines" on tiny viewports.
        let line_height = px(20.);

        // Viewport much taller than the floor → half-viewport wins.
        assert_eq!(
            empty_bottom_height(true, None, px(800.), line_height),
            px(400.),
        );

        // Viewport shorter than 2 × floor → floor wins.
        let floor = BOTTOM_MARGIN_ROWS * line_height;
        assert_eq!(empty_bottom_height(true, None, px(40.), line_height), floor);
    }

    #[test]
    fn test_empty_bottom_height_explicit_row_count() {
        // `Some(n)`: exactly `n` line-heights. Caller fully controls
        // the trailing empty space; viewport size doesn't amplify it.
        let line_height = px(20.);

        for rows in [0_usize, 1, 3, 8, 64] {
            let expected = rows as f32 * line_height;
            assert_eq!(
                empty_bottom_height(true, Some(rows), px(800.), line_height),
                expected,
            );
            // Tiny viewport: still exactly `n × line_height`, no floor
            // applied when caller supplied an explicit count.
            assert_eq!(
                empty_bottom_height(true, Some(rows), px(20.), line_height),
                expected,
            );
        }
    }

    #[test]
    fn row_reveal_contains_the_whole_row_and_has_a_stable_offset() {
        let line_height = px(20.);
        let row_top = px(1000.);
        for viewport_height in [px(20.), px(30.), px(600.)] {
            for auto_grow in [false, true] {
                for surrounding in [None, Some(0), Some(50)] {
                    let padding = cursor_surrounding_padding(
                        auto_grow,
                        surrounding,
                        viewport_visible_lines(viewport_height, line_height),
                        line_height,
                    );
                    for previous in [px(-1500.), px(-1000.), px(0.)] {
                        let offset =
                            reveal_row(previous, row_top, line_height, viewport_height, padding);
                        assert!(row_top + offset >= px(0.));
                        assert!(row_top + offset + line_height <= viewport_height);
                        assert_eq!(
                            reveal_row(offset, row_top, line_height, viewport_height, padding),
                            offset,
                            "unchanged caret must not oscillate",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn undersized_row_reveal_aligns_the_start_without_oscillating() {
        let offset = reveal_row(px(0.), px(80.), px(20.), px(10.), px(60.));
        assert_eq!(px(80.) + offset, px(0.));
        assert_eq!(
            reveal_row(offset, px(80.), px(20.), px(10.), px(60.)),
            offset
        );
    }

    #[test]
    fn large_line_count_coordinates_stay_aligned_past_f32_cliff() {
        for line_height in [px(22.5), px(23.0)] {
            let line_height_f64 = f64::from(f32::from(line_height));
            let viewport_height_f64 = 700.0_f64;
            for target_row in [
                729_461_usize,
                5_835_553,
                5_835_554,
                8_034_423,
                9_101_078,
                25_000_000,
            ] {
                let total_rows = target_row + 500;
                let scroll_height_f64 = total_rows as f64 * line_height_f64;
                let row_top_f64 = target_row as f64 * line_height_f64;
                let scroll_y_f64 = clamp_vertical_scroll_offset_f64(
                    reveal_row_f64(0.0, row_top_f64, line_height_f64, viewport_height_f64, 90.0),
                    scroll_height_f64,
                    viewport_height_f64,
                );
                let first_display = ((-scroll_y_f64).max(0.0) / line_height_f64).floor() as usize;
                let visible_top =
                    px((first_display as f64 * line_height_f64 + scroll_y_f64) as f32);
                assert!(
                    visible_top.abs() <= line_height,
                    "visible_top out of viewport range at row {target_row}: {visible_top:?}"
                );
                let layout = LastLayout {
                    visible_range: first_display..first_display + 40,
                    visible_buffer_lines: Vec::new(),
                    visible_line_byte_offsets: Vec::new(),
                    visible_top,
                    anchor_display_row: first_display,
                    visible_range_offset: 0..0,
                    lines: Rc::new(Vec::new()),
                    line_height,
                    wrap_width: None,
                    wrapping_indent: crate::input::WrappingIndent::None,
                    line_number_width: px(60.),
                    gutter_gap: LINE_NUMBER_RIGHT_MARGIN,
                    gutter_icon_width: px(0.),
                    gutter_decorations_width: px(0.),
                    ghost_lines: None,
                    spacer_rows: Vec::new(),
                    gutter_side: crate::Side::Left,
                    gutter_order: crate::input::GutterColumn::DEFAULT_ORDER,
                    text_origin_x: px(60.),
                    gutter_origin_x: px(0.),
                    text_width: px(800.),
                    space_width: px(8.),
                    cursor_bounds: None,
                    text_align: gpui::TextAlign::Left,
                    content_width: px(800.),
                };
                for k in 0..30_usize {
                    let row = first_display + k;
                    let step = f32::from(layout.local_row_y((k + 1) as isize))
                        - f32::from(layout.local_row_y(k as isize));
                    assert!(
                        (step - f32::from(line_height)).abs() < 0.001,
                        "row spacing drift at row {row}: {step} vs {line_height:?}"
                    );
                    assert_eq!(
                        layout.display_row_y(row),
                        layout.local_row_y(k as isize),
                        "caret and row highlight must match bit-for-bit at row {row}"
                    );
                }
                let micro_scroll = clamp_vertical_scroll_offset_f64(
                    scroll_y_f64 - 4.0,
                    scroll_height_f64,
                    viewport_height_f64,
                );
                assert!(
                    (micro_scroll - (scroll_y_f64 - 4.0)).abs() < 1e-6,
                    "f64 scroll must retain 4px step at row {target_row}"
                );
            }
        }
    }

    /// The middle of the `column`'s band in the gutter, in window coordinates.
    fn gutter_column_middle(state: &EditorState, column: GutterColumn) -> Option<Pixels> {
        let layout = state.last_layout.as_ref().unwrap();
        let (x, width) = gutter_column(layout, state.mode.is_folding(), column);
        (width > px(0.)).then(|| state.input_bounds.origin.x + x + width.half())
    }

    fn hit_column(hit: InputHit) -> Option<GutterColumn> {
        match hit.area {
            InputHitArea::Gutter { column, .. } => column,
            _ => None,
        }
    }

    fn hit_offset(hit: InputHit) -> Option<usize> {
        match hit.area {
            InputHitArea::Text { offset, .. } => Some(offset),
            _ => None,
        }
    }

    #[gpui::test]
    fn hit_test_tells_the_gutter_from_the_text(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "one\ntwo\nthree", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            let unpainted = cx.new(|cx| EditorState::new(window, cx).default_value("a"));
            assert!(unpainted.read(cx).hit_test(point(px(1.), px(1.))).is_none());
            editor.update(cx, |state, cx| {
                state.create_line_decorations_collection(Bands::new(true), cx);
            });

            for side in [Side::Left, Side::Right] {
                editor.update(cx, |state, cx| state.set_gutter_side(side, cx));
                window.draw(cx).clear(cx);
                let state = editor.read(cx);
                let gutter = state.last_gutter_bounds.unwrap();
                let row = state.row_bounds(1).unwrap();
                let y = row.center().y;

                let mut columns = 0;
                for column in [
                    GutterColumn::FoldIcons,
                    GutterColumn::LineNumbers,
                    GutterColumn::Icons,
                ] {
                    let Some(x) = gutter_column_middle(state, column) else {
                        continue;
                    };
                    columns += 1;
                    let hit = state.hit_test(point(x, y)).unwrap();
                    assert_eq!(hit_column(hit), Some(column), "{side:?}");
                    assert_eq!(hit.row, Some(1));
                    assert!(!hit.spacer);
                }
                assert!(columns >= 2, "line numbers and icons");
                assert!(gutter_column_middle(state, GutterColumn::Icons).is_some());

                let margin = if side.is_left() {
                    gutter.right() - px(1.)
                } else {
                    gutter.left() + px(1.)
                };
                let hit = state.hit_test(point(margin, y)).unwrap();
                assert_eq!(hit.area, InputHitArea::Gutter { column: None });
                assert_eq!(hit.row, Some(1));

                let below = state.row_bounds(2).unwrap().bottom() + state.line_height().unwrap();
                let x = gutter_column_middle(state, GutterColumn::LineNumbers).unwrap();
                let hit = state.hit_test(point(x, below)).unwrap();
                assert!(matches!(hit.area, InputHitArea::Gutter { .. }));
                assert_eq!(hit.row, None);

                let x = if side.is_left() {
                    gutter.right() + px(30.)
                } else {
                    gutter.left() - px(30.)
                };
                let hit = state.hit_test(point(x, y)).unwrap();
                assert_eq!(hit.row, Some(1));
                assert_eq!(
                    hit_offset(hit),
                    Some(state.index_for_mouse_position(point(x, y)).0)
                );
                assert!((4..=7).contains(&hit_offset(hit).unwrap()), "{hit:?}");

                let outside = point(state.input_bounds.right() + px(500.), y);
                assert!(state.hit_test(outside).is_none());
            }
        });
    }

    #[gpui::test]
    fn hit_test_puts_a_spacer_row_beside_its_line(cx: &mut TestAppContext) {
        use crate::input::Spacer;
        let (editor, window, _) =
            spaced_editor(cx, false, vec![Spacer::above(1, 1), Spacer::below(1, 2)]);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let line_height = state.line_height().unwrap();
            let row = state.row_bounds(1).unwrap();
            let gutter_x = gutter_column_middle(state, GutterColumn::LineNumbers).unwrap();
            let text_x = state.last_gutter_bounds.unwrap().right() + px(10.);
            for (y, spacer) in [
                (row.top() - line_height.half(), true),
                (row.center().y, false),
                (row.bottom() + line_height.half(), true),
                (row.bottom() + line_height * 1.5, true),
            ] {
                for x in [gutter_x, text_x] {
                    let hit = state.hit_test(point(x, y)).unwrap();
                    assert_eq!(hit.row, Some(1), "{y:?} {hit:?}");
                    assert_eq!(hit.spacer, spacer, "{y:?} {hit:?}");
                }
            }
            let probe = point(gutter_x, state.row_bounds(2).unwrap().top() + px(1.));
            let next = state.hit_test(probe).unwrap();
            assert_eq!((next.row, next.spacer), (Some(2), false));

            editor.update(cx, |state, cx| {
                state.set_cursor_position(lsp_types::Position::new(1, 3), window, cx);
                state.extras.inline_completion.item = Some(lsp_types::InlineCompletionItem {
                    insert_text: "\nghost".into(),
                    filter_text: None,
                    range: None,
                    command: None,
                    insert_text_format: None,
                });
                cx.notify();
            });
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let row = state.row_bounds(1).unwrap();
            let ghost = state.hit_test(point(gutter_x, row.bottom() + line_height.half()));
            assert_eq!(ghost.unwrap().row, None);
            let ghost = state.hit_test(point(text_x, row.bottom() + line_height.half()));
            assert_eq!(
                ghost.map(|hit| (hit.row, hit.spacer)),
                Some((Some(1), false))
            );
            for y in [
                row.bottom() + line_height * 1.5,
                row.bottom() + line_height * 2.5,
            ] {
                for x in [gutter_x, text_x] {
                    let hit = state.hit_test(point(x, y)).unwrap();
                    assert_eq!((hit.row, hit.spacer), (Some(1), true), "{y:?}");
                }
            }
            for x in [gutter_x, text_x] {
                let probe = point(x, state.row_bounds(2).unwrap().top() + px(1.));
                let next = state.hit_test(probe).unwrap();
                assert_eq!((next.row, next.spacer), (Some(2), false));
            }
        });
    }
    #[gpui::test]
    fn a_right_click_on_the_gutter_tells_the_menu_its_row(cx: &mut TestAppContext) {
        let (editor, window) = decoration_editor(cx, "one\ntwo\nthree", false);
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let opened: Rc<std::cell::RefCell<Vec<Option<InputHit>>>> = Default::default();
        cx.update(|window, cx| {
            editor.update(cx, |state, cx| {
                let input = cx.weak_entity();
                let opened = opened.clone();
                state.on_context_menu(Rc::new(move |_, _, _, _, cx| {
                    let hit = input
                        .upgrade()
                        .and_then(|input| input.read(cx).context_menu_hit());
                    opened.borrow_mut().push(hit);
                }));
            });
            window.draw(cx).clear(cx);
        });
        let (gutter, text, rows) = cx.update(|_, cx| {
            let state = editor.read(cx);
            let gutter = gutter_column_middle(state, GutterColumn::LineNumbers).unwrap();
            let text = state.last_gutter_bounds.unwrap().right() + px(10.);
            let rows: Vec<Pixels> = (0..3)
                .map(|row| state.row_bounds(row).unwrap().center().y)
                .collect();
            (gutter, text, rows)
        });
        let right_click = |cx: &mut VisualTestContext, position: Point<Pixels>| {
            cx.simulate_mouse_down(position, MouseButton::Right, Default::default());
            cx.simulate_mouse_up(position, MouseButton::Right, Default::default());
            cx.run_until_parked();
            let hit = opened.borrow_mut().pop().expect("the menu opened");
            let selected = cx.update(|_, cx| editor.read(cx).selected_range());
            (hit.unwrap(), selected)
        };

        let (hit, selected) = right_click(&mut cx, point(gutter, rows[1]));
        assert_eq!(hit_column(hit), Some(GutterColumn::LineNumbers));
        assert_eq!(hit.row, Some(1));
        assert_eq!(selected, 4..4);

        let (hit, selected) = right_click(&mut cx, point(text, rows[2]));
        assert_eq!(hit.row, Some(2));
        let offset = hit_offset(hit).unwrap();
        assert!(offset >= 8, "{hit:?}");
        assert_eq!(selected, offset..offset);
        cx.update(|_, cx| assert_eq!(editor.read(cx).context_menu_offset(), Some(offset)));
    }

    mod wheel_input_boundaries {
        use crate::{
            ScrollBounce,
            input::{InlineToken, InlineTokenPresentation, TextareaState},
        };
        use gpui::{
            AppContext as _, Bounds, Context, Edges, Entity, InteractiveElement as _, IntoElement,
            ParentElement as _, Pixels, PlatformInput, Point, Render, ScrollDelta, ScrollEvent,
            ScrollHandle, StatefulInteractiveElement as _, Styled as _, TestAppContext, TouchPhase,
            VisualTestContext, Window, div, point, px, size,
        };
        use std::{cell::Cell, rc::Rc, time::Duration};

        struct PaddedInput(Entity<TextareaState>, Option<ScrollHandle>);

        impl Render for PaddedInput {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                if let Some(outer) = &self.1 {
                    ScrollBounce::new(
                        "input-page-bounce",
                        outer,
                        div()
                            .id("input-page-viewport")
                            .w(px(240.))
                            .h(px(300.))
                            .overflow_y_scroll()
                            .track_scroll(outer)
                            .child(div().h(px(100.)))
                            .child(div().h(px(160.)).child(self.0.clone()))
                            .child(div().h(px(600.))),
                    )
                    .enabled(true)
                    .into_any_element()
                } else {
                    div().size_full().child(self.0.clone()).into_any_element()
                }
            }
        }

        fn paint(cx: &mut VisualTestContext) {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }

        fn settle(cx: &mut VisualTestContext) {
            for _ in 0..120 {
                cx.executor().advance_clock(Duration::from_millis(16));
                paint(cx);
            }
        }

        fn fixture(
            cx: &mut TestAppContext,
            bounce: bool,
            stopped: Option<Rc<Cell<usize>>>,
        ) -> (Entity<TextareaState>, VisualTestContext) {
            fixture_in_page(cx, bounce, stopped, None)
        }

        fn fixture_in_page(
            cx: &mut TestAppContext,
            bounce: bool,
            stopped: Option<Rc<Cell<usize>>>,
            outer: Option<ScrollHandle>,
        ) -> (Entity<TextareaState>, VisualTestContext) {
            cx.update(crate::init);
            let wide = "a long unwrapped row ".repeat(32);
            let text = format!("@a {wide}\n{}", format!("{wide}\n").repeat(39));
            let mut input = None;
            let height = if outer.is_some() { 400. } else { 160. };
            let window = cx.open_window(size(px(240.), px(height)), |window, cx| {
                let state = cx.new(|cx| {
                    let mut state = TextareaState::new(window, cx)
                        .soft_wrap(false)
                        .scroll_bounce(bounce)
                        .default_value(text);
                    state.set_editor_paddings(Edges {
                        top: px(16.),
                        right: px(16.),
                        bottom: px(16.),
                        left: px(16.),
                    });
                    state
                });
                if let Some(stopped) = stopped {
                    state.update(cx, |state, cx| {
                        state
                            .replace_range_with_token(
                                0..2,
                                InlineToken::new("wheel-blocker", "@a"),
                                window,
                                cx,
                            )
                            .unwrap();
                        state.set_token_presentation(InlineTokenPresentation::default().token(
                            move |_, _, _| {
                                let stopped = stopped.clone();
                                div().id("wheel-blocker").w(px(60.)).h(px(16.)).on_scroll(
                                    move |_, _, cx| {
                                        stopped.set(stopped.get() + 1);
                                        cx.stop_propagation();
                                    },
                                )
                            },
                        ));
                    });
                }
                input = Some(state.clone());
                PaddedInput(state, outer)
            });
            let input = input.unwrap();
            let mut cx = VisualTestContext::from_window(window.into(), cx);
            paint(&mut cx);
            input.read_with(&cx, |state, _| {
                assert!(
                    state.content_height_f64()
                        > f64::from(state.input_bounds().size.height.as_f32()) + 100.,
                    "the fixture must have vertical room"
                );
                assert_eq!(state.scroll_offset(), Point::default());
                assert_eq!(
                    state.text_bounds().unwrap().origin.y - state.input_bounds().origin.y,
                    px(0.)
                );
            });
            (input, cx)
        }

        fn positions(
            input: &Entity<TextareaState>,
            cx: &VisualTestContext,
        ) -> (Point<Pixels>, Point<Pixels>) {
            input.read_with(cx, |state, _| {
                let viewport = state.input_bounds();
                let text = viewport.center();
                let padding = point(px(8.), text.y);
                let frame = Bounds::new(Point::default(), size(px(240.), px(160.)));
                assert!(viewport.contains(&text));
                assert!(frame.contains(&padding));
                assert!(
                    !viewport.contains(&padding),
                    "the fallback probe must miss TextElement's hitbox"
                );
                (text, padding)
            })
        }

        fn packets(
            cx: &mut VisualTestContext,
            packets: &[(Point<Pixels>, Point<Pixels>, TouchPhase)],
        ) {
            cx.update(|window, cx| {
                for &(position, delta, touch_phase) in packets {
                    window.dispatch_event(
                        PlatformInput::Scroll(ScrollEvent {
                            position,
                            delta: ScrollDelta::Pixels(delta),
                            touch_phase,
                            ..Default::default()
                        }),
                        cx,
                    );
                }
            });
        }

        fn offset(input: &Entity<TextareaState>, cx: &VisualTestContext) -> Point<Pixels> {
            input.read_with(cx, |state, _| state.scroll_offset())
        }

        fn stretch(input: &Entity<TextareaState>, cx: &VisualTestContext) -> Pixels {
            input.read_with(cx, |state, _| {
                state.text_bounds().unwrap().origin.y - state.input_bounds().origin.y
            })
        }

        #[gpui::test]
        fn a_horizontal_delta_moves_text_once_during_an_acquired_vertical_gesture(
            cx: &mut TestAppContext,
        ) {
            for (name, phase, dy, on_padding) in [
                ("ended on text", TouchPhase::Ended, 0., false),
                ("ended on padding", TouchPhase::Ended, 0., true),
                ("cancelled on text", TouchPhase::Cancelled, 0., false),
                ("cancelled on padding", TouchPhase::Cancelled, 0., true),
                (
                    "vertical edge absorbs a diagonal move",
                    TouchPhase::Moved,
                    -40.,
                    false,
                ),
            ] {
                eprintln!("case: {name}");
                let mut app = cx.new_app();
                let (input, mut cx) = fixture(&mut app, true, None);
                let bottom = input.read_with(&cx, |state, _| {
                    -(state.content_height_f64()
                        - f64::from(state.input_bounds().size.height.as_f32()))
                });
                input.update(&mut cx, |state, cx| {
                    state.set_scroll_offset(point(px(-100.), px(bottom as f32)), cx);
                });
                paint(&mut cx);
                assert_eq!(offset(&input, &cx).x, px(-100.), "horizontal room exists");
                input.update(&mut cx, |state, cx| {
                    state.set_scroll_offset(point(px(0.), px(bottom as f32)), cx);
                });
                paint(&mut cx);
                let at_end = offset(&input, &cx);
                assert_eq!(at_end, point(px(0.), px(bottom as f32)));
                let (text, padding) = positions(&input, &cx);
                packets(
                    &mut cx,
                    &[(text, point(px(0.), px(-30.)), TouchPhase::Started)],
                );
                paint(&mut cx);
                assert_eq!(offset(&input, &cx), at_end);
                assert!(stretch(&input, &cx) < px(0.), "vertical drag was acquired");
                let at = if on_padding { padding } else { text };
                packets(&mut cx, &[(at, point(px(-30.), px(dy)), phase)]);
                paint(&mut cx);
                assert_eq!(offset(&input, &cx), point(px(-30.), at_end.y));
                if phase == TouchPhase::Moved {
                    // The y-dominant packet was absorbed entirely by the elastic
                    // edge; its independent x movement still happened once.
                    assert!(stretch(&input, &cx) < px(0.));
                    packets(&mut cx, &[(text, Point::default(), TouchPhase::Ended)]);
                    paint(&mut cx);
                }
                settle(&mut cx);
                assert_eq!(offset(&input, &cx), point(px(-30.), at_end.y));
                assert_eq!(stretch(&input, &cx), px(0.));
            }
        }

        #[gpui::test]
        fn the_input_frame_scrolls_outside_the_text_hitbox(cx: &mut TestAppContext) {
            let (input, mut cx) = fixture(cx, true, None);
            let (_, padding) = positions(&input, &cx);
            packets(
                &mut cx,
                &[
                    (padding, point(px(0.), px(-30.)), TouchPhase::Started),
                    (padding, Point::default(), TouchPhase::Ended),
                ],
            );
            paint(&mut cx);
            assert_eq!(offset(&input, &cx), point(px(0.), px(-30.)));
            assert_eq!(stretch(&input, &cx), px(0.));
        }

        #[gpui::test]
        fn an_unmoved_touch_can_end_on_the_input_padding(cx: &mut TestAppContext) {
            for terminal in [TouchPhase::Ended, TouchPhase::Cancelled] {
                for start_on_padding in [false, true] {
                    for paint_between in [false, true] {
                        eprintln!(
                            "terminal={terminal:?}, start_on_padding={start_on_padding}, paint_between={paint_between}"
                        );
                        let mut app = cx.new_app();
                        let (input, mut cx) = fixture(&mut app, true, None);
                        let (text, padding) = positions(&input, &cx);
                        let start = if start_on_padding { padding } else { text };
                        let first = (start, Point::default(), TouchPhase::Started);
                        let last = (padding, point(px(0.), px(30.)), terminal);
                        if paint_between {
                            packets(&mut cx, &[first]);
                            paint(&mut cx);
                            packets(&mut cx, &[last]);
                        } else {
                            packets(&mut cx, &[first, last]);
                        }
                        paint(&mut cx);
                        assert_eq!(offset(&input, &cx), Point::default());
                        assert!(
                            stretch(&input, &cx) > px(0.),
                            "the last displacement belongs to the pending touch"
                        );
                        settle(&mut cx);
                        assert_eq!(offset(&input, &cx), Point::default());
                        assert_eq!(stretch(&input, &cx), px(0.), "the same packet released it");
                    }
                }
            }
        }

        #[gpui::test]
        fn a_token_stopping_bubble_does_not_suppress_the_next_padding_packet(
            cx: &mut TestAppContext,
        ) {
            for paint_between in [false, true] {
                eprintln!("paint_between={paint_between}");
                let mut app = cx.new_app();
                let stopped = Rc::new(Cell::new(0));
                let (input, mut cx) = fixture(&mut app, false, Some(stopped.clone()));
                let (_, padding) = positions(&input, &cx);
                let token = input.read_with(&cx, |state, _| {
                    let token = state.range_to_bounds(&(0..2)).unwrap().center();
                    assert!(state.input_bounds().contains(&token));
                    token
                });
                // At the upper edge a non-bouncing input declines this outward
                // packet in Capture; its token then stops Bubble before the
                // enclosing Input can consume that dispatch's cached decision.
                packets(
                    &mut cx,
                    &[(token, point(px(0.), px(30.)), TouchPhase::Started)],
                );
                assert_eq!(stopped.get(), 1, "the real token child stopped Bubble");
                assert_eq!(offset(&input, &cx), Point::default());
                if paint_between {
                    paint(&mut cx);
                }
                // The padding is part of the Input frame but misses TextElement.
                // Its inward delta must make a fresh decision for this dispatch.
                packets(
                    &mut cx,
                    &[(padding, point(px(0.), px(-30.)), TouchPhase::Moved)],
                );
                paint(&mut cx);
                assert_eq!(stopped.get(), 1, "the padding packet did not hit the token");
                assert_eq!(offset(&input, &cx), point(px(0.), px(-30.)));
                assert_eq!(stretch(&input, &cx), px(0.));
            }
        }

        #[gpui::test]
        fn a_new_page_gesture_releases_the_previous_input_edge(cx: &mut TestAppContext) {
            let outer = ScrollHandle::new();
            let (input, mut cx) = fixture_in_page(cx, true, None, Some(outer.clone()));
            let bottom = input.read_with(&cx, |state, _| {
                -(state.content_height_f64() - f64::from(state.input_bounds().size.height.as_f32()))
            });
            input.update(&mut cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), px(bottom as f32 + 20.)), cx);
            });
            paint(&mut cx);
            let text = input.read_with(&cx, |state, _| state.input_bounds().center());
            let page = point(px(120.), px(20.));
            assert!(!input.read_with(&cx, |state, _| state.input_bounds().contains(&page)));
            let origin = outer.bounds().origin.y;
            packets(
                &mut cx,
                &[(text, point(px(0.), px(-30.)), TouchPhase::Started)],
            );
            paint(&mut cx);
            assert!(stretch(&input, &cx) < px(0.));
            packets(
                &mut cx,
                &[(page, point(px(0.), px(30.)), TouchPhase::Started)],
            );
            paint(&mut cx);
            assert!(outer.bounds().origin.y > origin);
            packets(&mut cx, &[(page, Point::default(), TouchPhase::Ended)]);
            settle(&mut cx);
            assert_eq!(outer.bounds().origin.y, origin);
            assert_eq!(outer.offset(), Point::default());
            assert_eq!(offset(&input, &cx), point(px(0.), px(bottom as f32)));
            assert_eq!(stretch(&input, &cx), px(0.));
        }

        #[gpui::test]
        fn a_token_stopping_bubble_does_not_leave_a_claim_against_its_parent(
            cx: &mut TestAppContext,
        ) {
            let outer = ScrollHandle::new();
            let stopped = Rc::new(Cell::new(0));
            let (input, mut cx) =
                fixture_in_page(cx, true, Some(stopped.clone()), Some(outer.clone()));
            assert!(outer.max_offset().y > px(0.));
            let outer_origin = outer.bounds().origin.y;
            let (token, text, relative_origin) = input.read_with(&cx, |state, _| {
                let viewport = state.input_bounds();
                let token = state.range_to_bounds(&(0..2)).unwrap();
                let text = viewport.center();
                assert!(viewport.contains(&token.center()));
                assert!(viewport.contains(&text));
                assert!(!token.contains(&text), "the new start must miss the token");
                (token.center(), text, viewport.origin.y - outer_origin)
            });
            cx.update(|window, cx| {
                for (index, (position, dy)) in [(token, -30.), (text, 30.)].into_iter().enumerate()
                {
                    window.dispatch_event(
                        PlatformInput::Scroll(ScrollEvent {
                            position,
                            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                            touch_phase: TouchPhase::Started,
                            ..Default::default()
                        }),
                        cx,
                    );
                    if index == 0 {
                        assert_eq!(stopped.get(), 1, "the claimed packet reached the token");
                        assert_eq!(input.read(cx).scroll_offset(), Point::default());
                        assert_eq!(outer.offset(), Point::default());
                    }
                }
            });
            paint(&mut cx);
            assert_eq!(stopped.get(), 1);
            assert_eq!(offset(&input, &cx), Point::default());
            assert_eq!(outer.offset(), Point::default());
            assert!(
                outer.bounds().origin.y > outer_origin,
                "the new outward gesture belongs to the parent"
            );
            input.read_with(&cx, |state, _| {
                assert_eq!(
                    state.input_bounds().origin.y - outer.bounds().origin.y,
                    relative_origin,
                    "the Input follows the parent's stretch"
                );
            });
            assert_eq!(
                stretch(&input, &cx),
                px(0.),
                "the Input did not stretch separately"
            );
            packets(&mut cx, &[(text, Point::default(), TouchPhase::Ended)]);
            settle(&mut cx);
            assert_eq!(outer.bounds().origin.y, outer_origin);
            assert_eq!(outer.offset(), Point::default());
            assert_eq!(offset(&input, &cx), Point::default());
            assert_eq!(stretch(&input, &cx), px(0.));
        }

        #[gpui::test]
        fn a_token_can_stop_a_terminal_delta_without_holding_the_input_drag(
            cx: &mut TestAppContext,
        ) {
            for terminal in [TouchPhase::Ended, TouchPhase::Cancelled] {
                for terminal_dy in [0., 5.] {
                    eprintln!("terminal={terminal:?}, terminal_dy={terminal_dy}");
                    let mut app = cx.new_app();
                    let outer = ScrollHandle::new();
                    let stopped = Rc::new(Cell::new(0));
                    let (input, mut cx) =
                        fixture_in_page(&mut app, true, Some(stopped.clone()), Some(outer.clone()));
                    assert!(outer.max_offset().y > px(40.));
                    outer.set_offset(point(px(0.), px(-40.)));
                    paint(&mut cx);
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    let outer_origin = outer.bounds().origin.y;
                    let pointer = input.read_with(&cx, |state, _| {
                        let token = state.range_to_bounds(&(0..2)).unwrap();
                        let pointer = token.center();
                        assert!(state.input_bounds().contains(&pointer));
                        assert!(outer.bounds().contains(&pointer));
                        pointer
                    });

                    input.update(&mut cx, |state, cx| {
                        state.set_scroll_offset(point(px(0.), px(-20.)), cx);
                    });
                    paint(&mut cx);
                    assert_eq!(offset(&input, &cx), point(px(0.), px(-20.)));
                    assert_eq!(stretch(&input, &cx), px(0.));
                    input.read_with(&cx, |state, _| {
                        assert!(state.input_bounds().contains(&pointer));
                        assert!(
                            !state.range_to_bounds(&(0..2)).unwrap().contains(&pointer),
                            "the acquisition packet must miss the scrolled token"
                        );
                    });
                    packets(
                        &mut cx,
                        &[(pointer, point(px(0.), px(20.)), TouchPhase::Started)],
                    );
                    paint(&mut cx);
                    assert_eq!(stopped.get(), 0, "ordinary text acquired the movement");
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(
                        stretch(&input, &cx),
                        px(0.),
                        "the drag reached the exact edge"
                    );
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    let (text, input_origin) = input.read_with(&cx, |state, _| {
                        let viewport = state.input_bounds();
                        let token = state.range_to_bounds(&(0..2)).unwrap();
                        assert!(
                            token.contains(&pointer),
                            "the token moved beneath the fixed pointer"
                        );
                        assert!(viewport.contains(&pointer));
                        let text = viewport.center();
                        assert!(
                            !token.contains(&text),
                            "the later wheel must miss the token"
                        );
                        (text, viewport.origin.y)
                    });

                    packets(
                        &mut cx,
                        &[(pointer, point(px(0.), px(terminal_dy)), terminal)],
                    );
                    assert_eq!(stopped.get(), 1, "the token consumed the terminal packet");
                    paint(&mut cx);
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    assert_eq!(
                        stretch(&input, &cx),
                        px(0.),
                        "a child-consumed terminal delta must not also stretch the Input"
                    );
                    cx.executor().advance_clock(Duration::from_millis(300));
                    paint(&mut cx);
                    assert_eq!(outer.bounds().origin.y, outer_origin);
                    assert_eq!(
                        input.read_with(&cx, |state, _| state.input_bounds().origin.y),
                        input_origin
                    );

                    packets(
                        &mut cx,
                        &[(text, point(px(0.), px(10.)), TouchPhase::Moved)],
                    );
                    paint(&mut cx);
                    assert_eq!(stopped.get(), 1, "the fresh wheel did not hit the token");
                    assert_eq!(
                        outer.offset(),
                        point(px(0.), px(-30.)),
                        "the released Input must yield a fresh outward wheel to its parent"
                    );
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(stretch(&input, &cx), px(0.));
                    assert_eq!(outer.bounds().origin.y, outer_origin);
                    assert_eq!(
                        input.read_with(&cx, |state, _| state.input_bounds().origin.y),
                        input_origin + px(10.),
                        "the Input follows only its parent's logical scrolling"
                    );
                }
            }
        }

        #[gpui::test]
        fn a_token_consuming_a_terminal_releases_the_visible_input_edge_without_more_input(
            cx: &mut TestAppContext,
        ) {
            for terminal in [TouchPhase::Ended, TouchPhase::Cancelled] {
                for terminal_dy in [0., 5.] {
                    eprintln!("terminal={terminal:?}, terminal_dy={terminal_dy}");
                    let mut app = cx.new_app();
                    let outer = ScrollHandle::new();
                    let stopped = Rc::new(Cell::new(0));
                    let (input, mut cx) =
                        fixture_in_page(&mut app, true, Some(stopped.clone()), Some(outer.clone()));
                    assert!(outer.max_offset().y > px(40.));
                    outer.set_offset(point(px(0.), px(-40.)));
                    paint(&mut cx);
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    let outer_origin = outer.bounds().origin.y;
                    let (pointer, input_origin) = input.read_with(&cx, |state, _| {
                        let pointer = state.range_to_bounds(&(0..2)).unwrap().center();
                        assert!(state.input_bounds().contains(&pointer));
                        assert!(outer.bounds().contains(&pointer));
                        (pointer, state.input_bounds().origin.y)
                    });
                    input.update(&mut cx, |state, cx| {
                        state.set_scroll_offset(point(px(0.), px(-20.)), cx);
                    });
                    paint(&mut cx);
                    assert_eq!(offset(&input, &cx), point(px(0.), px(-20.)));
                    input.read_with(&cx, |state, _| {
                        assert!(state.input_bounds().contains(&pointer));
                        assert!(
                            !state.range_to_bounds(&(0..2)).unwrap().contains(&pointer),
                            "the acquisition packet must miss the scrolled token"
                        );
                    });
                    packets(
                        &mut cx,
                        &[(pointer, point(px(0.), px(30.)), TouchPhase::Started)],
                    );
                    paint(&mut cx);
                    assert_eq!(stopped.get(), 0, "ordinary text acquired the movement");
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    let held = stretch(&input, &cx);
                    assert!(
                        held > px(0.),
                        "the remaining 10 px visibly stretched the Input"
                    );
                    input.read_with(&cx, |state, _| {
                        assert!(state.input_bounds().contains(&pointer));
                        assert!(
                            state.range_to_bounds(&(0..2)).unwrap().contains(&pointer),
                            "the token moved beneath the fixed pointer"
                        );
                    });
                    packets(
                        &mut cx,
                        &[(pointer, point(px(0.), px(terminal_dy)), terminal)],
                    );
                    assert_eq!(stopped.get(), 1, "the token consumed the terminal packet");
                    paint(&mut cx);
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    assert!(
                        (stretch(&input, &cx) - held).abs() < px(0.01),
                        "the child-consumed terminal delta must not also pull the Input edge"
                    );

                    // No further input events: only the spring's prepaint path can finish.
                    settle(&mut cx);
                    assert_eq!(stopped.get(), 1);
                    assert_eq!(offset(&input, &cx), Point::default());
                    assert_eq!(outer.offset(), point(px(0.), px(-40.)));
                    assert_eq!(outer.bounds().origin.y, outer_origin);
                    assert_eq!(
                        input.read_with(&cx, |state, _| state.input_bounds().origin.y),
                        input_origin
                    );
                    assert_eq!(
                        stretch(&input, &cx),
                        px(0.),
                        "the intercepted terminal must release the visible edge without another event"
                    );
                }
            }
        }
    }
}
