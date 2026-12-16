#[cfg(test)]
mod fade_highlights_tests {
    use super::*;
    use gpui::Styled as _;

    #[test]
    fn fades_text_and_background_only_inside_the_range() {
        let code = InlineHighlight::from(HighlightStyle {
            background_color: Some(gpui::red()),
            ..Default::default()
        });
        let combined = fade_highlights(vec![(0..4, code)], &[(2..6, 0.5)]);

        let ranges: Vec<_> = combined.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, vec![0..2, 2..4, 4..6]);

        let (_, untouched) = &combined[0];
        assert_eq!(untouched.style.fade_out, None);
        assert_eq!(untouched.style.background_color.unwrap().a, 1.0);

        let (_, faded_code) = &combined[1];
        assert_eq!(faded_code.style.fade_out, Some(0.5));
        assert_eq!(faded_code.style.background_color.unwrap().a, 0.5);

        let (_, faded_text) = &combined[2];
        assert_eq!(faded_text.style.fade_out, Some(0.5));
        assert!(faded_text.style.background_color.is_none());
    }

    #[test]
    fn fades_explicit_decoration_colors_with_the_text() {
        let link = InlineHighlight::from(HighlightStyle {
            underline: Some(gpui::UnderlineStyle {
                color: Some(gpui::blue()),
                ..Default::default()
            }),
            strikethrough: Some(gpui::StrikethroughStyle {
                color: Some(gpui::red()),
                ..Default::default()
            }),
            ..Default::default()
        });
        let combined = fade_highlights(vec![(0..4, link)], &[(0..4, 0.75)]);

        let (_, faded) = &combined[0];
        assert_eq!(faded.style.underline.unwrap().color.unwrap().a, 0.25);
        assert_eq!(faded.style.strikethrough.unwrap().color.unwrap().a, 0.25);
    }

    #[test]
    fn fades_inline_code_style_background_and_border() {
        let code = InlineHighlight {
            code_style: Some(
                StyleRefinement::default()
                    .bg(gpui::red())
                    .border_color(gpui::blue()),
            ),
            ..InlineHighlight::from(HighlightStyle {
                background_color: Some(gpui::red()),
                ..Default::default()
            })
        };
        let combined = fade_highlights(vec![(0..4, code)], &[(0..4, 0.75)]);

        let (_, faded) = &combined[0];
        assert_eq!(faded.style.background_color.unwrap().a, 0.25);
        assert_eq!(
            faded
                .code_style
                .as_ref()
                .unwrap()
                .background
                .as_ref()
                .unwrap()
                .color()
                .unwrap()
                .as_solid()
                .unwrap()
                .a,
            0.25
        );
        assert_eq!(
            faded.code_style.as_ref().unwrap().border_color.unwrap().a,
            0.25
        );
    }

    #[test]
    fn no_fades_leave_highlights_untouched() {
        let bold = InlineHighlight::from(HighlightStyle {
            font_weight: Some(gpui::FontWeight::BOLD),
            ..Default::default()
        });
        let highlights = vec![(1..3, bold)];
        assert_eq!(fade_highlights(highlights.clone(), &[]), highlights);
    }
}

#[cfg(test)]
mod line_bounds_tests {
    use super::*;
    use super::{
        test_draw::in_prepaint,
        test_fonts::{BODY, WideMonoTextSystem},
    };
    use gpui::{AvailableSpace, TestApp, size};

