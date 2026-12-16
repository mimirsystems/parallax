#[cfg(test)]
mod tests {
    #[test]
    fn hanging_len_ignores_a_break_inside_a_character() {
        let items = [MeasureItem::Text {
            text: "abc与def".into(),
            links: Arc::from([]),
            highlights: Arc::from([]),
        }];
        let flow = FlowItems::new(&items, gpui::px(16.), gpui::px(16.));
        let fragments = WrapFragments::new(vec![WrapLineFragment::text("abc与def")]);
        // '与' covers bytes 3..6.
        assert_eq!(super::hanging_len(&flow, &fragments, 0, 4, 9), 0);
        assert_eq!(super::hanging_len(&flow, &fragments, 0, 6, 9), 0);
    }

    use super::*;
    use gpui::SharedUri;

    mod frames {
        use super::super::FLOW_LAYOUTS;
        use crate::text::{TextView, TextViewState};
        use gpui::{
            AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
            Styled as _, TestAppContext, VisualTestContext, Window, div, px,
        };

        struct Answer {
            state: Entity<TextViewState>,
            width: Pixels,
        }

        impl Render for Answer {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(self.width).child(TextView::new(&self.state))
            }
        }

        /// The same answer in a bubble per width, each shrinking to its text,
        /// as a chat lays out a reply. Two bubbles share the flow's layouts:
        /// nothing between them carries an id.
        struct Bubbles {
            state: Entity<TextViewState>,
            widths: Vec<Pixels>,
        }