    /// The character walk this replaced, kept as the oracle: one box per
    /// character from `position_for_index`, unioned per row.
    fn by_character(
        text: &str,
        text_layout: &TextLayout,
        line_height: Pixels,
        mask_bounds: Bounds<Pixels>,
    ) -> Vec<Bounds<Pixels>> {
        let mut line_bounds = Vec::new();
        let mut current_line_y = None;
        let mut current_bounds: Option<Bounds<Pixels>> = None;
        let mut offset = 0;
        for c in text.chars() {
            let next_offset = offset + c.len_utf8();
            let Some(pos) = text_layout.position_for_index(offset) else {
                offset = next_offset;
                continue;
            };
            let mut char_width = line_height.half();
            if let Some(next_pos) = text_layout.position_for_index(next_offset)
                && next_pos.y == pos.y
            {
                char_width = next_pos.x - pos.x;
            }
            let bounds = Bounds::from_corners(pos, point(pos.x + char_width, pos.y + line_height))
                .intersect(&mask_bounds);
            if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                if current_line_y == Some(pos.y) {
                    if let Some(current) = current_bounds.as_mut() {
                        *current = current.union(&bounds);
                    }
                } else {
                    if let Some(current) = current_bounds.take() {
                        line_bounds.push(current);
                    }
                    current_line_y = Some(pos.y);
                    current_bounds = Some(bounds);
                }
            }
            offset = next_offset;
        }
        if let Some(current) = current_bounds {
            line_bounds.push(current);
        }
        line_bounds
    }

    #[test]
    fn row_walk_matches_the_character_walk() {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16.).into(),
                ..Default::default()
            };
            let origin = point(px(7.), px(11.));
            let mask = Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(1000.)));
            let clipped = Bounds::new(point(px(20.), px(30.)), size(px(50.), px(60.)));
            for text in [
                "",
                "one row",
                "a long paragraph that wraps onto several rows of eight pixel glyphs",
                "first line\nsecond line that also wraps around\n\nfourth",
                "中文与 English 混排的一段文字也会换行",
                "trailing newline\n",
            ] {
                for wrap_width in [40., 100., 1000.] {
                    let runs = text_runs(text.len(), &style, &[]);
                    let styled =
                        StyledText::new(SharedString::from(text.to_string())).with_runs(runs);
                    let layout = styled.layout().clone();
                    let mut element = gpui::IntoElement::into_any_element(styled);
                    element.layout_as_root(
                        size(
                            AvailableSpace::Definite(px(wrap_width)),
                            AvailableSpace::MinContent,
                        ),
                        window,
                        cx,
                    );
                    element.prepaint_at(origin, window, cx);
                    let line_height = layout.line_height();
                    let painted_layout = PaintedSelectionLayout::new(&layout);
                    for mask in [mask, clipped] {
                        let expected = by_character(text, &layout, line_height, mask);
                        let actual = Inline::text_line_bounds(&painted_layout, line_height, mask);
                        let context = format!("{text:?} at {wrap_width}px in {mask:?}");
                        // The character walk placed a wrapped row's first
                        // character at the end of the row before it: that row's
                        // box started one glyph in, and a row holding only that
                        // one glyph had no box at all. The row walk covers every
                        // row from its start, so it may see more rows, never
                        // fewer, and agrees on every row the walk could see.
                        assert!(
                            actual.len() >= expected.len(),
                            "rows of {context}: {} < {}",
                            actual.len(),
                            expected.len()
                        );
                        for (row, expected) in expected.iter().enumerate() {
                            let actual = actual
                                .iter()
                                .find(|actual| actual.top() == expected.top())
                                .unwrap_or_else(|| panic!("row {row} of {context} is missing"));
                            assert_eq!(
                                actual.bottom(),
                                expected.bottom(),
                                "row {row} of {context}"
                            );
                            assert_eq!(actual.right(), expected.right(), "row {row} of {context}");
                            assert!(
                                actual.left() <= expected.left(),
                                "row {row} of {context} starts at {:?}, after {:?}",
                                actual.left(),
                                expected.left()
                            );
                        }
                        for actual in &actual {
                            assert_eq!(
                                actual.left(),
                                origin.x.max(mask.left()),
                                "left of {context}"
                            );
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod row_selection_tests {
    use super::*;
    use super::{
        test_draw::in_prepaint,
        test_fonts::{BODY, WideMonoTextSystem},
    };
    use gpui::{AvailableSpace, TestApp, size};

    /// The byte range each laid-out row holds, a row's trailing space included.
    fn rows(layout: &TextLayout) -> Vec<Range<usize>> {
        let mut rows = Vec::new();
        let mut line_start = 0;
        for line in layout.line_layouts() {
            let shaped = &line.unwrapped_layout;
            let mut row_start = line_start;
            for boundary in &line.wrap_boundaries {
                let end = line_start + shaped.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index;
                rows.push(row_start..end);
                row_start = end;
            }
            rows.push(row_start..line_start + line.len());
            line_start += line.len() + 1;
        }
        rows
    }

    #[test]
    fn dragging_across_a_row_selects_its_first_character() {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16.).into(),
                ..Default::default()
            };
            let origin = point(px(7.), px(11.));
            for text in [
                "Approve the draft first. Sending still requires the applicable approval.",
                "Reply sent.\nSending still requires the applicable approval.",
            ] {
                for wrap_width in [100., 200., 1000.] {
                    let runs = text_runs(text.len(), &style, &[]);
                    let styled =
                        StyledText::new(SharedString::from(text.to_string())).with_runs(runs);
                    let layout = styled.layout().clone();
                    let mut element = gpui::IntoElement::into_any_element(styled);
                    element.layout_as_root(
                        size(
                            AvailableSpace::Definite(px(wrap_width)),
                            AvailableSpace::MinContent,
                        ),
                        window,
                        cx,
                    );
                    element.prepaint_at(origin, window, cx);
                    let painted = PaintedSelectionLayout::new(&layout);
                    let line_height = layout.line_height();
                    for (row, range) in rows(&layout).into_iter().enumerate() {
                        let y = origin.y + line_height * (row as f32 + 0.5);
                        let before = point(origin.x - px(4.), y);
                        let after = point(origin.x + px(wrap_width + 40.), y);
                        let expected = text[range.clone()].trim_end_matches('\n');
                        for (start, end) in [(before, after), (after, before)] {
                            for selection in [
                                project_selection(text, &layout, None, start, end),
                                project_selection(text, &painted, None, start, end),
                            ] {
                                let selection = selection.expect("the row is selected");
                                let selected = &text[selection.start..selection.end];
                                assert_eq!(
                                    selected.trim_end_matches('\n'),
                                    expected,
                                    "row {row} of {text:?} at {wrap_width}px"
                                );
                            }
                        }
                    }
                }
            }
        });
    }

    /// The character walk `project_selection` replaced, kept as the oracle.
    fn project_selection_by_character(
        text: &str,
        text_layout: &TextLayout,
        selection_bounds: Option<Bounds<Pixels>>,
        selection_start: Point<Pixels>,
        selection_end: Point<Pixels>,
    ) -> Option<Selection> {
        if text.is_empty() {
            return None;
        }
        let line_height = text_layout.line_height();
        let (rows_top, rows_bottom) = match selection_bounds {
            Some(bounds) => (bounds.top(), bounds.bottom()),
            None => crate::text_selection::text_rows_extent(text_layout, line_height),
        };
        let band_top = selection_start.y.min(selection_end.y);
        let band_bottom = selection_start.y.max(selection_end.y);
        if rows_bottom <= band_top || rows_top > band_bottom {
            return None;
        }
        if band_top < rows_top && band_bottom >= rows_bottom && text_layout.len() >= text.len() {
            return Some((0..text.len()).into());
        }

        let row_left = text_layout.position_for_index(0).map(|origin| origin.x);
        let mut selection: Option<Selection> = None;
        for (offset, c) in text.char_indices() {
            let Some(mut pos) = text_layout.position_for_index(offset) else {
                continue;
            };
            let next_offset = offset + c.len_utf8();
            let mut char_width = line_height.half();
            match (text_layout.position_for_index(next_offset), row_left) {
                (Some(next_pos), _) if next_pos.y == pos.y => char_width = next_pos.x - pos.x,
                (Some(next_pos), Some(row_left)) if c != '\n' && next_pos.y > pos.y => {
                    pos = point(row_left, next_pos.y);
                    char_width = next_pos.x - row_left;
                }
                _ => {}
            }
            let selection_pos = selection_bounds.map_or(pos, |bounds| point(pos.x, bounds.top()));
            let selection_height =
                selection_bounds.map_or(line_height, |bounds| bounds.size.height);
            if point_in_text_selection(
                selection_pos,
                char_width,
                selection_start,
                selection_end,
                selection_height,
            ) {
                selection
                    .get_or_insert_with(|| Selection::new(offset, offset))
                    .end = next_offset;
            }
        }
        selection
    }

    #[test]
    fn row_projection_matches_the_character_walk() {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16.).into(),
                ..Default::default()
            };
            let origin = point(px(7.), px(11.3));
            let bold = InlineHighlight::from(HighlightStyle {
                font_weight: Some(gpui::FontWeight::BOLD),
                ..Default::default()
            });

            let cases: &[(&str, Vec<(Range<usize>, InlineHighlight)>)] = &[
                ("", vec![]),
                ("one row", vec![]),
                (
                    "a long paragraph that wraps onto several rows of eight pixel glyphs",
                    vec![(7..26, bold.clone()), (40..55, bold.clone())],
                ),
                (
                    "first line\nsecond line that also wraps around\n\nfourth",
                    vec![(11..28, bold)],
                ),
                ("中文与 English 混排的一段文字也会换行", vec![]),
                ("aé🙂z family 👨‍👩‍👧‍👦 e\u{0301} end", vec![]),
                ("trailing newline\n", vec![]),
                ("\n\n", vec![]),
                ("crlf line\r\nsecond wrapped line here\r\n", vec![]),
                ("aaaa b\nc", vec![]),
            ];

            for (text, highlights) in cases {
                for wrap_width in [40., 100., 1000.] {
                    let runs = text_runs(text.len(), &style, highlights);
                    let styled =
                        StyledText::new(SharedString::from((*text).to_string())).with_runs(runs);
                    let layout = styled.layout().clone();
                    let mut element = gpui::IntoElement::into_any_element(styled);
                    element.layout_as_root(
                        size(
                            AvailableSpace::Definite(px(wrap_width)),
                            AvailableSpace::MinContent,
                        ),
                        window,
                        cx,
                    );
                    element.prepaint_at(origin, window, cx);
                    let painted = PaintedSelectionLayout::new(&layout);
                    let line_height = layout.line_height();
                    let row_count = rows(&layout).len().max(1);
                    let fixed_bounds = Bounds::new(
                        point(origin.x, origin.y + px(3.)),
                        size(px(wrap_width), line_height + px(4.)),
                    );

                    // Sample y positions above, inside (mid & exact edges), and below the layout.
                    let mut ys = vec![origin.y - line_height, origin.y - px(0.5)];
                    for row in 0..row_count {
                        ys.push(origin.y + line_height * row as f32);
                        ys.push(origin.y + line_height * (row as f32 + 0.5));
                    }
                    ys.push(origin.y + line_height * row_count as f32);
                    ys.push(origin.y + line_height * (row_count as f32 + 1.));

                    let xs = [
                        origin.x - px(5.),
                        origin.x,
                        origin.x + px(12.),
                        origin.x + px(wrap_width * 0.5),
                        origin.x + px(wrap_width + 20.),
                    ];

                    for selection_bounds in [None, Some(fixed_bounds)] {
                        // Test single-row, exact-edge, multi-row, reversed, and enclosing drags.
                        let mut drags = Vec::new();
                        for &y in &ys {
                            drags.push((point(xs[0], y), point(xs[4], y)));
                            drags.push((point(xs[1], y), point(xs[3], y)));
                            drags.push((point(xs[3], y), point(xs[2], y)));
                            drags.push((point(xs[2], y), point(xs[2], y)));
                        }
                        for (i, &y0) in ys.iter().enumerate() {
                            for &y1 in ys.iter().skip(i + 1).step_by(2) {
                                drags.push((point(xs[1], y0), point(xs[3], y1)));
                                drags.push((point(xs[3], y1), point(xs[1], y0)));
                                drags.push((point(xs[4], y0), point(xs[0], y1)));
                                drags.push((point(xs[0], y0), point(xs[4], y1)));
                            }
                        }

                        for (start, end) in drags {
                            let expected = project_selection_by_character(
                                text,
                                &layout,
                                selection_bounds,
                                start,
                                end,
                            );
                            let actual_layout =
                                project_selection(text, &layout, selection_bounds, start, end);
                            let actual_painted =
                                project_selection(text, &painted, selection_bounds, start, end);
                            assert_eq!(
                                actual_layout, expected,
                                "TextLayout mismatch for {text:?} wrap={wrap_width} bounds={selection_bounds:?} start={start:?} end={end:?}"
                            );
                            assert_eq!(
                                actual_painted, expected,
                                "PaintedSelectionLayout mismatch for {text:?} wrap={wrap_width} bounds={selection_bounds:?} start={start:?} end={end:?}"
                            );
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod range_highlight_tests {
    use super::*;
    use super::{
        test_draw::in_prepaint,
        test_fonts::{BODY, WideMonoTextSystem},
    };
    use crate::text_selection::text_rows_extent;
    use gpui::{AvailableSpace, TestApp, size};

    /// Lays `text` out at `wrap_width` and returns the highlight boxes of
    /// `range` with rows aligned by `align`: the left and right edges past
    /// the text's origin, and the row.
    fn boxes(
        text: &'static str,
        wrap_width: f32,
        align: TextAlign,
        range: Range<usize>,
    ) -> Vec<(Pixels, Pixels, usize)> {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16.).into(),
                ..Default::default()
            };
            let styled = StyledText::new(SharedString::from(text)).with_runs(text_runs(
                text.len(),
                &style,
                &[],
            ));
            let layout = styled.layout().clone();
            let mut element = gpui::IntoElement::into_any_element(styled);
            element.layout_as_root(
                size(
                    AvailableSpace::Definite(px(wrap_width)),
                    AvailableSpace::MinContent,
                ),
                window,
                cx,
            );
            let origin = point(px(7.), px(11.));
            element.prepaint_at(origin, window, cx);
            let glyphs = glyph_boxes(&layout, align, layout.bounds().size.width);
            let expected = range_boxes(&glyphs, range.clone());
            let mut selection_boxes = Vec::new();
            selection_paint::visit(&layout, align, range, layout.bounds(), &mut None, |rect| {
                let row = ((rect.top() - origin.y) / layout.line_height()).round() as usize;
                selection_boxes.push((row, rect.left() - origin.x, rect.right() - origin.x));
            });
            assert_eq!(selection_boxes, expected);
            expected
                .into_iter()
                .map(|(row, left, right)| (left, right, row))
                .collect()
        })
    }

    /// The selection fast paths decide a whole inline from this extent, so it
    /// must start exactly at the first row the per-character walk tests and
    /// reach at least the bottom of the last one. It may reach further: a
    /// trailing empty line, or a last row whose only character the walk
    /// places at the end of the row before it, holds no row the walk tests.
    #[test]
    fn text_rows_extent_matches_the_character_walk() {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16.).into(),
                ..Default::default()
            };
            let origin = point(px(7.), px(11.3));
            for text in [
                "one row",
                "a long paragraph that wraps onto several rows of eight pixel glyphs",
                "first line\nsecond line that also wraps around\n\nfourth",
                "中文与 English 混排的一段文字也会换行",
                "trailing newline\n",
            ] {
                for wrap_width in [40., 100., 1000.] {
                    let runs = text_runs(text.len(), &style, &[]);
                    let styled =
                        StyledText::new(SharedString::from(text.to_string())).with_runs(runs);
                    let layout = styled.layout().clone();
                    let mut element = gpui::IntoElement::into_any_element(styled);
                    element.layout_as_root(
                        size(
                            AvailableSpace::Definite(px(wrap_width)),
                            AvailableSpace::MinContent,
                        ),
                        window,
                        cx,
                    );
                    element.prepaint_at(origin, window, cx);
                    // Taller than the layout's rows, as a window line height
                    // may be.
                    let line_height = layout.line_height() + px(3.);
                    let rows_y = text
                        .char_indices()
                        .filter_map(|(offset, _)| layout.position_for_index(offset))
                        .map(|position| position.y);
                    let top = rows_y.clone().fold(Pixels::MAX, Pixels::min);
                    let bottom = rows_y.fold(Pixels::MIN, Pixels::max) + line_height;

                    let (rows_top, rows_bottom) = text_rows_extent(&layout, line_height);
                    let context = format!("{text:?} at {wrap_width}px");
                    assert_eq!(rows_top, top, "top of {context}");
                    assert!(rows_bottom >= bottom, "bottom of {context}");
                }
            }
        });
    }

    #[test]
    fn a_highlight_starting_a_wrapped_row_paints_only_that_row() {
        // Three rows of "aaaa ", "bbbb ", "cccc".
        let text = "aaaa bbbb cccc";
        let rows = boxes(text, 45., TextAlign::Left, 0..text.len());
        assert_eq!(rows.len(), 3, "{rows:?}");

        let bbbb = text.find("bbbb").unwrap();
        let highlight = boxes(text, 45., TextAlign::Left, bbbb..bbbb + 4);
        assert_eq!(highlight.len(), 1, "{highlight:?}");
        assert_eq!(highlight[0].0, px(0.));
        assert_eq!(highlight[0].2, 1);

        // Across the wrap, each row only as far as its text.
        let across = boxes(text, 45., TextAlign::Left, 2..7);
        assert_eq!(across.len(), 2, "{across:?}");
        assert_eq!(across[0].1, rows[0].1);
        assert_eq!((across[1].0, across[1].2), (px(0.), 1));
    }

    #[test]
    fn selection_preserves_spaces_and_skips_empty_rows() {
        let text = "aa  \n\nbbbbb";
        let rows = boxes(text, 200., TextAlign::Left, 0..text.len());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].2, 2);
        let letters = boxes(text, 200., TextAlign::Left, 0..2);
        assert_eq!(rows[0].1, letters[0].1 * 2.);
        assert!(boxes(text, 200., TextAlign::Left, 4..6).is_empty());
    }

    #[test]
    fn highlights_after_a_hard_line_break_start_on_its_row() {
        // Rows "aa", "bbb cc": the break is one byte of the text, not a glyph.
        let text = "aa\nbbb cc";
        let bbb = text.find("bbb").unwrap();
        let aa = boxes(text, 1000., TextAlign::Left, 0..2);
        let highlight = boxes(text, 1000., TextAlign::Left, bbb..bbb + 3);
        assert_eq!(highlight.len(), 1, "{highlight:?}");
        assert_eq!(highlight[0].0, px(0.));
        assert_eq!(highlight[0].2, 1);
        // Three glyphs as wide as the two of "aa" and a half.
        assert_eq!(highlight[0].1, (aa[0].1 - aa[0].0) * 1.5);
    }

    #[test]
    fn highlights_follow_centered_and_right_aligned_rows() {
        // Rows "aaaa ", "bbbb ", "cc": the last is narrower than the text, so
        // alignment moves it.
        let text = "aaaa bbbb cc";
        let cc = text.find("cc").unwrap()..text.len();
        let widest = boxes(text, 45., TextAlign::Left, 0..5)[0].1;
        let left = boxes(text, 45., TextAlign::Left, cc.clone())[0];
        let center = boxes(text, 45., TextAlign::Center, cc.clone())[0];
        let right = boxes(text, 45., TextAlign::Right, cc)[0];
        let width = left.1 - left.0;
        assert!(width > px(0.) && width < widest, "{left:?} in {widest:?}");
        // GPUI aligns each row in the width of the laid-out text, the wrap
        // width here.
        let align_width = px(45.);
        assert_eq!(left.0, px(0.));
        assert_eq!(
            center,
            (
                (align_width - width) / 2.,
                (align_width + width) / 2.,
                left.2
            )
        );
        assert_eq!(right, (align_width - width, align_width, left.2));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GlyphBox, InlineHighlight, aligned_row_left, combine_highlights, point_in_text_selection,
        range_boxes, text_runs,
    };
    use gpui::{FontWeight, HighlightStyle, SharedString, TextAlign, TextStyle, point, px};
    use std::ops::Range;

    fn mono(style: HighlightStyle) -> InlineHighlight {
        InlineHighlight {
            style,
            font_family: Some(SharedString::from("Mono")),
            font_size_scale: None,
            code_style: None,
            baseline_shift_em: None,
        }
    }

    #[test]
    fn text_runs_shape_a_code_highlight_in_its_font_family() {
        let style = TextStyle {
            font_family: SharedString::from("Body"),
            ..Default::default()
        };
        let highlights = vec![(4..8, mono(HighlightStyle::default()))];

        let runs = text_runs(12, &style, &highlights);

        let families = runs
            .iter()
            .map(|run| (run.len, run.font.family.as_ref()))
            .collect::<Vec<_>>();
        assert_eq!(families, vec![(4, "Body"), (4, "Mono"), (4, "Body")]);
    }

    #[test]
    fn rows_align_the_way_gpui_paints_them() {
        let width = px(100.);
        assert_eq!(aligned_row_left(TextAlign::Left, width, px(40.)), px(0.));
        assert_eq!(aligned_row_left(TextAlign::Center, width, px(40.)), px(30.));
        assert_eq!(aligned_row_left(TextAlign::Right, width, px(40.)), px(60.));
    }

    fn glyph(text: Range<usize>, row: usize, left: f32, right: f32) -> GlyphBox {
        GlyphBox {
            text,
            row,
            left: px(left),
            right: px(right),
        }
    }

    #[test]
    fn range_boxes_join_the_glyphs_of_a_range_on_each_row() {
        // "ab cd" wrapped after the space, glyphs 8px wide.
        let glyphs = [
            glyph(0..1, 0, 0., 8.),
            glyph(1..2, 0, 8., 16.),
            glyph(2..3, 0, 16., 24.),
            glyph(3..4, 1, 0., 8.),
            glyph(4..5, 1, 8., 16.),
        ];
        let boxes = |range| range_boxes(&glyphs, range);
        assert_eq!(boxes(1..2), [(0, px(8.), px(16.))]);
        assert_eq!(boxes(0..5), [(0, px(0.), px(24.)), (1, px(0.), px(16.))]);
        // Starting at the wrap paints the next row only.
        assert_eq!(boxes(3..5), [(1, px(0.), px(16.))]);
        assert!(boxes(2..2).is_empty());
    }

    #[test]
    fn range_boxes_follow_right_to_left_glyphs() {
        // Three two-byte letters painted right to left: the first letter's
        // glyph is the rightmost.
        let glyphs = [
            glyph(0..2, 0, 16., 24.),
            glyph(2..4, 0, 8., 16.),
            glyph(4..6, 0, 0., 8.),
        ];
        assert_eq!(range_boxes(&glyphs, 0..2), [(0, px(16.), px(24.))]);
        assert_eq!(range_boxes(&glyphs, 2..6), [(0, px(0.), px(16.))]);
    }

    #[test]
    fn range_boxes_cover_a_glyph_drawing_part_of_the_range() {
        // A ligature drawing "fi" in one glyph.
        let glyphs = [glyph(0..2, 0, 0., 10.), glyph(2..3, 0, 10., 15.)];
        assert_eq!(range_boxes(&glyphs, 1..2), [(0, px(0.), px(10.))]);
    }

    #[test]
    fn combine_highlights_cuts_a_bold_span_at_the_code_boundary() {
        // `**bold `code`**`: the bold mark spans the code mark, so the
        // combined list carries the weight on both sides and the family on
        // the code side only.
        let bold = InlineHighlight::from(HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        });
        let combined = combine_highlights(
            vec![(0..10, bold)],
            vec![(6..10, mono(HighlightStyle::default()))],
        );

        assert_eq!(combined.len(), 2);
        assert_eq!(combined[0].0, 0..6);
        assert_eq!(combined[0].1.style.font_weight, Some(FontWeight::BOLD));
        assert_eq!(combined[0].1.font_family, None);
        assert_eq!(combined[1].0, 6..10);
        assert_eq!(combined[1].1.style.font_weight, Some(FontWeight::BOLD));
        assert_eq!(combined[1].1.font_family.as_deref(), Some("Mono"));
    }

    #[test]
    fn test_point_in_text_selection() {
        let line_height = px(20.);
        let char_width = px(10.);
        let start = point(px(50.), px(50.));
        let end = point(px(150.), px(150.));

        // First line but haft line height, true
        // | p --------|
        // | selection |
        // |-----------|
        assert!(point_in_text_selection(
            point(px(50.), px(40.)),
            char_width,
            start,
            end,
            line_height
        ));

        // First line in selection, true
        // | p --------|
        // | selection |
        // |-----------|
        assert!(point_in_text_selection(
            point(px(50.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        // First line, but left out of selection, false
        // p |-----------|
        //   | selection |
        //   |-----------|
        assert!(!point_in_text_selection(
            point(px(40.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        // First line but right out of selection, true
        // |-----------| p
        // | selection |
        // |-----------|
        assert!(point_in_text_selection(
            point(px(160.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));

        // Middle line in selection, true
        // |-----------|
        // |     p     |
        // |-----------|
        assert!(point_in_text_selection(
            point(px(100.), px(70.)),
            char_width,
            start,
            end,
            line_height
        ));
        // Middle line, but left out of selection, true
        //   |-----------|
        // p | selection |
        //   |-----------|
        assert!(point_in_text_selection(
            point(px(40.), px(70.)),
            char_width,
            start,
            end,
            line_height
        ));
        // Middle line, but right out of selection, true
        // |-----------|
        // | selection | p
        // |-----------|
        assert!(point_in_text_selection(
            point(px(160.), px(70.)),
            char_width,
            start,
            end,
            line_height
        ));

        // Last line in selection, true
        // |-----------|
        // | selection |
        // |------- p -|
        assert!(point_in_text_selection(
            point(px(100.), px(140.)),
            char_width,
            start,
            end,
            line_height
        ));
        // Last line, but left out of selection, true
        //
        //   |-----------|
        //   | selection |
        // p |-----------|
        assert!(point_in_text_selection(
            point(px(40.), px(140.)),
            char_width,
            start,
            end,
            line_height
        ));
        // Last line, but right out of selection, false
        // |-----------|
        // | selection |
        // |-----------| p
        assert!(!point_in_text_selection(
            point(px(160.), px(140.)),
            char_width,
            start,
            end,
            line_height
        ));

        // Out of vertical bounds (top), false
        //       p
        // |-----------|
        // | selection |
        // |-----------|
        assert!(!point_in_text_selection(
            point(px(100.), px(20.)),
            char_width,
            start,
            end,
            line_height
        ));
        // Out of vertical bounds (bottom), false
        // |-----------|
        // | selection |
        // |-----------|
        //       p
        assert!(!point_in_text_selection(
            point(px(100.), px(160.)),
            char_width,
            start,
            end,
            line_height
        ));
    }

    #[test]
    fn test_point_in_text_selection_reversed_drag_direction() {
        let line_height = px(20.);
        let char_width = px(10.);

        // Mouse down on lower line then drag upward to x=150.
        // Top line should follow current mouse x, bottom line should keep anchor x.
        let start = point(px(80.), px(150.));
        let end = point(px(150.), px(50.));

        // On top line, selection starts from top cursor x (150), so x=140 should be excluded.
        assert!(!point_in_text_selection(
            point(px(140.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(point_in_text_selection(
            point(px(150.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));

        // On bottom line, selection ends at anchor x (80), so x=90 should be excluded.
        assert!(point_in_text_selection(
            point(px(75.), px(140.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(!point_in_text_selection(
            point(px(80.), px(140.)),
            char_width,
            start,
            end,
            line_height
        ));
    }

    #[test]
    fn test_point_in_text_selection_same_visual_line_with_different_y() {
        let line_height = px(20.);
        let char_width = px(10.);
        let start = point(px(100.), px(55.));
        let end = point(px(60.), px(58.));

        assert!(!point_in_text_selection(
            point(px(40.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(point_in_text_selection(
            point(px(70.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(!point_in_text_selection(
            point(px(110.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
    }

    #[test]
    fn test_point_in_text_selection_same_visual_line_with_reversed_y() {
        let line_height = px(20.);
        let char_width = px(10.);
        let start = point(px(60.), px(58.));
        let end = point(px(100.), px(55.));

        assert!(!point_in_text_selection(
            point(px(40.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(point_in_text_selection(
            point(px(70.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
        assert!(!point_in_text_selection(
            point(px(110.), px(50.)),
            char_width,
            start,
            end,
            line_height
        ));
    }
}

#[cfg(test)]
mod retained_layout_tests {
    use gpui::Styled as _;
    use gpui::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, TestAppContext,
        Window, div, px,
    };

    use std::sync::{Arc, Mutex};

    use super::RETAINED_LAYOUTS;
    use crate::text::{TextView, TextViewState};

    /// `n` when `Inline` hands its shaped text over to the next frame, none
    /// when the engine carries measurements over itself.
    fn handed(n: usize) -> usize {
        if super::HAND_OVER_SHAPED_TEXT { n } else { 0 }
    }

    /// The same document shown twice in one window, as a preview beside the
    /// text: both `Inline`s share every `InlineState`.
    struct Twice {
        state: Entity<TextViewState>,
    }

    impl Render for Twice {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.))
                .child(TextView::new(&self.state))
                .child(TextView::new(&self.state))
        }
    }

    /// Without the hand-over rule the second copy's prepaint replaced the
    /// first copy's entry, and the first copy painted with the second's
    /// layout — at the second's bounds.
    #[gpui::test]
    fn the_same_paragraph_rendered_twice_in_a_frame_keeps_one_layout_and_paints_both(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, cx| Twice {
            state: cx
                .new(|cx| TextViewState::markdown("First paragraph.\n\nSecond **paragraph**.", cx)),
        });
        cx.run_until_parked();

        // Frame 1 fills the table, frame 2 reuses it; neither may lose the
        // shaped text of either copy (painting an unmeasured placeholder
        // panics inside GPUI).
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        let retained = RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len());
        assert_eq!(retained, handed(2), "one layout per paragraph state");
    }

    fn hand_over(
        text: &'static str,
        cleanup: Option<&crate::async_util::Sender<()>>,
    ) -> Arc<Mutex<super::InlineState>> {
        let state = Arc::new(Mutex::new(super::InlineState::default()));
        super::retain_layout(
            &state,
            super::RetainedLayout {
                state: Arc::downgrade(&state),
                styled_text: gpui::StyledText::new(text),
                text: text.into(),
                runs: Vec::new(),
                text_style: gpui::TextStyle::default(),
                scale_factor: 1.,
            },
            cleanup,
        );
        state
    }

    #[test]
    fn live_layouts_above_the_old_threshold_do_not_trigger_sweeps() {
        super::sweep_retained_layouts();
        let dropped_before = super::SWEPT_AT_DROPS.get();
        let sweeps_before = super::RETAINED_LAYOUT_SWEEPS.get();
        let states = (0..8192)
            .map(|_| hand_over("live paragraph", None))
            .collect::<Vec<_>>();
        assert_eq!(
            RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()),
            8192
        );

        // Hand the same layouts to the next frame without dropping any state.
        for state in &states {
            let retained = super::take_retained_layout(state).unwrap();
            super::retain_layout(state, retained, None);
        }
        // Other tests may drop states concurrently. Every sweep must consume
        // at least one new drop, regardless of how many live layouts we keep.
        let sweeps = super::RETAINED_LAYOUT_SWEEPS.get() - sweeps_before;
        let dropped = super::DROPPED_STATES
            .load(std::sync::atomic::Ordering::Acquire)
            .wrapping_sub(dropped_before);
        assert!(sweeps <= dropped, "{sweeps} sweeps for {dropped} drops");
        assert_eq!(
            RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()),
            8192
        );

        drop(states);
        super::sweep_retained_layouts();
        assert!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().is_empty()));
    }

    /// Tables are per thread and the drop count is global: a hand-over on
    /// another thread (tests run side by side) must not use up the drops
    /// that this thread's table still has to sweep.
    #[test]
    fn a_sweep_on_another_thread_leaves_this_threads_dead_layouts_to_it() {
        let dropped = hand_over("dropped", None);
        drop(dropped);
        // The other thread's state outlives this thread's next hand-over, so
        // its drop does not count as a new one here.
        let other = std::thread::spawn(|| hand_over("other thread", None))
            .join()
            .unwrap();
        let _kept = hand_over("kept", None);
        drop(other);

        let (retained, alive) = RETAINED_LAYOUTS.with(|layouts| {
            let layouts = layouts.borrow();
            let alive = layouts
                .values()
                .filter(|retained| retained.state.strong_count() > 0)
                .count();
            (layouts.len(), alive)
        });
        assert_eq!(
            (retained, alive),
            (1, 1),
            "only the live state's layout is left"
        );
    }

    #[gpui::test]
    fn a_background_drop_releases_layouts_without_another_hand_over(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let state = cx.update(|cx| {
            hand_over(
                "last paragraph",
                Some(&cx.global::<super::RetainedLayoutCleanup>().sender),
            )
        });
        assert_eq!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()), 1);

        cx.background_executor
            .spawn(async move { drop(state) })
            .detach();
        cx.run_until_parked();

        assert!(RETAINED_LAYOUTS.with(|layouts| layouts.borrow().is_empty()));
    }

    struct Once {
        state: Entity<TextViewState>,
    }

    impl Render for Once {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(300.)).child(TextView::new(&self.state))
        }
    }

    /// A paragraph with a code span is laid out by `InlineFlow`, as one
    /// `Inline` per wrapped fragment. The fragments' states have to outlive
    /// the frame, or every frame shapes the fragments again and leaves the
    /// table an entry nobody will take.
    #[gpui::test]
    fn inline_flow_fragments_keep_their_layouts_across_frames(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, cx| Once {
            state: cx.new(|cx| TextViewState::markdown("Call `foo` now.", cx)),
        });
        cx.run_until_parked();

        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        // "Call ", "foo" and " now.": three fragments on one line.
        let (retained, alive) = RETAINED_LAYOUTS.with(|layouts| {
            let layouts = layouts.borrow();
            (
                layouts.len(),
                layouts
                    .values()
                    .filter(|retained| retained.state.strong_count() > 0)
                    .count(),
            )
        });
        assert_eq!(retained, handed(3), "one layout per fragment");
        assert_eq!(
            alive,
            handed(3),
            "every retained layout belongs to a live fragment state"
        );
    }

    #[gpui::test]
    fn shortening_an_inline_flow_releases_obsolete_fragment_layouts(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let source = "word `code` ".repeat(100);
        let (view, cx) = cx.add_window_view(|_, cx| Once {
            state: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        cx.run_until_parked();
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        view.update(cx, |view, cx| {
            view.state.update(cx, |state, cx| {
                state.set_text("word `code` now", cx);
            });
        });
        cx.run_until_parked();
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        let alive = RETAINED_LAYOUTS.with(|layouts| {
            layouts
                .borrow()
                .values()
                .filter(|retained| retained.state.strong_count() > 0)
                .count()
        });
        assert_eq!(alive, handed(3), "one live layout per remaining fragment");
    }

    /// A text view that is dropped (a closed document, a list row that is
    /// gone) gives its shaped text back at the next frame, rather than once
    /// the table has filled up with thousands of paragraphs.
    #[gpui::test]
    fn dropping_a_text_view_releases_its_layouts(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let paragraphs = (0..40)
            .map(|index| format!("Paragraph {index} of the old document."))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|_, cx| Once {
            state: cx.new(|cx| TextViewState::markdown(&paragraphs, cx)),
        });
        cx.run_until_parked();
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        view.update(cx, |view, cx| {
            view.state = cx.new(|cx| TextViewState::markdown("A new document.", cx));
            cx.notify();
        });
        cx.run_until_parked();

        // The old state drops once nothing holds it (its background parse,
        // the last frame's elements); the first hand-over after that sweeps
        // it. Each frame draws the new paragraph, so it hands one over.
        let count = || {
            RETAINED_LAYOUTS.with(|layouts| {
                let layouts = layouts.borrow();
                let alive = layouts
                    .values()
                    .filter(|retained| retained.state.strong_count() > 0)
                    .count();
                (layouts.len(), alive)
            })
        };
        let mut frames = 0;
        while frames < 3 && count() != (handed(1), handed(1)) {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            frames += 1;
        }
        assert_eq!(
            count(),
            (handed(1), handed(1)),
            "within {frames} frames only the new document's paragraph is left"
        );
    }

    struct Removable {
        state: Option<Entity<TextViewState>>,
    }

    impl Render for Removable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.))
                .children(self.state.as_ref().map(TextView::new))
        }
    }

    #[gpui::test]
    fn closing_the_last_text_view_releases_its_layouts(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let paragraphs = (0..40)
            .map(|index| format!("Paragraph {index} of the closed document."))
            .collect::<Vec<_>>()
            .join("\n\n");
        let (view, cx) = cx.add_window_view(|_, cx| Removable {
            state: Some(cx.new(|cx| TextViewState::markdown(&paragraphs, cx))),
        });
        cx.run_until_parked();
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        assert_eq!(
            RETAINED_LAYOUTS.with(|layouts| layouts.borrow().len()),
            handed(40)
        );

        view.update(cx, |view, cx| {
            view.state = None;
            cx.notify();
        });
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }

        assert!(
            RETAINED_LAYOUTS.with(|layouts| layouts.borrow().is_empty()),
            "closing the last document must not need another text layout to release it"
        );
    }
}

#[cfg(test)]
mod link_hover_tests {
    use std::sync::Mutex;

    use gpui::HighlightStyle;

    use super::{Inline, InlineHighlight, InlineState, hovered_link_highlights};

    fn colored(color: gpui::Hsla) -> InlineHighlight {
        InlineHighlight {
            style: HighlightStyle {
                color: Some(color),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn only_the_hovered_link_takes_the_hover_color() {
        let link = gpui::blue();
        let highlights = vec![
            (0..4, colored(link)),
            // The hovered link, split where a streamed fade starts.
            (6..9, colored(link)),
            (9..12, colored(link.opacity(0.5))),
            (14..18, colored(link)),
        ];

        let hovered = hovered_link_highlights(&highlights, &(6..12), gpui::red());

        assert_eq!(hovered[0], highlights[0]);
        assert_eq!(hovered[1].1.style.color, Some(gpui::red()));
        assert_eq!(hovered[2].1.style.color, Some(gpui::red().opacity(0.5)));
        assert_eq!(hovered[3], highlights[3]);
    }

    #[test]
    fn a_changed_hover_asks_for_a_new_layout_once() {
        let state = Mutex::new(InlineState::default());
        let hovered = Some((6..12, gpui::red()));

        assert!(Inline::set_hovered_link(&state, hovered.clone()));
        assert!(!Inline::set_hovered_link(&state, hovered));
        assert!(Inline::set_hovered_link(&state, None));
        assert!(!Inline::set_hovered_link(&state, None));
    }
}

#[cfg(test)]
mod uniform_list_tests {
    use gpui::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, Window, div, prelude::FluentBuilder as _, px, relative,
        uniform_list,
    };

    use crate::text::{TextView, TextViewState};
    use crate::{h_flex, v_flex};

    struct Rows {
        date: Entity<TextViewState>,
        notes: Entity<TextViewState>,
        in_list: bool,
        width: Pixels,
    }

    fn row(date: &Entity<TextViewState>, notes: &Entity<TextViewState>) -> gpui::AnyElement {
        // The shape of a horizontal `DescriptionList` with 3 columns.
        let item = |span: f32, value: &Entity<TextViewState>| {
            div().flex_1().flex_basis(relative(span / 3.)).child(
                h_flex()
                    .child(div().w(px(80.)).flex_shrink_0().child("Label"))
                    .child(div().flex_1().child(TextView::new(value))),
            )
        };
        v_flex()
            .size_full()
            .child(h_flex().child(item(1., date)).child(item(2., notes)))
            .into_any_element()
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (date, notes) = (self.date.clone(), self.notes.clone());
            div().w(self.width).h(px(200.)).map(|this| {
                if self.in_list {
                    this.child(
                        uniform_list("list", 1, move |range, _, _| {
                            range.map(|_| row(&date, &notes)).collect::<Vec<_>>()
                        })
                        .h(px(110.)),
                    )
                } else {
                    this.child(div().h(px(110.)).child(row(&date, &notes)))
                }
            })
        }
    }

    thread_local! {
        /// Lines painted this frame that were wrapped for another width than
        /// the bounds they were painted in, or wrap although they fit them.
        static EARLY_WRAPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
        static PAINTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static RECORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub(super) fn record_paint(
        text: &gpui::SharedString,
        bounds: gpui::Bounds<Pixels>,
        layout: &gpui::TextLayout,
    ) {
        if !RECORDING.get() {
            return;
        }
        PAINTED.set(PAINTED.get() + 1);
        for line in layout.line_layouts() {
            let early_wrap = !line.wrap_boundaries.is_empty()
                && line.unwrapped_layout.width <= bounds.size.width;
            let other_width = line
                .wrap_width
                .is_some_and(|width| (width - bounds.size.width).abs() > gpui::px(1.));
            if early_wrap || other_width {
                EARLY_WRAPS.with_borrow_mut(|wraps| {
                    wraps.push(format!(
                        "{text:?} in {:?} wrapped at {:?}",
                        bounds.size.width, line.wrap_width
                    ))
                });
            }
        }
    }

    fn check(in_list: bool, cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|_, cx| Rows {
            date: cx.new(|cx| TextViewState::markdown("12/04/2026", cx)),
            notes: cx.new(|cx| TextViewState::markdown("Hello World", cx)),
            in_list,
            width: px(640.),
        });
        cx.run_until_parked();
        RECORDING.set(true);

        for width in [640., 640., 640., 800., 800., 520., 640.] {
            view.update(cx, |view, cx| {
                view.width = px(width);
                cx.notify();
            });
            EARLY_WRAPS.with_borrow_mut(Vec::clear);
            PAINTED.set(0);
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(PAINTED.get() >= 2, "width {width}: both values paint");
            let wraps = EARLY_WRAPS.take();
            assert!(wraps.is_empty(), "width {width}: {wraps:?}");
        }
    }

    #[gpui::test]
    fn a_text_view_in_a_div_wraps_at_its_own_width(cx: &mut TestAppContext) {
        check(false, cx);
    }

    /// `uniform_list` lays its first item out a second time to measure it.
    /// That pass must not leave its lines for the item that paints.
    #[gpui::test]
    fn a_text_view_in_a_uniform_list_wraps_at_its_own_width(cx: &mut TestAppContext) {
        check(true, cx);
    }
}

#[cfg(test)]
pub(super) mod test_draw {
    use parallax::gpui::{
        App, Context, IntoElement, Render, Styled as _, TestApp, Window, canvas, px,
    };
    use std::{cell::RefCell, rc::Rc};

    struct Probe {
        body: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let body = self.body.take();
            canvas(
                move |_, window, cx| {
                    if let Some(body) = body {
                        body(window, cx);
                    }
                },
                |_, _, _, _| {},
            )
            .w(px(1000.))
            .h(px(1000.))
        }
    }

    /// Runs `f` inside a real prepaint pass and returns its value.
    ///
    /// Measuring an inline object lays its GPUI element out through the
    /// window, which GPUI only permits while a frame is being drawn, so a test
    /// that builds a real element cannot call the measurement helpers straight
    /// from `TestAppWindow::update`.
    pub(crate) fn in_prepaint<R: 'static>(
        app: &mut TestApp,
        f: impl FnOnce(&mut Window, &mut App) -> R + 'static,
    ) -> R {
        let slot: Rc<RefCell<Option<R>>> = Rc::new(RefCell::new(None));
        let out = slot.clone();
        let mut window = app.open_window(|_, _| Probe {
            body: Some(Box::new(move |window, cx| {
                *out.borrow_mut() = Some(f(window, cx));
            })),
        });
        window.draw();
        let value = slot.borrow_mut().take();
        value.expect("prepaint probe did not run")
    }
}

#[cfg(test)]
pub(super) mod test_fonts {
    use parallax::gpui::{
        Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, FontWeight, GlyphId, LineLayout,
        Pixels, PlatformTextSystem, RenderGlyphParams, ShapedGlyph, ShapedRun, Size,
        TextRenderingMode, point, px, size,
    };
    use std::{
        borrow::Cow,
        cell::{Cell, RefCell},
    };

    use super::InlineHighlight;
    use parallax::gpui::{HighlightStyle, SharedString, StyleRefinement};

    pub(crate) const BODY: &str = "Body";
    pub(crate) const MONO: &str = "Mono";

    /// Layout-fixture highlight for inline code spans (requires [`InlineHighlight::code_style`]).
    pub(crate) fn inline_code_layout_highlight(
        style: HighlightStyle,
        font_size_scale: Option<f32>,
    ) -> InlineHighlight {
        InlineHighlight {
            style,
            font_family: Some(SharedString::from(MONO)),
            font_size_scale,
            code_style: Some(StyleRefinement::default()),
            baseline_shift_em: None,
        }
    }
    const BODY_ID: FontId = FontId(1);
    const MONO_ID: FontId = FontId(2);
    const BOLD_BODY_ID: FontId = FontId(3);
    const BOLD_MONO_ID: FontId = FontId(4);
    const UNITS_PER_EM: f32 = 1000.;

    pub(crate) struct WideMonoTextSystem;

    impl WideMonoTextSystem {
        /// Advance of one glyph in `font_id`, in em units.
        fn advance_units(font_id: FontId) -> f32 {
            match font_id {
                MONO_ID => 1000.,
                BOLD_MONO_ID => 1250.,
                BODY_ID => 500.,
                BOLD_BODY_ID => 750.,
                _ => 500.,
            }
        }

        /// Width of `text` shaped entirely in `family` at `font_size`.
        pub(crate) fn width_of(text: &str, family: &str, font_size: Pixels) -> Pixels {
            let font_id = if family == MONO { MONO_ID } else { BODY_ID };
            font_size * (Self::advance_units(font_id) / UNITS_PER_EM) * text.chars().count() as f32
        }
    }

    thread_local! {
        static SHAPED_LINE_RECORDER: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    thread_local! {
        static KERNING_UNITS: Cell<f32> = const { Cell::new(0.) };
    }

    /// Runs `f` while every glyph after the first of a shaped line is set
    /// `units` (in em units) closer to the one before, as kerning does. A
    /// character shaped alone, as the line wrapper measures it, keeps its
    /// full advance.
    pub(crate) fn with_kerning<R>(units: f32, f: impl FnOnce() -> R) -> R {
        struct Reset(f32);
        impl Drop for Reset {
            fn drop(&mut self) {
                KERNING_UNITS.with(|kerning| kerning.set(self.0));
            }
        }
        let _reset = Reset(KERNING_UNITS.with(|kerning| kerning.replace(units)));
        f()
    }

    struct ShapeRecorderGuard;

    impl Drop for ShapeRecorderGuard {
        fn drop(&mut self) {
            SHAPED_LINE_RECORDER.with(|recorder| recorder.borrow_mut().take());
        }
    }

    /// Runs `f` while recording text submitted to [`PlatformTextSystem::layout_line`].
    pub(crate) fn record_shaped_lines<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
        SHAPED_LINE_RECORDER.with(|recorder| *recorder.borrow_mut() = Some(Vec::new()));
        let _guard = ShapeRecorderGuard;
        let result = f();
        let shaped_lines =
            SHAPED_LINE_RECORDER.with(|recorder| recorder.borrow_mut().take().unwrap_or_default());
        (result, shaped_lines)
    }

    impl PlatformTextSystem for WideMonoTextSystem {
        fn add_fonts(&self, _fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
            Ok(())
        }

        fn all_font_names(&self) -> Vec<String> {
            vec![BODY.into(), MONO.into()]
        }

        fn font_id(&self, descriptor: &Font) -> anyhow::Result<FontId> {
            Ok(
                match (
                    descriptor.family.as_ref() == MONO,
                    descriptor.weight == FontWeight::BOLD,
                ) {
                    (true, true) => BOLD_MONO_ID,
                    (true, false) => MONO_ID,
                    (false, true) => BOLD_BODY_ID,
                    (false, false) => BODY_ID,
                },
            )
        }

        fn font_metrics(&self, _font_id: FontId) -> FontMetrics {
            FontMetrics {
                units_per_em: UNITS_PER_EM as u32,
                ascent: 800.,
                descent: -200.,
                line_gap: 0.,
                underline_position: -100.,
                underline_thickness: 50.,
                cap_height: 700.,
                x_height: 500.,
                bounding_box: Bounds {
                    origin: point(0., -200.),
                    size: size(1000., 1000.),
                },
            }
        }

        fn typographic_bounds(
            &self,
            font_id: FontId,
            _glyph_id: GlyphId,
        ) -> anyhow::Result<Bounds<f32>> {
            Ok(Bounds {
                origin: point(0., 0.),
                size: size(Self::advance_units(font_id), 700.),
            })
        }

        fn advance(&self, font_id: FontId, _glyph_id: GlyphId) -> anyhow::Result<Size<f32>> {
            Ok(size(Self::advance_units(font_id), 0.))
        }

        fn glyph_for_char(&self, _font_id: FontId, ch: char) -> Option<GlyphId> {
            Some(GlyphId(ch as u32))
        }

        fn glyph_raster_bounds(
            &self,
            _params: &RenderGlyphParams,
        ) -> anyhow::Result<Bounds<DevicePixels>> {
            Ok(Bounds::default())
        }

        fn rasterize_glyph(
            &self,
            _params: &RenderGlyphParams,
            raster_bounds: Bounds<DevicePixels>,
        ) -> anyhow::Result<(Size<DevicePixels>, Vec<u8>)> {
            Ok((raster_bounds.size, Vec::new()))
        }

        fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
            SHAPED_LINE_RECORDER.with(|recorder| {
                if let Some(lines) = recorder.borrow_mut().as_mut() {
                    lines.push(text.to_string());
                }
            });

            let kerning = font_size * (KERNING_UNITS.with(Cell::get) / UNITS_PER_EM);
            let mut position = px(0.);
            let mut shaped_runs = Vec::new();
            let mut run_start = 0;
            for run in runs {
                let run_text = &text[run_start..run_start + run.len];
                let advance = font_size * (Self::advance_units(run.font_id) / UNITS_PER_EM);
                let mut glyphs = Vec::new();
                for (ix, ch) in run_text.char_indices() {
                    if run_start + ix > 0 {
                        position -= kerning;
                    }
                    glyphs.push(ShapedGlyph {
                        id: GlyphId(ch as u32),
                        position: point(position, px(0.)),
                        index: run_start + ix,
                        is_emoji: false,
                    });
                    position += advance;
                }
                shaped_runs.push(ShapedRun {
                    font_id: run.font_id,
                    glyphs: glyphs.into_iter().collect(),
                });
                run_start += run.len;
            }
            let metrics = self.font_metrics(BODY_ID);
            LineLayout {
                font_size,
                width: position,
                ascent: font_size * (metrics.ascent / UNITS_PER_EM),
                // Native backends normalize the signed font metric for shaped lines.
                descent: font_size * (-metrics.descent / UNITS_PER_EM),
                runs: shaped_runs,
                len: text.len(),
            }
        }

        fn recommended_rendering_mode(
            &self,
            _font_id: FontId,
            _font_size: Pixels,
        ) -> TextRenderingMode {
            TextRenderingMode::Grayscale
        }
    }
}