        impl Render for Bubbles {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .size_full()
                    .children(self.widths.iter().map(|width| {
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .max_w(*width)
                            .child(TextView::new(&self.state))
                    }))
            }
        }

        /// Wraps in a 300px bubble, and its longest line is narrower than
        /// the bubble, so the bubble shrinks to it.
        const BUBBLE_ANSWER: &str = "Call `foo` now, then **bold** the result and pass \
            it to `bar` before the next frame lays the answer out once more.";

        fn draw(cx: &mut VisualTestContext) {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        fn layouts() -> usize {
            FLOW_LAYOUTS.with(|layouts| layouts.get())
        }

        /// Scrolling redraws every visible paragraph each frame; a flow whose
        /// text, style and width are unchanged has nothing to wrap or shape.
        #[gpui::test]
        fn an_unchanged_flow_is_not_laid_out_again(cx: &mut TestAppContext) {
            cx.update(crate::init);
            let (_, cx) = cx.add_window_view(|_, cx| Answer {
                state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
                width: px(300.),
            });
            cx.run_until_parked();
            draw(cx);
            let after_first_frame = layouts();
            assert!(after_first_frame >= 1, "the first frame lays the flow out");

            for _ in 0..3 {
                draw(cx);
            }

            assert_eq!(layouts(), after_first_frame, "a frame that changes nothing");
        }

        fn assert_bubbles_are_not_laid_out_again(widths: Vec<Pixels>, cx: &mut TestAppContext) {
            cx.update(crate::init);
            let (_, cx) = cx.add_window_view(|_, cx| Bubbles {
                state: cx.new(|cx| TextViewState::markdown(BUBBLE_ANSWER, cx)),
                widths,
            });
            cx.run_until_parked();
            draw(cx);
            let after_first_frame = layouts();

            for _ in 0..3 {
                draw(cx);
            }

            assert_eq!(layouts(), after_first_frame, "a frame that changes nothing");
        }

        /// A bubble that shrinks to its text has taffy measure the flow at
        /// four widths a frame: unconstrained, at its max-content width, at
        /// the bubble's width, and at the width it shrinks to.
        #[gpui::test]
        fn a_flow_that_shrinks_to_its_text_is_not_laid_out_again(cx: &mut TestAppContext) {
            assert_bubbles_are_not_laid_out_again(vec![px(300.)], cx);
        }

        /// The second bubble shares the first two widths and adds two more.
        #[gpui::test]
        fn a_flow_shown_twice_is_not_laid_out_again(cx: &mut TestAppContext) {
            assert_bubbles_are_not_laid_out_again(vec![px(300.), px(220.)], cx);
        }

        #[gpui::test]
        fn a_flow_is_laid_out_again_at_another_width(cx: &mut TestAppContext) {
            cx.update(crate::init);
            let (answer, cx) = cx.add_window_view(|_, cx| Answer {
                state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
                width: px(300.),
            });
            cx.run_until_parked();
            draw(cx);
            let before = layouts();

            answer.update(cx, |answer, cx| {
                answer.width = px(120.);
                cx.notify();
            });
            draw(cx);

            assert!(layouts() > before, "a narrower flow wraps differently");
        }

        #[gpui::test]
        fn a_flow_is_laid_out_again_when_its_text_changes(cx: &mut TestAppContext) {
            cx.update(crate::init);
            let (answer, cx) = cx.add_window_view(|_, cx| Answer {
                state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
                width: px(300.),
            });
            cx.run_until_parked();
            draw(cx);
            let before = layouts();

            answer.update(cx, |answer, cx| {
                answer.state.update(cx, |state, cx| {
                    state.set_text("Call `foo` and `bar` now.", cx);
                })
            });
            cx.run_until_parked();
            draw(cx);

            assert!(layouts() > before, "a new text has a new layout");
        }
    }

    /// A resize changes the column's width every frame: the widths still
    /// measured (unconstrained, max-content) stay, the stale ones go.
    #[test]
    fn a_flow_keeps_the_widths_it_used_last() {
        let measured_at = |width: usize| {
            Rc::new(InlineFlowLayout {
                wrap_width: Some(px(width as f32)),
                ..Default::default()
            })
        };
        let mut state = InlineFlowFrameState::default();
        for width in 0..LAYOUTS_PER_FLOW {
            state.push_layout(measured_at(width));
        }

        assert!(state.layout_at(Some(px(0.))).is_some());
        state.push_layout(measured_at(LAYOUTS_PER_FLOW));

        assert!(state.layout_at(Some(px(0.))).is_some(), "a width in use");
        assert!(
            state.layout_at(Some(px(1.))).is_none(),
            "the least recently used"
        );
    }

    #[test]
    fn atomic_objects_wrap_and_share_a_baseline_at_multiple_font_sizes() {
        use super::super::inline::test_draw::in_prepaint;
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::TestApp;
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, |window, cx| {
            for scale in [1., 1.5, 2.] {
                let style = TextStyle {
                    font_family: BODY.into(),
                    font_size: px(16. * scale).into(),
                    ..Default::default()
                };
                let items = vec![
                    MeasureItem::Text {
                        text: "中文 ".into(),
                        links: Arc::default(),
                        highlights: Arc::default(),
                    },
                    MeasureItem::Object {
                        text: "x²".into(),
                        id: 0,
                        renderer: Arc::new(|_, _, _| None),
                        style: Default::default(),
                    },
                    MeasureItem::Object {
                        text: "y²".into(),
                        id: 1,
                        renderer: Arc::new(|_, _, _| None),
                        style: Default::default(),
                    },
                    MeasureItem::Text {
                        text: " English".into(),
                        links: Arc::default(),
                        highlights: Arc::default(),
                    },
                ];
                for width in [1., 30., 80., 500.] {
                    let layout = layout_flow(
                        &items,
                        &[None, None, None, None],
                        &style,
                        Some(px(width)),
                        window,
                        cx,
                    );
                    let objects: Vec<_> = layout
                        .fragments
                        .iter()
                        .filter_map(|fragment| match fragment {
                            PositionedFragment::Object { origin, object, .. } => {
                                Some((origin, object))
                            }
                            _ => None,
                        })
                        .collect();
                    assert_eq!(objects.len(), 2);
                    for (origin, object) in &objects {
                        assert!(object.metrics.size.width <= px(width));
                        assert!(origin.y >= px(0.));
                        assert!(origin.y + object.metrics.size.height <= layout.size.height);
                    }
                    if width == 500. {
                        assert_eq!(
                            objects[0].0.y + objects[0].1.metrics.baseline,
                            objects[1].0.y + objects[1].1.metrics.baseline
                        );
                    }
                }
            }
        });
    }

    #[test]
    fn inline_image_without_explicit_size_is_drawn_at_its_intrinsic_size() {
        let intrinsic_size = size(px(160.), px(40.));

        let measured = image_size(None, None, Some(intrinsic_size), px(20.), px(16.));

        assert_eq!(measured, intrinsic_size);
    }

    #[test]
    fn inline_image_before_it_loads_keeps_a_compact_square() {
        let measured = image_size(None, None, None, px(20.), px(16.));

        assert_eq!(measured, size(px(15.), px(15.)));
    }

    /// An image source whose loader has already given up on it.
    fn failed_image() -> ImageSource {
        ImageSource::from(|_: &mut Window, _: &mut App| {
            Some(Err(gpui::ImageCacheError::Asset("not found".into())))
        })
    }

    /// Measures an image alone, during a frame's prepaint as a flow does:
    /// an image is only measured while elements are laid out.
    fn measure_alone(
        source: ImageSource,
        alt: &str,
        width: Option<DefiniteLength>,
    ) -> (Size<Pixels>, Pixels) {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Context, IntoElement, Render, Styled as _, TestApp};

        struct Probe {
            source: ImageSource,
            alt: SharedString,
            width: Option<DefiniteLength>,
            measured: Rc<Cell<Option<Size<Pixels>>>>,
        }

        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let (source, alt, width) = (self.source.clone(), self.alt.clone(), self.width);
                let measured = self.measured.clone();
                canvas(
                    move |_, window, cx| {
                        let style = TextStyle {
                            font_family: BODY.into(),
                            font_size: AbsoluteLength::Pixels(px(10.)),
                            ..Default::default()
                        };
                        measured.set(Some(measure_image_size(
                            0,
                            &source,
                            &alt,
                            width,
                            None,
                            &style,
                            px(20.),
                            px(16.),
                            window,
                            cx,
                        )));
                    },
                    |_, _, _, _| {},
                )
                .size_full()
            }
        }

        let measured = Rc::new(Cell::new(None));
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Probe {
            source,
            alt: SharedString::from(alt.to_string()),
            width,
            measured: measured.clone(),
        });
        window.draw();
        (
            measured.get().expect("measured in prepaint"),
            WideMonoTextSystem::width_of(alt, BODY, px(10.)),
        )
    }

    /// Like a browser, an image that cannot be had keeps the room of a broken
    /// image icon and its alt text, a line high, instead of a blank square.
    #[test]
    fn inline_image_that_fails_to_load_takes_the_room_of_its_alt_text() {
        let (measured, alt_width) = measure_alone(failed_image(), "The build graph", None);
        let (icon, gap) = broken_image_metrics(px(10.));

        assert_eq!(measured, size((icon + gap + alt_width).ceil(), px(20.)));
    }

    #[test]
    fn inline_image_without_alt_that_fails_to_load_keeps_its_icon() {
        let (measured, _) = measure_alone(failed_image(), "", None);

        assert_eq!(measured, size(px(10.), px(20.)));
    }

    #[test]
    fn inline_image_that_fails_to_load_keeps_a_size_it_was_given() {
        let width = Some(DefiniteLength::Absolute(AbsoluteLength::Pixels(px(40.))));
        let (measured, _) = measure_alone(failed_image(), "The build graph", width);

        // The given width, a line high: what a pending image with it keeps.
        assert_eq!(measured, size(px(40.), px(20.)));
    }

    #[test]
    fn inline_image_still_loading_is_not_taken_for_a_broken_one() {
        let loading = ImageSource::from(|_: &mut Window, _: &mut App| None);
        let (measured, _) = measure_alone(loading, "The build graph", None);

        assert_eq!(measured, size(px(15.), px(15.)));
    }

    /// The broken image is drawn in the flow: its icon and alt text paint in
    /// the room the layout gave it, and a table measures the flow the same
    /// way.
    #[gpui::test]
    fn a_flow_draws_a_broken_image_with_its_alt_text(cx: &mut gpui::TestAppContext) {
        use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _};

        fn items() -> Vec<InlineFlowItem> {
            vec![InlineFlowItem::Image {
                source: failed_image(),
                link: None,
                title: "The build graph".into(),
                alt: "The build graph".into(),
                width: None,
                height: None,
                vertical_align: VerticalAlign::default(),
                span: None,
            }]
        }

        #[derive(Default)]
        struct Flow {
            measured: Rc<Cell<Option<(Pixels, Size<Pixels>, Pixels)>>>,
        }

        impl Render for Flow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let measured = self.measured.clone();
                div()
                    .w(px(300.))
                    .child(InlineFlow::new("flow", items(), None))
                    .child(
                        canvas(
                            move |_, window, cx| {
                                let text_style = window.text_style();
                                let broken = broken_image_size(
                                    "The build graph",
                                    &text_style,
                                    window.line_height(),
                                    window.rem_size(),
                                    window,
                                );
                                let width = intrinsic_width(&items(), window, cx);
                                let font_size = text_style.font_size.to_pixels(window.rem_size());
                                measured.set(Some((width, broken, font_size)));
                            },
                            |_, _, _, _| {},
                        )
                        .size(px(1.)),
                    )
            }
        }

        cx.update(crate::init);
        let measured = Rc::new(Cell::new(None));
        let (_, cx) = cx.add_window_view({
            let measured = measured.clone();
            move |_, _| Flow { measured }
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let (width, broken, font_size) = measured.get().expect("measured in prepaint");
        assert_eq!(width, broken.width);
        let (icon, gap) = broken_image_metrics(font_size);
        assert!(
            broken.width > icon + gap,
            "{broken:?} has room for the alt text"
        );
    }

    #[test]
    fn inline_image_wider_than_the_wrap_is_narrowed_to_it() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{AbsoluteLength, Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(10.)),
            ..Default::default()
        };
        let items = vec![MeasureItem::Image {
            source: SharedUri::from("https://example.com/photo.png").into(),
            alt: SharedString::default(),
            width: None,
            height: None,
            vertical_align: VerticalAlign::default(),
        }];
        let image_sizes = vec![Some(size(px(200.), px(60.)))];

        let layout = window.update(|_, window, cx| {
            layout_flow(&items, &image_sizes, &style, Some(px(100.)), window, cx)
        });

        let image = layout
            .fragments
            .iter()
            .find_map(|fragment| match fragment {
                PositionedFragment::Image { size, .. } => Some(*size),
                _ => None,
            })
            .expect("the image is laid out as a fragment");
        assert_eq!(image, size(px(100.), px(30.)));
        assert!(
            layout.size.width <= px(100.),
            "flow width {:?} exceeds wrap width {:?}",
            layout.size.width,
            px(100.)
        );
    }

    /// An inline image sits on the text baseline by default, as in browsers,
    /// and `vertical_align` moves it like CSS `vertical-align` (#4424).
    #[test]
    fn inline_image_vertical_align_places_it_against_the_text() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{AbsoluteLength, Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(20.)),
            ..Default::default()
        };
        let image_height = px(6.);
        let mut place = |align: VerticalAlign| {
            let items = vec![
                MeasureItem::Text {
                    text: "Hxy ".into(),
                    links: Arc::from([]),
                    highlights: Arc::from([]),
                },
                MeasureItem::Image {
                    source: SharedUri::from("https://example.com/emoji.png").into(),
                    alt: SharedString::default(),
                    width: None,
                    height: None,
                    vertical_align: align,
                },
            ];
            let image_sizes = vec![None, Some(size(px(6.), image_height))];
            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &image_sizes, &style, None, window, cx)
            });
            let line_height = layout.size.height;
            let top = layout
                .fragments
                .iter()
                .find_map(|fragment| match fragment {
                    PositionedFragment::Image { origin, .. } => Some(origin.y),
                    _ => None,
                })
                .expect("the image is laid out");
            (top, line_height)
        };

        let (top, line_height) = place(VerticalAlign::Top);
        assert_eq!(top, px(0.), "top on the line top");
        let (bottom_top, _) = place(VerticalAlign::Bottom);
        assert!(
            bottom_top + image_height <= line_height,
            "bottom inside the line"
        );
        let (baseline_top, _) = place(VerticalAlign::Baseline);
        assert!(
            baseline_top < bottom_top,
            "the baseline is above the line bottom by the descent"
        );
        let (middle_top, _) = place(VerticalAlign::Middle);
        assert!(middle_top < baseline_top, "middle sits above the baseline");
        let (text_top, _) = place(VerticalAlign::TextTop);
        assert!(text_top < middle_top, "text-top sits above middle");
        assert!(top <= text_top, "the line top is at or above the text top");
    }

    /// `top` and `bottom` align with the whole line box, not the text line:
    /// an image that rises above the text moves a `top` image up with the
    /// line top, and a `top` image taller than the line grows it downward.
    #[test]
    fn top_and_bottom_images_align_with_the_line_box() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{AbsoluteLength, Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(20.)),
            ..Default::default()
        };
        let image = |vertical_align| MeasureItem::Image {
            source: SharedUri::from("https://example.com/emoji.png").into(),
            alt: SharedString::default(),
            width: None,
            height: None,
            vertical_align,
        };
        let mut images = |aligns: &[(VerticalAlign, Pixels)]| {
            let mut items = vec![MeasureItem::Text {
                text: "Hxy ".into(),
                links: Arc::from([]),
                highlights: Arc::from([]),
            }];
            let mut image_sizes = vec![None];
            for &(align, height) in aligns {
                items.push(image(align));
                image_sizes.push(Some(size(px(6.), height)));
            }
            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &image_sizes, &style, None, window, cx)
            });
            let tops = layout
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Image { origin, .. } => Some(origin.y),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (tops, layout.size.height)
        };

        let (alone, _) = images(&[(VerticalAlign::Middle, px(60.))]);
        let (tops, height) = images(&[
            (VerticalAlign::Middle, px(60.)),
            (VerticalAlign::Top, px(20.)),
            (VerticalAlign::Bottom, px(20.)),
        ]);
        assert_eq!(tops[0], alone[0], "top and bottom do not move the others");
        assert_eq!(tops[1], px(0.), "top takes the line top");
        assert_eq!(tops[2] + px(20.), height, "bottom takes the line bottom");

        let (_, text_only) = images(&[]);
        let (tops, height) = images(&[(VerticalAlign::Top, text_only * 3.)]);
        assert_eq!(tops[0], px(0.), "a tall top image starts at the line top");
        assert_eq!(height, text_only * 3., "and grows the line downward only");
    }

    /// Line breaking must see the width of an inline code span in its own
    /// family. With a body-font-only wrapper the span below is measured at
    /// half its shaped width, the line is kept whole, and the flow reports a
    /// width past `wrap_width`.
    #[test]
    fn inline_code_near_the_wrap_width_does_not_overflow_the_flow() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{AbsoluteLength, Empty, HighlightStyle, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);

        let font_size = px(10.);
        let text_style = TextStyle {
            font_family: SharedString::from(BODY),
            font_size: AbsoluteLength::Pixels(font_size),
            ..Default::default()
        };
        let lead = SharedString::from("See ");
        let tail_text = " with code_span_here end";
        let code = tail_text.find("code_span_here").unwrap();
        let code_range = code..code + "code_span_here".len();
        let code_highlight = InlineHighlight {
            style: HighlightStyle::default(),
            font_family: Some(SharedString::from(MONO)),
            font_size_scale: None,
            code_style: None,
            ..Default::default()
        };
        let items = vec![
            MeasureItem::Text {
                text: lead,
                links: Arc::default(),
                highlights: Arc::default(),
            },
            MeasureItem::Image {
                source: SharedUri::from("https://example.com/badge.png").into(),
                alt: SharedString::default(),
                width: None,
                height: None,
                vertical_align: VerticalAlign::default(),
            },
            MeasureItem::Text {
                text: SharedString::from(tail_text),
                links: Arc::default(),
                highlights: Arc::from([(code_range, code_highlight)]),
            },
        ];
        let image_size = size(px(10.), px(10.));
        let image_sizes = vec![None, Some(image_size), None];
        // Body text, the image and the mono span fill the wrap width exactly;
        // the trailing "end" only fits if the span is under-measured.
        let wrap_width = WideMonoTextSystem::width_of("See  with  ", BODY, font_size)
            + image_size.width
            + WideMonoTextSystem::width_of("code_span_here", MONO, font_size);

        let layout = window.update(|_, window, cx| {
            layout_flow(
                &items,
                &image_sizes,
                &text_style,
                Some(wrap_width),
                window,
                cx,
            )
        });

        assert!(
            layout.size.width <= wrap_width,
            "flow width {:?} exceeds wrap width {:?}",
            layout.size.width,
            wrap_width
        );
        let mono_fragment_width = layout
            .fragments
            .iter()
            .find_map(|fragment| match fragment {
                PositionedFragment::Text { text, size, .. } if text.contains("code_span_here") => {
                    Some(size.width)
                }
                _ => None,
            })
            .expect("the code span is laid out as a text fragment");
        assert!(
            mono_fragment_width >= WideMonoTextSystem::width_of("code_span_here", MONO, font_size),
            "the code span fragment is shaped in the mono family"
        );
        // The image sits vertically centred in its line, so line membership is
        // read off the text fragments only.
        let text_lines = layout
            .fragments
            .iter()
            .filter_map(|fragment| match fragment {
                PositionedFragment::Text { text, origin, .. } => Some((text.trim(), origin.y)),
                PositionedFragment::Image { .. } | PositionedFragment::Object { .. } => None,
            })
            .collect::<Vec<_>>();
        let first_y = text_lines[0].1;
        assert!(
            text_lines
                .iter()
                .any(|(text, y)| text.contains("code_span_here") && *y == first_y),
            "the span stays on the first line: {text_lines:?}"
        );
        assert!(
            text_lines
                .iter()
                .any(|(text, y)| *text == "end" && *y > first_y),
            "the trailing word wraps to a second line: {text_lines:?}"
        );
    }
    /// The text of each row of `layout`, with an image or object as `▣`.
    fn row_texts(layout: &InlineFlowLayout) -> Vec<String> {
        let mut rows: Vec<(Pixels, String)> = Vec::new();
        for fragment in &layout.fragments {
            let (top, text) = match fragment {
                PositionedFragment::Text {
                    selection_bounds,
                    text,
                    ..
                } => (selection_bounds.top(), text.to_string()),
                PositionedFragment::Object {
                    selection_bounds, ..
                } => (selection_bounds.top(), "▣".to_string()),
                PositionedFragment::Image { origin, .. } => (origin.y, "▣".to_string()),
            };
            match rows.last_mut() {
                Some((row_top, row)) if *row_top == top => row.push_str(&text),
                _ => rows.push((top, text)),
            }
        }
        rows.into_iter().map(|(_, row)| row).collect()
    }

    /// Kerning sets a shaped run narrower than the sum of its characters
    /// measured one at a time, which is what the line wrapper adds up. A word
    /// that fits once shaped stays on its line, as in GPUI's plain text, and
    /// one that does not still wraps.
    #[test]
    fn a_word_that_fits_once_kerned_stays_on_the_line() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem, with_kerning};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(10.)),
            ..Default::default()
        };
        let mut rows = |text: &str, kerning: f32, width: f32| {
            let items = vec![MeasureItem::Text {
                text: SharedString::from(text.to_string()),
                links: Arc::default(),
                highlights: Arc::default(),
            }];
            let layout = with_kerning(kerning, || {
                window.update(|_, window, cx| {
                    layout_flow(&items, &[None], &style, Some(px(width)), window, cx)
                })
            });
            row_texts(&layout)
        };

        // 5px a character alone, 1px of kerning between neighbours: "aa bb "
        // adds up to 30px and is shaped at 24px.
        assert_eq!(rows("aa bb cc", 100., 27.), ["aa bb ", "cc"]);
        assert_eq!(
            rows("aa bb cc", 100., 24.),
            ["aa bb ", "cc"],
            "exactly as wide"
        );
        assert_eq!(
            rows("aa bb cc", 100., 23.5),
            ["aa ", "bb cc"],
            "just too narrow"
        );
        // GPUI caches shaped lines by their text, so this one is new text.
        assert_eq!(rows("dd ee ff", 0., 27.), ["dd ", "ee ff"], "no kerning");
        assert_eq!(rows("aa bb cc", 100., 20.), ["aa ", "bb ", "cc"]);
        // A word moved up keeps its closing mark: no break comes before it.
        // "aa bb. " is shaped at 28px; at 26px its space does not fit, which
        // GPUI's plain text wraps before "bb." too.
        assert_eq!(rows("aa bb. cc", 100., 28.), ["aa bb. ", "cc"]);
        assert_eq!(rows("aa bb. cc", 100., 26.), ["aa ", "bb. cc"]);
        assert_eq!(rows("aa (bb) cc", 100., 32.), ["aa (bb) ", "cc"]);
    }

    /// A paragraph with an inline object wraps its text where GPUI's plain
    /// text layout wraps the same text, at every width, when kerning makes
    /// shaped runs narrower than their summed characters.
    #[test]
    fn a_paragraph_with_an_object_wraps_like_plain_text_when_kerned() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem, with_kerning};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let font_size = px(10.);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(font_size),
            ..Default::default()
        };
        let text = "The quick brown fox jumps over the lazy dog, and then it naps. \
            Wrapping should not change when an object joins the paragraph.";
        let items = vec![
            MeasureItem::Text {
                text: SharedString::from(format!("{text}\n")),
                links: Arc::default(),
                highlights: Arc::default(),
            },
            MeasureItem::Image {
                source: SharedUri::from("https://example.com/formula.png").into(),
                alt: SharedString::default(),
                width: None,
                height: None,
                vertical_align: VerticalAlign::default(),
            },
        ];
        let image_sizes = [None, Some(size(px(12.), px(12.)))];

        let mut differ = Vec::new();
        for width in (60..=300).map(|n| px(n as f32)) {
            let (flow, plain) = with_kerning(60., || {
                window.update(|_, window, cx| {
                    let flow = layout_flow(&items, &image_sizes, &style, Some(width), window, cx);
                    let lines = window
                        .text_system()
                        .shape_text(
                            SharedString::from(text),
                            font_size,
                            &[style.to_run(text.len())],
                            Some(width),
                            None,
                        )
                        .unwrap();
                    let line = &lines[0];
                    let mut plain = Vec::new();
                    let mut start = 0;
                    for boundary in line.wrap_boundaries() {
                        let end = line.unwrapped_layout.runs[boundary.run_ix].glyphs
                            [boundary.glyph_ix]
                            .index;
                        plain.push(text[start..end].to_string());
                        start = end;
                    }
                    plain.push(text[start..].to_string());
                    (flow, plain)
                })
            });
            let mut rows = row_texts(&flow);
            assert_eq!(rows.pop().as_deref(), Some("▣"), "at {width:?}");
            if rows != plain {
                differ.push((width, rows, plain));
            }
        }
        assert!(differ.is_empty(), "{differ:#?}");
    }

    #[test]
    fn a_period_or_space_after_inline_code_as_wide_as_the_line_stays_on_it() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{AbsoluteLength, Empty, HighlightStyle, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let font_size = px(10.);
        let text_style = TextStyle {
            font_family: SharedString::from(BODY),
            font_size: AbsoluteLength::Pixels(font_size),
            ..Default::default()
        };
        let code_highlight = InlineHighlight {
            style: HighlightStyle::default(),
            font_family: Some(SharedString::from(MONO)),
            font_size_scale: None,
            code_style: None,
            ..Default::default()
        };
        let mut lines = |text: &'static str, span: &str| {
            let code = text.find(span).unwrap();
            let items = vec![MeasureItem::Text {
                text: SharedString::from(text),
                links: Arc::default(),
                highlights: Arc::from([(code..code + span.len(), code_highlight.clone())]),
            }];
            let wrap_width = WideMonoTextSystem::width_of(span, MONO, font_size);
            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &[None], &text_style, Some(wrap_width), window, cx)
            });
            let mut lines: Vec<(Pixels, String)> = Vec::new();
            for fragment in &layout.fragments {
                if let PositionedFragment::Text { text, origin, .. } = fragment {
                    match lines.last_mut() {
                        Some((y, line)) if *y == origin.y => line.push_str(&text),
                        _ => lines.push((origin.y, text.to_string())),
                    }
                }
            }
            let lines = lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>();
            (lines, layout.size.width <= wrap_width)
        };

        assert_eq!(
            lines("It's transform_columns. Next.", "transform_columns").0,
            ["It's ", "transform_columns. ", "Next."]
        );
        assert_eq!(
            lines("It's transform_columns. Next.", "transform_columns."),
            (
                vec!["It's ".into(), "transform_columns. ".into(), "Next.".into()],
                true
            )
        );
        let (wrapped, _) = lines("Use transform_columns:a now", "transform_columns:a");
        let wrapped: Vec<_> = wrapped.iter().map(|line| line.trim()).collect();
        assert_eq!(wrapped, ["Use", "transform_columns:a", "now"]);
    }
    #[test]
    fn long_inline_code_wraps_in_mixed_flow() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{Empty, TestApp};
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(10.)),
            ..Default::default()
        };
        for text in [
            "one two three four five six",
            "very_long_unbroken_identifier",
            "你好世界你好世界你好世界",
            "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}",
        ] {
            let items = vec![
                MeasureItem::Image {
                    source: SharedUri::from("https://example.com/icon.png").into(),
                    alt: SharedString::default(),
                    width: None,
                    height: None,
                    vertical_align: VerticalAlign::default(),
                },
                MeasureItem::Text {
                    text: text.into(),
                    links: Arc::default(),
                    highlights: Arc::from([(
                        0..text.len(),
                        InlineHighlight {
                            font_family: Some(MONO.into()),
                            ..Default::default()
                        },
                    )]),
                },
            ];
            let image_sizes = vec![Some(size(px(10.), px(10.))), None];
            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &image_sizes, &style, Some(px(100.)), window, cx)
            });
            assert!(layout.size.width <= px(100.), "{text:?}: {:?}", layout.size);
            let reconstructed: String = layout
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                    _ => None,
                })
                .collect();
            assert_eq!(reconstructed, text);
        }
    }

    /// An oversized code word counts its insets once per line, not once per
    /// character, so it fills each line instead of wrapping at about half.
    /// Insets wider than a character make the wrapper overfill a line, which
    /// `line_ranges` then shrinks back to fit.
    #[test]
    fn long_inline_code_word_fills_each_line() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let font_size = px(10.);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(font_size),
            ..Default::default()
        };
        let text = "0123456789abcdefghijklmnopqrstuvwxyz0123";
        let char_width = WideMonoTextSystem::width_of("0", MONO, font_size);

        for (code_style, padding) in [
            (None, px(INLINE_CODE_PADDING * 2.)),
            (Some(StyleRefinement::default().px(px(12.))), px(24.)),
        ] {
            let items = vec![MeasureItem::Text {
                text: text.into(),
                links: Arc::default(),
                highlights: Arc::from([(
                    0..text.len(),
                    InlineHighlight {
                        font_family: Some(MONO.into()),
                        font_size_scale: Some(1.),
                        code_style,
                        ..Default::default()
                    },
                )]),
            }];
            let wrap_width = char_width * 9. + padding;

            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &[None], &style, Some(wrap_width), window, cx)
            });

            let lines = layout
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                lines,
                ["012345678", "9abcdefgh", "ijklmnopq", "rstuvwxyz", "0123"],
                "padding {padding:?}"
            );
            assert!(layout.size.width <= wrap_width, "{:?}", layout.size);
        }
    }

    /// One chunk of a streamed reply, with `code` and **bold** marks.
    const CHUNK: &str = "Some prose with `inline code` and **bold text** here. ";

    /// One text item from `source`, with its `code` and **bold** marked the
    /// way the Markdown renderer marks them.
    fn marked_text(source: &str) -> MeasureItem {
        use gpui::{FontWeight, HighlightStyle};

        let mut text = String::new();
        let mut highlights = Vec::new();
        for (ix, part) in source.split('`').enumerate() {
            let start = text.len();
            if ix % 2 == 1 {
                text.push_str(part);
                highlights.push((
                    start..text.len(),
                    super::super::inline::test_fonts::inline_code_layout_highlight(
                        HighlightStyle::default(),
                        Some(0.875),
                    ),
                ));
                continue;
            }
            for (ix, part) in part.split("**").enumerate() {
                let start = text.len();
                text.push_str(part);
                if ix % 2 == 1 {
                    highlights.push((
                        start..text.len(),
                        InlineHighlight::from(HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        }),
                    ));
                }
            }
        }
        MeasureItem::Text {
            text: text.into(),
            links: Arc::default(),
            highlights: highlights.into(),
        }
    }

    /// A wrapped line looks at what is on it, not at the rest of its
    /// paragraph: a reply twice as long is twice the work to lay out, where
    /// rescanning the rest for every line made it four times.
    #[test]
    fn a_wrapped_line_costs_what_is_on_it() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(10.)),
            ..Default::default()
        };
        let mut work = |chunks: usize| {
            let items = vec![marked_text(&CHUNK.repeat(chunks))];
            let before = LINE_WORK.with(|work| work.get());
            let layout = window.update(|_, window, cx| {
                layout_flow(&items, &[None], &style, Some(px(200.)), window, cx)
            });
            let mut rows = layout
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Text {
                        selection_bounds, ..
                    } => Some(selection_bounds.top()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            rows.dedup();
            (LINE_WORK.with(|work| work.get()) - before, rows.len())
        };

        let (short, short_lines) = work(40);
        let (long, _) = work(80);

        assert!(short_lines > 40, "the reply wraps into {short_lines} lines");
        assert!(
            long * 2 < short * 5,
            "{short} units for 40 chunks, {long} for 80"
        );
    }

    /// A line hands the wrapper its hard line only up to a cut, and a longer
    /// stretch when that holds no break. It must break where the wrapper
    /// breaks the whole rest of the hard line.
    #[test]
    fn a_line_cut_short_for_the_wrapper_breaks_where_the_whole_rest_does() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Empty, IndentAdjustment, TestApp, font};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        // A space then a final quote breaks only when a letter follows. The
        // quote ends at the first line's reach, so a cut there would hide
        // the letter that decides it.
        let quote = "and a « quoted »";
        let lead = "Some prose here. ".repeat(20);
        let prose = format!(
            "{}{quote}here, 1.5 $(10) “words”. {lead}",
            &lead[..FIRST_WRAP_REACH - quote.len()]
        );
        let cjk = "中文段落，包含全角标点。还有「引号」和更多文字！".repeat(12);
        let marks = "e\u{301}e\u{301} 👍🏽 a\u{308}b ".repeat(30);
        let (head, tail) = prose.split_at(prose.find(" here").unwrap());
        // `None` is a 400-byte element, such as a code span, with no cut.
        let fixtures = [
            vec![Some(&*prose)],
            vec![Some(&*cjk)],
            vec![Some(&*marks)],
            vec![Some(head), None, Some(tail)],
        ];
        window.update(|_, window, _| {
            let mut wrapper = window.text_system().line_wrapper(font(BODY), px(10.));
            for (fixture, parts) in fixtures.iter().enumerate() {
                // A break at each of the first 300 characters, past the first reach.
                for width in (0..300).map(|n| px(2.5 + 5. * n as f32)) {
                    let element = || WrapLineFragment::element(px(300.), 400);
                    let parts = parts
                        .iter()
                        .map(|part| part.map_or_else(element, WrapLineFragment::text));
                    let mut fragments = WrapFragments::new(parts.collect());
                    let len = fragments.len;
                    let mut start = 0;
                    while start < len {
                        fragments.start_line(start);
                        let whole = wrapper
                            .wrap_line(
                                &fragments.fragments[fragments.ix..],
                                width,
                                IndentAdjustment::SameIndent,
                            )
                            .next()
                            .map_or(len, |boundary| (start + boundary.ix).min(len));
                        let end = fragments.next_wrap(&mut wrapper, width, start, len);
                        assert_eq!(end, whole, "fixture {fixture} at {width:?} from {start}");
                        start = end;
                    }
                }
            }
        });
    }

    #[test]
    fn inline_code_line_is_as_tall_as_a_plain_line_when_glyphs_overflow_it() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Empty, HighlightStyle, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(40.)),
            line_height: px(30.).into(),
            ..Default::default()
        };
        let items = vec![MeasureItem::Text {
            text: "a code z".into(),
            links: Arc::default(),
            highlights: Arc::from([(
                2..6,
                super::super::inline::test_fonts::inline_code_layout_highlight(
                    HighlightStyle::default(),
                    Some(0.875),
                ),
            )]),
        }];
        // The 40px glyphs are taller than the 30px line. A plain text line
        // keeps the line height and lets them overflow, so a line with
        // inline code must not grow to fit them.
        window.update(|_, window, cx| {
            let layout = layout_flow(&items, &[None], &style, None, window, cx);
            assert_eq!(layout.size.height, window.pixel_snap(px(30.)));
        });
    }

    #[test]
    fn inline_code_style_keeps_equal_size_prose_separate_and_measures_its_box() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{Empty, HighlightStyle, TestApp, rems};
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        for rem_size in [px(14.), px(28.)] {
            window.update(|_, window, cx| {
                window.set_rem_size(rem_size);
                let text_style = TextStyle {
                    font_family: BODY.into(),
                    font_size: rem_size.into(),
                    ..Default::default()
                };
                let code_style = StyleRefinement::default()
                    .text_size(rems(1.))
                    .px(rems(0.25))
                    .py(rems(0.125))
                    .bg(gpui::red())
                    .border_1()
                    .border_color(gpui::blue())
                    .rounded(rems(0.25));
                let highlight = InlineHighlight {
                    font_family: Some(MONO.into()),
                    font_size_scale: Some(0.875),
                    code_style: Some(code_style.clone()),
                    baseline_shift_em: None,
                    style: HighlightStyle {
                        background_color: Some(gpui::green()),
                        ..Default::default()
                    },
                };
                let items = vec![MeasureItem::Text {
                    text: "before code after".into(),
                    links: Arc::default(),
                    highlights: Arc::from([(7..11, highlight)]),
                }];
                let layout = layout_flow(&items, &[None], &text_style, None, window, cx);
                assert_eq!(layout.fragments.len(), 3);
                for fragment in &layout.fragments {
                    let PositionedFragment::Text {
                        text,
                        size,
                        font_size,
                        code_background,
                        ..
                    } = fragment
                    else {
                        panic!("expected text");
                    };
                    assert_eq!(*font_size, rem_size);
                    if text.as_ref() == "code" {
                        let code = code_background.as_ref().expect("code box");
                        assert_eq!(code.style.background, code_style.background);
                        assert_eq!(code.style.border_color, Some(gpui::blue()));
                        assert_eq!(code.style.corner_radii, code_style.corner_radii);
                        assert_eq!(code.bounds.size.width, size.width);
                        assert_eq!(
                            size.width,
                            WideMonoTextSystem::width_of("code", MONO, rem_size)
                                + rem_size * 0.5
                                + px(2.)
                        );
                    } else {
                        assert!(code_background.is_none());
                        assert_eq!(
                            size.width,
                            WideMonoTextSystem::width_of(text, BODY, rem_size)
                        );
                    }
                }
                // The same insets must be included by wrapping, not just drawing.
                let wrap_width = WideMonoTextSystem::width_of("before ", BODY, rem_size)
                    + WideMonoTextSystem::width_of("code", MONO, rem_size)
                    + rem_size * 0.5
                    + px(1.);
                let wrapped =
                    layout_flow(&items, &[None], &text_style, Some(wrap_width), window, cx);
                assert!(wrapped.size.height > layout.size.height);
                assert!(wrapped.size.width <= wrap_width);
                let reconstructed = wrapped
                    .fragments
                    .iter()
                    .filter_map(|fragment| match fragment {
                        PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                        _ => None,
                    })
                    .collect::<String>();
                assert_eq!(reconstructed, "before code after");
            });
        }
    }

    #[test]
    fn inline_code_size_is_relative_and_uses_the_native_body_baseline() {
        use super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{Empty, HighlightStyle, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        // These are the 16px body size and the example-markdown preview's
        // 1.25x/1.5x inherited text-size zooms.
        for body_size in [16., 20., 24.] {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: AbsoluteLength::Pixels(px(body_size)),
                ..Default::default()
            };
            let items = vec![MeasureItem::Text {
                text: "a code z".into(),
                links: Arc::default(),
                highlights: Arc::from([(
                    2..6,
                    super::super::inline::test_fonts::inline_code_layout_highlight(
                        HighlightStyle::default(),
                        Some(0.875),
                    ),
                )]),
            }];
            window.update(|_, window, cx| {
                let layout = layout_flow(&items, &[None], &style, None, window, cx);
                let text_fragments = layout
                    .fragments
                    .iter()
                    .filter_map(|fragment| match fragment {
                        PositionedFragment::Text {
                            text,
                            font_size,
                            origin,
                            size,
                            ..
                        } => Some((text.as_ref(), *font_size, origin.y, *size)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(text_fragments.len(), 3);
                assert_eq!(text_fragments[0].1, px(body_size));
                assert_eq!(text_fragments[1].0, "code");
                assert_eq!(text_fragments[1].1, px(body_size * 0.875));
                // The code run's box stays inside the line, so whatever it
                // paints over its box cannot reach a neighboring line.
                assert!(text_fragments[1].2 >= Pixels::ZERO);
                assert!(text_fragments[1].2 + text_fragments[1].3.height <= layout.size.height);
                assert_eq!(
                    text_fragments[1].3.width,
                    WideMonoTextSystem::width_of("code", MONO, px(body_size * 0.875))
                        + px(INLINE_CODE_PADDING * 2.)
                );

                // GPUI paints shaped lines with positive `LineLayout::descent`.
                // Derive the ordinary body glyph baseline directly from that
                // native-compatible shaped line, rather than `baseline_offset`,
                // whose FontMetrics descent is intentionally signed.
                let body_runs = text_runs(1, &style, &[]);
                let body_line = shape_line("a".into(), px(body_size), &body_runs, window);
                let body_line_height = plain_line_height(&style, window.rem_size(), window);
                let plain_body_baseline = (body_line_height - body_line.ascent - body_line.descent)
                    / 2.
                    + body_line.ascent;
                // The smaller code run fits inside the body line, so the
                // line must be exactly as tall as a plain one.
                assert_eq!(
                    layout.size.height, body_line_height,
                    "{body_size}px line height"
                );
                let mut painted_glyph_baseline =
                    |fragment: &(&str, Pixels, Pixels, Size<Pixels>)| {
                        let runs = if fragment.0 == "code" {
                            text_runs(
                                fragment.0.len(),
                                &style,
                                &[(
                                    0..fragment.0.len(),
                                    super::super::inline::test_fonts::inline_code_layout_highlight(
                                        HighlightStyle::default(),
                                        Some(0.875),
                                    ),
                                )],
                            )
                        } else {
                            text_runs(fragment.0.len(), &style, &[])
                        };
                        let shaped = shape_line(fragment.0.into(), fragment.1, &runs, window);
                        fragment.2
                            + (fragment.3.height - shaped.ascent - shaped.descent) / 2.
                            + shaped.ascent
                    };

                // `origin` is passed unchanged to Inline::paint_origin, so this
                // checks the first body glyph's painted row position, not only
                // the enclosing paragraph height. It must agree with a normal
                // body line and with the adjacent inline-code glyph baseline.
                assert_eq!(
                    text_fragments[0].2,
                    Pixels::ZERO,
                    "{body_size}px body origin"
                );
                assert_eq!(
                    painted_glyph_baseline(&text_fragments[0]),
                    plain_body_baseline,
                    "{body_size}px body glyph baseline"
                );
                assert_eq!(
                    painted_glyph_baseline(&text_fragments[1]),
                    plain_body_baseline,
                    "{body_size}px code glyph baseline"
                );
            });
        }
    }

    #[test]
    fn superscript_and_subscript_layout_relative_to_body_baseline() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use super::super::node::{NodeContext, TextMark, mark_highlight};
        use gpui::{Empty, TestApp};

        fn painted_glyph_baseline(
            window: &mut Window,
            style: &TextStyle,
            text: &str,
            font_size: Pixels,
            origin_y: Pixels,
            box_size: Size<Pixels>,
            highlight: Option<&InlineHighlight>,
        ) -> (Pixels, Pixels, Pixels) {
            let runs = if let Some(highlight) = highlight {
                text_runs(text.len(), style, &[(0..text.len(), highlight.clone())])
            } else {
                text_runs(text.len(), style, &[])
            };
            let shaped = shape_line(text.into(), font_size, &runs, window);
            let baseline =
                origin_y + (box_size.height - shaped.ascent - shaped.descent) / 2. + shaped.ascent;
            let top = baseline - shaped.ascent;
            let bottom = baseline + shaped.descent;
            (baseline, top, bottom)
        }

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let node_cx = NodeContext::default();
        for body_size in [16., 20., 24.] {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: AbsoluteLength::Pixels(px(body_size)),
                ..Default::default()
            };
            let cases = [
                ("mc2", 2..3, TextMark::default().superscript(), true),
                ("H2O", 1..2, TextMark::default().subscript(), false),
            ];
            for (text, script_range, mark, above) in cases {
                window.update(|_, window, cx| {
                    let highlight = mark_highlight(&mark, &node_cx, cx);
                    let items = vec![MeasureItem::Text {
                        text: text.into(),
                        links: Arc::default(),
                        highlights: Arc::from([(script_range.clone(), highlight.clone())]),
                    }];
                    let layout = layout_flow(&items, &[None], &style, None, window, cx);
                    let body_line_height = plain_line_height(&style, window.rem_size(), window);
                    assert_eq!(layout.size.height, body_line_height);
                    let body_runs = text_runs(1, &style, &[]);
                    let body_line = shape_line("m".into(), px(body_size), &body_runs, window);
                    let plain_body_baseline =
                        (body_line_height - body_line.ascent - body_line.descent) / 2.
                            + body_line.ascent;
                    let script_highlight = Some(&highlight);
                    let fragments: Vec<_> = layout
                        .fragments
                        .iter()
                        .filter_map(|fragment| match fragment {
                            PositionedFragment::Text {
                                text,
                                font_size,
                                origin,
                                size,
                                ..
                            } => Some((text.to_string(), *font_size, origin.y, *size)),
                            _ => None,
                        })
                        .collect();
                    let body = fragments
                        .iter()
                        .find(|(t, size, _, _)| *size == px(body_size) && t.as_str() != "2")
                        .expect("body fragment");
                    let script = fragments
                        .iter()
                        .find(|(t, size, _, _)| t == "2" && *size < px(body_size))
                        .expect("script fragment");
                    assert!(script.1 < body.1, "{text}: script font smaller than body");
                    let (body_baseline, body_top, body_bottom) = painted_glyph_baseline(
                        window, &style, &body.0, body.1, body.2, body.3, None,
                    );
                    let (script_baseline, script_top, script_bottom) = painted_glyph_baseline(
                        window,
                        &style,
                        &script.0,
                        script.1,
                        script.2,
                        script.3,
                        script_highlight,
                    );
                    assert!(script_top >= Pixels::ZERO, "{text}: glyph top inside line");
                    assert!(
                        script_bottom <= layout.size.height,
                        "{text}: glyph bottom inside line"
                    );
                    assert!(body_top >= Pixels::ZERO);
                    assert!(body_bottom <= layout.size.height);
                    if above {
                        assert!(
                            body_baseline > script_baseline,
                            "{text} {body_size}px: superscript must sit above body baseline"
                        );
                    } else {
                        assert!(
                            script_baseline > body_baseline,
                            "{text} {body_size}px: subscript must sit below body baseline"
                        );
                    }
                    assert_eq!(body_baseline, plain_body_baseline, "body on line baseline");
                });
            }
        }
    }

    #[test]
    fn adjacent_superscript_and_subscript_shift_in_opposite_directions() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use super::super::node::{NodeContext, TextMark, mark_highlight};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let node_cx = NodeContext::default();
        window.update(|_, window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: AbsoluteLength::Pixels(px(16.)),
                ..Default::default()
            };
            let sup = mark_highlight(&TextMark::default().superscript(), &node_cx, cx);
            let sub = mark_highlight(&TextMark::default().subscript(), &node_cx, cx);
            let items = vec![MeasureItem::Text {
                text: "xab".into(),
                links: Arc::default(),
                highlights: Arc::from([(1..2, sup), (2..3, sub)]),
            }];
            let layout = layout_flow(&items, &[None], &style, None, window, cx);
            let y = |ch: char| {
                layout
                    .fragments
                    .iter()
                    .find_map(|fragment| match fragment {
                        PositionedFragment::Text { text, origin, .. }
                            if text.as_ref() == &ch.to_string() =>
                        {
                            Some(origin.y)
                        }
                        _ => None,
                    })
                    .expect("fragment")
            };
            let body_y = y('x');
            let super_y = y('a');
            let sub_y = y('b');
            assert!(
                super_y < body_y,
                "superscript above body: body={body_y:?} super={super_y:?}"
            );
            assert!(
                sub_y > body_y,
                "subscript below body: body={body_y:?} sub={sub_y:?}"
            );
            assert!(
                super_y < sub_y,
                "superscript above subscript on one line: super={super_y:?} sub={sub_y:?}"
            );
        });
    }

    /// A superscript that wraps, or that is itself wrapped, stays above the
    /// body baseline of every line it lands on, and the lines stay the plain
    /// line height.
    #[test]
    fn wrapped_superscript_stays_above_each_lines_body_baseline() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use super::super::node::{NodeContext, TextMark, mark_highlight};
        use gpui::{Empty, TestApp};

        fn glyph_baseline(
            window: &mut Window,
            style: &TextStyle,
            text: &str,
            font_size: Pixels,
            origin_y: Pixels,
            box_size: Size<Pixels>,
            highlight: Option<&InlineHighlight>,
        ) -> Pixels {
            let runs = if let Some(highlight) = highlight {
                text_runs(text.len(), style, &[(0..text.len(), highlight.clone())])
            } else {
                text_runs(text.len(), style, &[])
            };
            let shaped = shape_line(text.into(), font_size, &runs, window);
            origin_y + (box_size.height - shaped.ascent - shaped.descent) / 2. + shaped.ascent
        }

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let node_cx = NodeContext::default();
        let font_size = px(16.);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(font_size),
            ..Default::default()
        };
        window.update(|_, window, cx| {
            let superscript = mark_highlight(&TextMark::default().superscript(), &node_cx, cx);
            let body_line_height = plain_line_height(&style, window.rem_size(), window);
            let body_line = shape_line(
                "x".into(),
                font_size,
                &text_runs(1, &style, &[]),
                window,
            );
            let plain_body_baseline = (body_line_height - body_line.ascent - body_line.descent)
                / 2.
                + body_line.ascent;
            let mut check = |text: &str,
                             script: Range<usize>,
                             wrap_of: &str,
                             rows: &[&str],
                             expected_script_fragments: usize| {
                let items = vec![MeasureItem::Text {
                    text: text.into(),
                    links: Arc::default(),
                    highlights: Arc::from([(script, superscript.clone())]),
                }];
                let layout = layout_flow(
                    &items,
                    &[None],
                    &style,
                    Some(WideMonoTextSystem::width_of(wrap_of, BODY, font_size)),
                    window,
                    cx,
                );
                assert_eq!(row_texts(&layout), rows, "{text}");
                assert_eq!(
                    layout.size.height,
                    body_line_height * rows.len() as f32,
                    "{text}: wrapped script must not grow the line box"
                );
                let mut script_fragments = 0;
                for fragment in &layout.fragments {
                    let PositionedFragment::Text {
                        text,
                        font_size,
                        origin,
                        size,
                        highlights,
                        selection_bounds,
                        ..
                    } = fragment
                    else {
                        continue;
                    };
                    let Some((_, highlight)) = highlights
                        .iter()
                        .find(|(_, highlight)| highlight.baseline_shift_em.is_some())
                    else {
                        continue;
                    };
                    if text.trim().is_empty() {
                        continue;
                    }
                    script_fragments += 1;
                    let baseline = glyph_baseline(
                        window,
                        &style,
                        text,
                        *font_size,
                        origin.y,
                        *size,
                        Some(highlight),
                    );
                    let line_baseline = selection_bounds.top() + plain_body_baseline;
                    let shift = highlight
                        .baseline_shift_em
                        .expect("a script highlight carries a baseline shift");
                    assert!(
                        line_baseline - baseline > *font_size * shift / 2.,
                        "{text:?} baseline {baseline:?} must sit above its line body baseline {line_baseline:?}"
                    );
                }
                assert_eq!(
                    script_fragments, expected_script_fragments,
                    "{text}: non-empty script fragments"
                );
            };

            // "aaaa bbbb " fills the line, so "x2" wraps together onto line 2.
            check(
                "aaaa bbbb x2",
                11..12,
                "aaaa bbbb ",
                &["aaaa bbbb ", "x2"],
                1,
            );
            // The break is inside the superscript, after "aaa ".
            check("xaaa bbb", 1..8, "xaaa ", &["xaaa ", "bbb"], 2);
        });
    }

    #[test]
    fn hanging_punctuation_does_not_split_inline_code_element_or_panic_on_cjk() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Empty, TestApp};

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(10.)),
            ..Default::default()
        };
        let source = "prefixword_long `. bar_code`与))))))))";
        let items = vec![marked_text(source)];
        let layout = window.update(|_, window, cx| {
            layout_flow(&items, &[None], &style, Some(px(100.)), window, cx)
        });
        let reconstructed: String = layout
            .fragments
            .iter()
            .filter_map(|fragment| match fragment {
                PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(reconstructed, source.replace('`', ""));
    }
}
