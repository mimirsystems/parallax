#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_highlights_preserve_overlaps_and_utf8_boundaries() {
        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let context = NodeContext::default();
            let link = LinkMark {
                url: "https://example.com".into(),
                ..Default::default()
            };
            let paragraph = Paragraph {
                children: vec![
                    InlineNode::new("a中😀").marks(vec![
                        (0..8, TextMark::default().bold()),
                        (1..8, TextMark::default().italic()),
                        (4..8, TextMark::default().code()),
                    ]),
                    InlineNode::new("文b").marks(vec![
                        (0..4, TextMark::default().link(link.clone())),
                        (0..3, TextMark::default().bold()),
                    ]),
                ],
                ..Default::default()
            };
            let measured = paragraph.inline_highlights(&context, cx);
            let (text, highlights, links) = paragraph.plain_render(&context, cx);
            assert_eq!(text.as_ref(), "a中😀文b");
            assert_eq!(links, vec![(8..12, link)]);
            for spans in [&measured, &highlights] {
                assert_eq!(
                    spans
                        .iter()
                        .map(|(range, _)| range.clone())
                        .collect::<Vec<_>>(),
                    vec![0..1, 1..4, 4..8, 8..11, 11..12]
                );
                for ix in [1, 2] {
                    assert_eq!(spans[ix].1.style.font_weight, Some(FontWeight::BOLD));
                    assert_eq!(spans[ix].1.style.font_style, Some(FontStyle::Italic));
                }
                assert!(spans[2].1.code_style.is_some());
                assert_eq!(spans[2].1.font_size_scale, Some(0.875));
                assert_eq!(spans[3].1.style.font_weight, Some(FontWeight::BOLD));
                assert_eq!(spans[3].1.style.font_style, None);
                assert!(spans[3].1.code_style.is_none());
                assert_eq!(spans[4].1.style.font_weight, None);
            }
            assert!(highlights[3..].iter().all(|(_, highlight)| {
                highlight.style.color == Some(context.style.link())
                    && highlight.style.underline.is_some()
            }));
            let items = paragraph.inline_flow_items(None, &[], &[], &context, cx);
            let [
                InlineFlowItem::Text {
                    text: flow_text,
                    highlights: flow_highlights,
                    links: flow_links,
                    ..
                },
            ] = items.as_slice()
            else {
                panic!("one text item");
            };
            assert_eq!(flow_text, &text);
            assert_eq!(**flow_highlights, *highlights);
            assert_eq!(**flow_links, *links);

            // Public callers can supply marks extending into the next node.
            let paragraph = Paragraph {
                children: vec![
                    InlineNode::new("a").marks(vec![(0..2, TextMark::default().bold())]),
                    InlineNode::new("bc").marks(vec![(0..2, TextMark::default().italic())]),
                ],
                ..Default::default()
            };
            let highlights = paragraph.inline_highlights(&context, cx);
            assert_eq!(
                highlights
                    .iter()
                    .map(|(range, _)| range.clone())
                    .collect::<Vec<_>>(),
                vec![0..1, 1..2, 2..3]
            );
            assert_eq!(highlights[1].1.style.font_weight, Some(FontWeight::BOLD));
            assert_eq!(highlights[1].1.style.font_style, Some(FontStyle::Italic));
            assert_eq!(highlights[2].1.style.font_weight, None);
        });
    }

    #[test]
    fn paragraph_highlight_builders_merge_each_mark_once() {
        use super::super::inline::COMBINED_HIGHLIGHT_INPUTS;

        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let context = NodeContext::default();
            let inputs = || COMBINED_HIGHLIGHT_INPUTS.with(|inputs| inputs.get());
            for node_count in [64, 128] {
                let paragraph = Paragraph {
                    children: (0..node_count)
                        .map(|_| {
                            InlineNode::new("a中😀").marks(vec![
                                (0..8, TextMark::default().bold()),
                                (1..8, TextMark::default().italic()),
                                (4..8, TextMark::default().code()),
                            ])
                        })
                        .collect(),
                    ..Default::default()
                };
                let before = inputs();
                paragraph.inline_highlights(&context, cx);
                assert_eq!(inputs() - before, 3 * node_count);
                let before = inputs();
                paragraph.plain_render(&context, cx);
                assert_eq!(inputs() - before, 3 * node_count);
                let before = inputs();
                paragraph.inline_flow_items(None, &[], &[], &context, cx);
                assert_eq!(inputs() - before, 3 * node_count);
            }
        });
    }

    #[test]
    fn host_foregrounds_follow_the_render_context_without_entering_the_paragraph_cache() {
        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let link = LinkMark {
                url: "https://example.com".into(),
                ..Default::default()
            };
            let mut paragraph = Paragraph::default().with_leaf_key(7);
            paragraph.push(InlineNode::new("a中😀link").marks(vec![
                (0..12, TextMark::default().bold()),
                (1..12, TextMark::default().italic().link(link.clone())),
            ]));
            let original = paragraph.clone();
            let base = NodeContext::default();
            let (_, inherited, _) = paragraph.plain_render(&base, cx);
            let cached = paragraph
                .render_cache
                .plain
                .lock()
                .unwrap()
                .clone()
                .unwrap();
            for color in [gpui::red(), gpui::blue()] {
                let context = NodeContext {
                    foregrounds: Some(Arc::new(HashMap::from([(7, vec![(0..12, color)])]))),
                    ..base.clone()
                };
                let (text, highlights, links) = paragraph.plain_render(&context, cx);
                assert_eq!(text.as_ref(), "a中😀link");
                assert_eq!(links, vec![(1..12, link.clone())]);
                assert!(highlights.iter().all(|(_, h)| h.style.color == Some(color)));
                assert!(
                    highlights
                        .iter()
                        .all(|(_, h)| h.style.font_weight == Some(FontWeight::BOLD))
                );
                assert!(
                    highlights
                        .iter()
                        .filter(|(r, _)| r.start >= 1)
                        .all(|(_, h)| h.style.font_style == Some(FontStyle::Italic)
                            && h.style.underline.is_some())
                );
                assert!(Arc::ptr_eq(
                    &cached,
                    paragraph
                        .render_cache
                        .plain
                        .lock()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                ));
            }
            // Clearing a context's ranges restores inherited mark/link colors,
            // even though the document and cached mark styles are unchanged.
            let context = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(7, vec![])]))),
                ..base.clone()
            };
            assert_eq!(paragraph.plain_render(&context, cx).1, inherited);
            let invalid = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(7, vec![(2..3, gpui::red())])]))),
                ..base.clone()
            };
            assert_eq!(paragraph.plain_render(&invalid, cx).1, inherited);
            let other_leaf = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(8, vec![(0..12, gpui::red())])]))),
                ..base
            };
            assert_eq!(paragraph.plain_render(&other_leaf, cx).1, inherited);
            assert_eq!(paragraph, original);
        });
    }

    #[test]
    fn host_foregrounds_override_mixed_links_and_preserve_atom_byte_coordinates() {
        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let link = LinkMark {
                url: "https://example.com".into(),
                ..Default::default()
            };
            let mut paragraph = Paragraph::default().with_leaf_key(7);
            paragraph.push(InlineNode::new("a中😀link").marks(vec![
                (0..12, TextMark::default().bold()),
                (1..12, TextMark::default().link(link.clone())),
                (4..8, TextMark::default().code()),
            ]));
            paragraph.push(
                InlineNode::custom(MarkdownNode::new("atom", ()).text("long fallback"))
                    .marks(vec![(0..13, TextMark::default().link(link.clone()))]),
            );
            paragraph.push(InlineNode::new("尾"));
            paragraph.push(InlineNode::image(ImageNode::default()));
            paragraph.push(InlineNode::new("z"));
            let context = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(
                    7,
                    vec![
                        (0..22, gpui::red()),
                        (15..18, gpui::blue()),
                        (21..22, gpui::blue()),
                    ],
                )]))),
                ..Default::default()
            };
            let items = paragraph.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(items.len(), 5);
            let InlineFlowItem::Text {
                text,
                highlights,
                links,
                ..
            } = &items[0]
            else {
                panic!("text");
            };
            assert_eq!(text.as_ref(), "a中😀link");
            assert_eq!(**links, [(1..12, link.clone())]);
            assert!(
                highlights
                    .iter()
                    .all(|(_, h)| h.style.color == Some(gpui::red()))
            );
            assert!(
                highlights
                    .iter()
                    .any(|(r, h)| r.start == 4 && h.code_style.is_some())
            );
            let InlineFlowItem::Object {
                style,
                link: actual_link,
                ..
            } = &items[1]
            else {
                panic!("object");
            };
            assert_eq!(style.color, Some(gpui::red()));
            assert_eq!(actual_link.as_ref(), Some(&link));
            assert!(style.underline.is_some());
            for ix in [2, 4] {
                let InlineFlowItem::Text { highlights, .. } = &items[ix] else {
                    panic!("trailing text");
                };
                assert!(
                    highlights
                        .iter()
                        .all(|(_, h)| h.style.color == Some(gpui::blue()))
                );
                assert!(!highlights.is_empty());
            }
        });
    }

    #[test]
    fn block_plugin_selection_copies_both_formats_and_clears_synchronously() {
        let source = "$$\nx\n$$";
        let mut node = MarkdownNode::new("math", ()).text("x").markdown(source);
        node.set_span(Some(Span {
            start: 0,
            end: source.len(),
        }));
        let state = BlockState::default();
        let same_content = BlockNode::Custom {
            node: node.clone(),
            state: BlockState::default(),
        };
        let block = BlockNode::Custom {
            node,
            state: state.clone(),
        };
        let document = crate::text::document::ParsedDocument {
            source: source.into(),
            footnotes: None,
            blocks: Arc::new(vec![block.clone()]),
        };
        assert!(!block.has_selection());
        state.set_selection(Some(BlockSelection::Full));
        // Runtime selection does not affect parsed content equality.
        assert_eq!(block, same_content);
        for blocks in [None, Some(0..=0)] {
            assert_eq!(
                document.selected_text(SelectionFormat::Plain, blocks.clone()),
                "x\n"
            );
            assert_eq!(
                document.selected_text(SelectionFormat::Source, blocks),
                source
            );
        }
        assert_eq!(document.selected_source_range(), Some(0..source.len()));

        // A clone shares the retained state, including clearing before repaint.
        block.clear_selection();
        assert!(!document.blocks[0].has_selection());
        assert_eq!(
            document.selected_text(SelectionFormat::Plain, Some(0..=0)),
            ""
        );
        assert_eq!(document.selected_source_range(), None);
    }

    #[test]
    fn block_plugin_empty_endpoint_suppresses_virtualized_copy_fallback() {
        let state = BlockState::default();
        let block = BlockNode::Custom {
            node: MarkdownNode::new("math", ())
                .text("formula")
                .markdown("$$formula$$"),
            state: state.clone(),
        };
        let after = CodeBlock::from_code("after", None::<SharedString>);
        after.set_selection(0..5);
        let document = crate::text::document::ParsedDocument {
            blocks: Arc::new(vec![block, BlockNode::CodeBlock(after)]),
            ..Default::default()
        };
        assert!(
            document
                .selected_text(SelectionFormat::Plain, Some(0..=1))
                .contains("formula")
        );
        state.set_selection(Some(BlockSelection::Empty));
        assert!(document.blocks[0].has_selection());
        for format in [SelectionFormat::Plain, SelectionFormat::Source] {
            let text = document.selected_text(format, Some(0..=1));
            assert!(text.contains("after"));
            assert!(!text.contains("formula"));
        }
    }

    #[test]
    fn block_plugin_geometry_selects_whole_blocks_in_both_drag_directions() {
        let bounds = Bounds::new(gpui::point(px(10.), px(20.)), gpui::size(px(100.), px(40.)));
        let inside = bounds.center();
        let above = gpui::point(px(0.), px(0.));
        let below = gpui::point(px(0.), px(80.));
        for (start, end) in [(above, inside), (inside, below), (above, below)] {
            assert!(custom_block_is_selected(bounds, start, end));
            assert!(custom_block_is_selected(bounds, end, start));
        }
        assert!(!custom_block_is_selected(bounds, inside, inside));
        // Pointer travel during a click, and any drag that never leaves the
        // block, select nothing.
        for (start, end) in [
            (inside, inside + gpui::point(px(1.), px(0.))),
            (
                bounds.origin,
                bounds.bottom_right() - gpui::point(px(1.), px(1.)),
            ),
        ] {
            assert!(!custom_block_is_selected(bounds, start, end));
            assert!(!custom_block_is_selected(bounds, end, start));
        }
        assert!(!custom_block_is_selected(
            bounds,
            gpui::point(px(150.), px(30.)),
            gpui::point(px(160.), px(40.))
        ));
    }

    #[test]
    fn selected_inline_objects_coalesce_surrounding_emphasis() {
        for (object_mark, expected) in [
            (TextMark::default().italic(), "*fore $x$ aft*"),
            (TextMark::default().italic().bold(), "*fore **$x$** aft*"),
        ] {
            let italic = TextMark::default().italic();
            let before = InlineNode::new("before ").marks(vec![(0..7, italic.clone())]);
            let formula =
                InlineNode::custom(MarkdownNode::new("math", ()).text("x").markdown("$x$"))
                    .marks(vec![(0..1, object_mark)]);
            let after = InlineNode::new(" after").marks(vec![(0..6, italic)]);
            {
                let mut state = formula.state.lock().unwrap();
                state.text = "before ".into();
                state.selection = Some((2..7).into());
            }
            *formula.custom_selection.lock().unwrap() = true;
            let paragraph = Paragraph {
                children: vec![before, formula, after],
                ..Default::default()
            };
            {
                let mut state = paragraph.state.lock().unwrap();
                state.text = " after".into();
                state.selection = Some((0..4).into());
            }
            assert_eq!(paragraph.selected_source(), expected);
        }
    }

    #[test]
    fn consecutive_inline_objects_copy_atomically_without_neighboring_text() {
        let first =
            InlineNode::custom(MarkdownNode::new("math", ()).text("甲²").markdown("$甲^2$"));
        let second = InlineNode::custom(MarkdownNode::new("math", ()).text("b").markdown("$b$"));
        *first.custom_selection.lock().unwrap() = true;
        *second.custom_selection.lock().unwrap() = true;
        let paragraph = Paragraph {
            children: vec![first, second],
            ..Default::default()
        };
        assert_eq!(paragraph.selected_text(), "甲²b");
        assert_eq!(paragraph.selected_source(), "$甲^2$$b$");
        assert!(paragraph.has_selection());
        paragraph.clear_selection();
        assert_eq!(paragraph.selected_text(), "");
        assert_eq!(paragraph.selected_source(), "");
        assert!(!paragraph.has_selection());
    }

    #[test]
    fn selected_inline_object_interleaves_runs_and_preserves_enclosing_mark() {
        let before = InlineNode::new("中文 ");
        let formula =
            InlineNode::custom(MarkdownNode::new("math", ()).text("x²").markdown("$x^2$"))
                .marks(vec![(0..3, TextMark::default().bold())]);
        let after = InlineNode::new(" English");
        {
            let mut preceding = formula.state.lock().unwrap();
            preceding.text = "中文 ".into();
            preceding.selection = Some((3..7).into());
        }
        *formula.custom_selection.lock().unwrap() = true;
        let paragraph = Paragraph {
            children: vec![before, formula, after],
            ..Default::default()
        };
        {
            let mut trailing = paragraph.state.lock().unwrap();
            trailing.text = " English".into();
            trailing.selection = Some((0..4).into());
        }
        assert_eq!(paragraph.selected_text(), "文 x² Eng");
        assert_eq!(paragraph.selected_source(), "文 **$x^2$** Eng");
    }

    #[test]
    fn mark_sets_a_readable_text_color_with_its_background() {
        use gpui::{Empty, TestApp};
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let node_cx = NodeContext::default();

            // The default `<mark>` yellow needs dark text, whatever the theme's
            // text color is (light in a dark theme).
            let yellow: Hsla = gpui::rgb(0xfef08a).into();
            let style = mark_highlight(&TextMark::default().highlight(yellow), &node_cx, cx).style;
            assert_eq!(style.background_color, Some(yellow));
            assert_eq!(style.color, Some(gpui::black()));

            // A dark custom highlight gets light text instead.
            let navy: Hsla = gpui::rgb(0x1e3a8a).into();
            let style = mark_highlight(&TextMark::default().highlight(navy), &node_cx, cx).style;
            assert_eq!(style.color, Some(gpui::white()));

            // A translucent mark is composited with the theme surface before
            // choosing the text color. Fully transparent marks keep inherited ink.
            let translucent_black: Hsla = gpui::rgba(0x00000080).into();
            let translucent_white: Hsla = gpui::rgba(0xffffff4d).into();
            assert_eq!(
                mark_text_color(translucent_black, gpui::white()),
                gpui::black()
            );
            assert_eq!(
                mark_text_color(translucent_white, gpui::black()),
                gpui::white()
            );
            let transparent: Hsla = gpui::rgba(0x00000000).into();
            let style =
                mark_highlight(&TextMark::default().highlight(transparent), &node_cx, cx).style;
            assert_eq!(style.color, None);

            // Text that is not marked keeps the inherited color.
            let style = mark_highlight(&TextMark::default().bold(), &node_cx, cx).style;
            assert_eq!(style.color, None);
        });
    }

    #[test]
    fn translucent_mark_cache_tracks_theme_background() {
        use gpui::{Empty, TestApp};
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let paragraph = Paragraph {
                children: vec![InlineNode::new("mark").marks(vec![(
                    0..4,
                    TextMark::default().highlight(gpui::rgba(0x00000033).into()),
                )])],
                ..Default::default()
            };
            let context = NodeContext::default();
            crate::Theme::global_mut(cx).tokens.colors.background = gpui::white();
            let (_, light, _) = paragraph.plain_render(&context, cx);
            assert_eq!(light[0].1.style.color, Some(gpui::black()));
            crate::Theme::global_mut(cx).tokens.colors.background = gpui::black();
            let (_, dark, _) = paragraph.plain_render(&context, cx);
            assert_eq!(dark[0].1.style.color, Some(gpui::white()));
        });
    }

    #[test]
    fn link_hook_replaces_or_drops_links_and_the_cache_follows_it() {
        use gpui::{Empty, TestApp};
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let link = |url: &str| {
                TextMark::default().link(LinkMark {
                    url: url.to_string().into(),
                    ..Default::default()
                })
            };
            let mut by_reference = TextMark::default();
            by_reference.link = Some(LinkMark {
                identifier: Some("ref".into()),
                ..Default::default()
            });
            // "live dead cited": three links, the last a reference link.
            let paragraph = Paragraph {
                children: vec![InlineNode::new("live dead cited").marks(vec![
                    (0..4, link("https://live.example")),
                    (5..9, link("app://dead")),
                    (10..15, by_reference.clone()),
                ])],
                ..Default::default()
            };
            let mut node_cx = NodeContext::default();
            node_cx.link_refs.insert(
                "ref".into(),
                LinkMark {
                    url: "https://cited.example".into(),
                    ..Default::default()
                },
            );
            let underlined = |highlights: &[(Range<usize>, InlineHighlight)], at: usize| {
                highlights.iter().any(|(range, highlight)| {
                    range.contains(&at) && highlight.style.underline.is_some()
                })
            };

            let (_, highlights, links) = paragraph.plain_render(&node_cx, cx);
            assert_eq!(links.len(), 3, "without a hook every link is drawn");
            assert_eq!(links[2].1.url.as_ref(), "https://cited.example");
            assert!(underlined(&highlights, 5));

            // The hook sees resolved URLs; it drops `app://` and rewrites the
            // reference link.
            let seen = Arc::new(Mutex::new(Vec::<String>::new()));
            let recorded = seen.clone();
            node_cx.link_hook = Some(Arc::new(move |link: &Link, _: &App| {
                recorded.lock().unwrap().push(link.url.to_string());
                if link.url.starts_with("app://") {
                    None
                } else if link.url.contains("cited") {
                    Some(link.clone().url("https://moved.example"))
                } else {
                    Some(link.clone())
                }
            }));
            let (_, highlights, links) = paragraph.plain_render(&node_cx, cx);
            let drawn: Vec<_> = links
                .iter()
                .map(|(range, link)| (range.clone(), link.url.to_string()))
                .collect();
            assert_eq!(
                drawn,
                [
                    (0..4, "https://live.example".to_string()),
                    (10..15, "https://moved.example".to_string()),
                ],
                "the cached render must follow the hook"
            );
            assert!(underlined(&highlights, 0) && underlined(&highlights, 10));
            assert!(!underlined(&highlights, 5), "a dropped link is plain text");
            assert!(
                seen.lock()
                    .unwrap()
                    .contains(&"https://cited.example".to_string())
            );

            // Inline code sends the paragraph through the inline flow, which
            // must apply the hook too; so must a linked custom inline.
            let flow = Paragraph {
                children: vec![
                    InlineNode::new("dead").marks(vec![(0..4, link("app://dead"))]),
                    InlineNode::new("code").marks(vec![(0..4, TextMark::default().code())]),
                    InlineNode::custom(MarkdownNode::new("test", ()).text("x"))
                        .marks(vec![(0..1, link("app://dead"))]),
                    InlineNode::custom(MarkdownNode::new("test", ()).text("y"))
                        .marks(vec![(0..1, by_reference)]),
                ],
                ..Default::default()
            };
            let items = flow.inline_flow_items(None, &[], &[], &node_cx, cx);
            for item in &items {
                if let InlineFlowItem::Text { links, .. } = item {
                    assert!(links.is_empty(), "dropped link survived in the inline flow");
                }
            }
            let objects: Vec<_> = items
                .iter()
                .filter_map(|item| match item {
                    InlineFlowItem::Object { link, .. } => {
                        Some(link.as_ref().map(|l| l.url.to_string()))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(objects, [None, Some("https://moved.example".to_string())]);
        });
    }

    /// The text, highlights and links of each text item of an inline flow.
    fn flow_texts(
        items: &[InlineFlowItem],
    ) -> Vec<(
        SharedString,
        Arc<[(Range<usize>, InlineHighlight)]>,
        Arc<[(Range<usize>, LinkMark)]>,
    )> {
        items
            .iter()
            .filter_map(|item| match item {
                InlineFlowItem::Text {
                    text,
                    highlights,
                    links,
                    ..
                } => Some((text.clone(), highlights.clone(), links.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn inline_flow_text_is_kept_between_frames_and_layered_per_frame() {
        use super::super::inline::COMBINED_HIGHLIGHT_INPUTS;

        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let context = NodeContext::default();
            let inputs = || COMBINED_HIGHLIGHT_INPUTS.with(|inputs| inputs.get());
            let cached =
                |paragraph: &Paragraph| paragraph.render_cache.flow.lock().unwrap().clone();
            let mut paragraph = Paragraph::default();
            paragraph
                .push(InlineNode::new("call ").marks(vec![(0..5, TextMark::default().bold())]));
            paragraph
                .push(InlineNode::new("run()").marks(vec![(0..5, TextMark::default().code())]));
            paragraph.push(InlineNode::image(ImageNode::default()));
            paragraph.push(InlineNode::new("after"));

            let first = paragraph.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(first.len(), 3);
            let built = cached(&paragraph).expect("the first frame fills the cache");

            // A frame that changes nothing merges no marks and keeps the cache.
            let before = inputs();
            let again = paragraph.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(inputs(), before);
            assert!(Arc::ptr_eq(&built, &cached(&paragraph).unwrap()));
            assert_eq!(flow_texts(&again), flow_texts(&first));
            assert!(matches!(again[1], InlineFlowItem::Image { .. }));

            // A fade is layered over the cached text and does not stay in it.
            let faded = paragraph.inline_flow_items(None, &[(0..10, 0.5)], &[], &context, cx);
            let (_, highlights, _) = &flow_texts(&faded)[0];
            assert!(
                highlights
                    .iter()
                    .all(|(_, highlight)| highlight.style.fade_out == Some(0.5))
            );
            assert!(Arc::ptr_eq(&built, &cached(&paragraph).unwrap()));
            let settled = paragraph.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(flow_texts(&settled), flow_texts(&first));

            // A clone carries the cache; a change to its children drops it.
            let mut clone = paragraph.clone();
            assert!(Arc::ptr_eq(&built, &cached(&clone).unwrap()));
            clone.push(InlineNode::new(" more"));
            assert!(cached(&clone).is_none());
            let items = clone.inline_flow_items(None, &[], &[], &context, cx);
            assert_eq!(flow_texts(&items)[1].0.as_ref(), "after more");
            assert!(Arc::ptr_eq(&built, &cached(&paragraph).unwrap()));
        });
    }

    /// A frame that layers nothing on a text hands the flow the highlights
    /// and links its paragraph cached, not copies, so the flow's layout key
    /// finds them unchanged by pointer.
    #[test]
    fn inline_flow_items_share_the_cached_highlights_and_links() {
        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let link = TextMark::default().link(LinkMark {
                url: "https://example.com".into(),
                ..Default::default()
            });
            let mut paragraph = Paragraph::default().with_leaf_key(7);
            paragraph.push(InlineNode::new("see ").marks(vec![(0..3, link)]));
            paragraph
                .push(InlineNode::new("run()").marks(vec![(0..5, TextMark::default().code())]));
            let shares_cache = |context: &NodeContext, cx: &mut gpui::App| {
                let items = paragraph.inline_flow_items(None, &[], &[], context, cx);
                let [
                    InlineFlowItem::Text {
                        highlights, links, ..
                    },
                ] = &items[..]
                else {
                    panic!("one text item");
                };
                let flow = paragraph.render_cache.flow.lock().unwrap().clone().unwrap();
                Arc::ptr_eq(highlights, &flow.texts[0].highlights)
                    && Arc::ptr_eq(links, &flow.texts[0].links)
            };

            // Frame after frame, and with a host foreground on another part
            // of the leaf, which does not reach this text.
            let foreground_elsewhere = NodeContext {
                foregrounds: Some(Arc::new(HashMap::from([(7, vec![(20..30, gpui::red())])]))),
                ..Default::default()
            };
            assert!(shares_cache(&NodeContext::default(), cx));
            assert!(shares_cache(&NodeContext::default(), cx));
            assert!(shares_cache(&foreground_elsewhere, cx));
        });
    }

    #[test]
    fn inline_flow_cache_follows_style_theme_and_links() {
        use gpui::{Empty, TestApp};
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let link = |url: &str| {
                TextMark::default().link(LinkMark {
                    url: url.to_string().into(),
                    ..Default::default()
                })
            };
            let mut by_reference = TextMark::default();
            by_reference.link = Some(LinkMark {
                identifier: Some("ref".into()),
                ..Default::default()
            });
            // "code live dead cited mark", with inline code to make it a flow.
            let mut paragraph = Paragraph::default();
            paragraph.push(InlineNode::new("code").marks(vec![(0..4, TextMark::default().code())]));
            paragraph.push(InlineNode::new(" live dead cited mark").marks(vec![
                (1..5, link("https://live.example")),
                (6..10, link("app://dead")),
                (11..16, by_reference),
                (
                    17..21,
                    TextMark::default().highlight(gpui::rgba(0x00000033).into()),
                ),
            ]));
            let render = |node_cx: &NodeContext, cx: &mut App| {
                let items = paragraph.inline_flow_items(None, &[], &[], node_cx, cx);
                let [(_, highlights, links)] = flow_texts(&items).try_into().unwrap();
                let urls: Vec<_> = links
                    .iter()
                    .map(|(range, link)| (range.clone(), link.url.to_string()))
                    .collect();
                (highlights, urls)
            };
            let at = |highlights: &[(Range<usize>, InlineHighlight)], ix: usize| {
                highlights
                    .iter()
                    .find(|(range, _)| range.contains(&ix))
                    .map(|(_, highlight)| highlight.style)
                    .unwrap_or_default()
            };

            crate::Theme::global_mut(cx).tokens.colors.background = gpui::white();
            let mut node_cx = NodeContext::default();
            let (highlights, urls) = render(&node_cx, cx);
            assert_eq!(urls[2], (15..20, String::new()), "no definition yet");
            assert_eq!(at(&highlights, 21).color, Some(gpui::black()));

            // A definition arriving later in the document resolves the link.
            node_cx.link_refs.insert(
                "ref".into(),
                LinkMark {
                    url: "https://cited.example".into(),
                    ..Default::default()
                },
            );
            let (_, urls) = render(&node_cx, cx);
            assert_eq!(urls[2], (15..20, "https://cited.example".to_string()));

            // A mark's text color follows the theme background.
            crate::Theme::global_mut(cx).tokens.colors.background = gpui::black();
            let (highlights, _) = render(&node_cx, cx);
            assert_eq!(at(&highlights, 21).color, Some(gpui::white()));

            // Link colors follow the style.
            node_cx.style = Arc::new(TextViewStyle::default().with_link(gpui::red()));
            let (highlights, _) = render(&node_cx, cx);
            assert_eq!(at(&highlights, 5).color, Some(gpui::red()));

            // A link hook that drops a link draws it as plain text.
            node_cx.link_hook = Some(Arc::new(|link: &Link, _: &App| {
                (!link.url.starts_with("app://")).then(|| link.clone())
            }));
            let (highlights, urls) = render(&node_cx, cx);
            assert_eq!(
                urls,
                [
                    (5..9, "https://live.example".to_string()),
                    (15..20, "https://cited.example".to_string()),
                ]
            );
            assert!(at(&highlights, 10).underline.is_none());
            assert!(at(&highlights, 5).underline.is_some());
        });
    }

    #[test]
    fn custom_inline_inherits_marks_and_resolves_link_references() {
        use gpui::{Empty, TestApp};
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Empty);
        window.update(|_, _, cx| {
            cx.set_global(crate::Theme::default());
            let mut node_cx = NodeContext::default();
            let mut mark = TextMark::default().bold();
            mark.italic = true;
            mark.strikethrough = true;
            mark.link = Some(LinkMark {
                identifier: Some("ref".into()),
                ..Default::default()
            });
            node_cx.link_refs.insert(
                "ref".into(),
                LinkMark {
                    url: "https://example.com".into(),
                    ..Default::default()
                },
            );
            let paragraph = Paragraph {
                children: vec![
                    InlineNode::custom(MarkdownNode::new("test", ()).text("x"))
                        .marks(vec![(0..1, mark)]),
                ],
                ..Default::default()
            };
            let items = paragraph.inline_flow_items(None, &[], &[], &node_cx, cx);
            let InlineFlowItem::Object { style, link, .. } = &items[0] else {
                panic!()
            };
            assert_eq!(style.font_weight, Some(FontWeight::BOLD));
            assert_eq!(style.font_style, Some(FontStyle::Italic));
            assert!(style.strikethrough.is_some());
            assert_eq!(link.as_ref().unwrap().url.as_ref(), "https://example.com");
        });
    }

    #[test]
    fn table_column_uses_prepared_inline_metrics_after_resource_update() {
        use crate::text::InlineElement;
        use crate::text::inline::test_draw::in_prepaint;
        use gpui::{Image, ImageFormat, TestApp};
        let mut app = TestApp::new();
        let width = Arc::new(std::sync::atomic::AtomicUsize::new(400));
        let render_width = width.clone();
        let mut node_cx = NodeContext::default();
        node_cx.markdown_extensions = Arc::new(MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("test").render_with(
                move |_, _, _, _| {
                    Some(
                        InlineElement::new(
                            gpui::img(Arc::new(Image::from_bytes(
                                ImageFormat::Svg,
                                b"<svg/>".to_vec(),
                            )))
                            .w(px(
                                render_width.load(std::sync::atomic::Ordering::Relaxed) as f32
                            ))
                            .h(px(20.)),
                        )
                        .with_baseline(px(15.)),
                    )
                },
            ),
        ));
        let table = table_of(
            vec![
                vec![plain_cell("ordinary text")],
                vec![TableCell {
                    children: Paragraph {
                        children: vec![InlineNode::custom(MarkdownNode::new("test", ()).text("x"))],
                        ..Default::default()
                    },
                    width: None,
                }],
            ],
            vec![],
        );
        in_prepaint(&mut app, move |window, cx| {
            let mut cached = None;
            for expected in [400, 600, 10, 400] {
                width.store(expected, std::sync::atomic::Ordering::Relaxed);
                let measured = measure_table_columns(&table, 1, &node_cx, window, cx)[0];
                let current = cached_column_widths(&table);
                assert_eq!(
                    measured,
                    current.widths[0].max(expected as f32 + CELL_PAD_PX)
                );
                assert_eq!(current.custom_cells, vec![(1, 0)]);
                if let Some(cached) = cached.replace(current.clone()) {
                    assert!(Arc::ptr_eq(&cached, &current));
                }
            }
        });
    }

    fn cached_column_widths(table: &Table) -> Arc<TableColumnWidths> {
        table.column_widths_cache.0.lock().unwrap().clone().unwrap()
    }

    #[test]
    fn blockquote_typography_reaches_nested_table_measurement() {
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::TestApp;

        let quote = BlockNode::Blockquote {
            children: vec![BlockNode::Table(table_of(
                vec![vec![plain_cell("0123456789")]],
                vec![],
            ))],
            span: None,
        };
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            cx.set_global(crate::Theme::default());
            window.with_text_style(
                Some(
                    StyleRefinement::default()
                        .font_family(BODY)
                        .text_size(px(15.))
                        .text,
                ),
                |window| {
                    for (refinement, expected_width) in [
                        (StyleRefinement::default(), 94.),
                        (
                            StyleRefinement::default()
                                .font_family(MONO)
                                .text_size(px(30.))
                                .font_weight(FontWeight::BOLD),
                            199.,
                        ),
                    ] {
                        let node_cx = NodeContext {
                            style: Arc::new(
                                TextViewStyle::default().with_blockquote_style(refinement),
                            ),
                            body_font_size: px(15.),
                            ..Default::default()
                        };
                        quote.render_block(NodeRenderOptions::default(), &node_cx, window, cx);
                        let BlockNode::Blockquote { children, .. } = &quote else {
                            unreachable!()
                        };
                        let BlockNode::Table(table) = &children[0] else {
                            unreachable!()
                        };
                        // Ten glyphs at the table's 14px size, plus 24px cell padding.
                        assert_eq!(cached_column_widths(table).widths, vec![expected_width]);
                    }
                },
            );
        });
    }

    #[test]
    fn block_surface_typography_reaches_nested_table_measurement() {
        use crate::text::MarkdownExtensions;
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::TestApp;

        let surface = BlockNode::Surface {
            name: "large".into(),
            children: vec![BlockNode::Table(table_of(
                vec![vec![plain_cell("0123456789")]],
                vec![],
            ))],
            span: None,
        };
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            cx.set_global(crate::Theme::default());
            window.with_text_style(
                Some(
                    StyleRefinement::default()
                        .font_family(BODY)
                        .text_size(px(15.))
                        .text,
                ),
                |window| {
                    let node_cx = NodeContext {
                        body_font_size: px(15.),
                        markdown_extensions: Arc::new(MarkdownExtensions::default().block_surface(
                            "large",
                            |_, _| {
                                div()
                                    .font_family(MONO)
                                    .text_size(px(30.))
                                    .font_weight(FontWeight::BOLD)
                            },
                        )),
                        ..Default::default()
                    };
                    surface.render_block(NodeRenderOptions::default(), &node_cx, window, cx);
                    let BlockNode::Surface { children, .. } = &surface else {
                        unreachable!()
                    };
                    let BlockNode::Table(table) = &children[0] else {
                        unreachable!()
                    };
                    // The same as a blockquote with this text style.
                    assert_eq!(cached_column_widths(table).widths, vec![199.]);
                },
            );
        });
    }

    #[test]
    fn table_columns_cache_preserves_plain_widths_and_clones() {
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem, record_shaped_lines};
        use gpui::{Refineable as _, TestApp, TextStyle};

        let long = "é界".repeat(2048);
        let table = table_of(
            vec![
                vec![plain_cell(&format!(" \t{long} \nshort\n ")), plain_cell("")],
                vec![plain_cell("short")],
                vec![],
                vec![plain_cell(""), plain_cell("a\nabcdefghijklmnop")],
            ],
            vec![],
        );
        let uncached = table.clone();
        let node_cx = NodeContext::default();
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let (table, node_cx, cached) = in_prepaint(&mut app, move |window, cx| {
            window.set_rem_size(px(20.));
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: rems(1.).into(),
                ..Default::default()
            };
            let cached =
                window.with_text_style(Some(style.subtract(&Default::default())), |window| {
                    let (widths, shaped) = record_shaped_lines(|| {
                        measure_table_columns(&table, 2, &node_cx, window, cx)
                    });
                    assert_eq!(widths, vec![40960. + CELL_PAD_PX + CELL_BORDER_PX, 184.]);
                    assert!(shaped.iter().any(|line| line == &long));
                    assert_eq!(
                        table, uncached,
                        "derived widths do not change table equality"
                    );
                    assert!(uncached.column_widths_cache.0.lock().unwrap().is_none());

                    let cached = cached_column_widths(&table);
                    let cloned = table.clone();
                    for same in [&table, &cloned] {
                        let (again, shaped) = record_shaped_lines(|| {
                            measure_table_columns(same, 2, &node_cx, window, cx)
                        });
                        assert_eq!(again, widths);
                        assert!(shaped.is_empty());
                        assert!(Arc::ptr_eq(&cached, &cached_column_widths(same)));
                    }

                    // A different column count changes which cells draw borders.
                    assert_eq!(
                        measure_table_columns(&cloned, 3, &node_cx, window, cx),
                        vec![widths[0], widths[1] + CELL_BORDER_PX, CELL_MIN_PX]
                    );
                    assert!(!Arc::ptr_eq(&cached, &cached_column_widths(&cloned)));
                    assert!(Arc::ptr_eq(&cached, &cached_column_widths(&table)));
                    assert!(
                        measure_table_columns(&Table::default(), 0, &node_cx, window, cx)
                            .is_empty()
                    );
                    cached
                });
            (table, node_cx, cached)
        });
        // A parsed table can be rendered in another window. Do not reuse a
        // pixel-width cache from a different window's text system.
        in_prepaint(&mut app, move |window, cx| {
            window.set_rem_size(cached.rem_size);
            window.with_text_style(
                Some(cached.text_styles.body.subtract(&Default::default())),
                |window| {
                    measure_table_columns(&table, 2, &node_cx, window, cx);
                    assert!(!Arc::ptr_eq(&cached, &cached_column_widths(&table)));
                },
            );
        });
    }

    #[test]
    fn table_columns_cache_tracks_typography() {
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
        use gpui::{Refineable as _, TestApp, TextStyle};

        let code = "0123456789";
        let mut paragraph = Paragraph::default();
        paragraph
            .push(InlineNode::new(code).marks(vec![(0..code.len(), TextMark::default().code())]));
        let table = table_of(
            vec![vec![
                plain_cell(code),
                TableCell {
                    children: paragraph,
                    width: None,
                },
            ]],
            vec![],
        );
        let base = TextStyle {
            font_family: BODY.into(),
            font_size: rems(1.).into(),
            ..Default::default()
        };
        let mut larger = base.clone();
        larger.font_size = rems(2.).into();
        let mut bold = base.clone();
        bold.font_weight = FontWeight::BOLD;
        let mut mono = base.clone();
        mono.font_family = MONO.into();
        let normal_code = HighlightStyle::default();
        let bold_code = HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            let mut previous = None;
            for (style, rem_size, family, inline_code, expected) in [
                (base.clone(), 20., MONO, normal_code, [125., 207.]),
                (base.clone(), 30., MONO, normal_code, [175., 294.5]),
                (larger, 20., MONO, normal_code, [225., 382.]),
                (bold, 20., MONO, normal_code, [175., 250.75]),
                (mono, 20., MONO, normal_code, [225., 207.]),
                (base.clone(), 20., MONO, normal_code, [125., 207.]),
                (base.clone(), 20., BODY, normal_code, [125., 119.5]),
                (base.clone(), 20., MONO, normal_code, [125., 207.]),
                (base, 20., MONO, bold_code, [125., 250.75]),
            ] {
                let mut theme = crate::Theme::default();
                theme.tokens.typography.mono = family.into();
                cx.set_global(theme);
                window.set_rem_size(px(rem_size));
                let node_cx = NodeContext {
                    style: Arc::new(TextViewStyle::default().with_inline_code(inline_code)),
                    ..Default::default()
                };
                window.with_text_style(Some(style.subtract(&Default::default())), |window| {
                    let widths = measure_table_columns(&table, 2, &node_cx, window, cx);
                    for (width, expected) in widths.iter().zip(expected) {
                        assert!((width - expected).abs() < 0.01, "{width} != {expected}");
                    }
                    let cached = cached_column_widths(&table);
                    if let Some(previous) = previous.replace(cached.clone()) {
                        assert!(!Arc::ptr_eq(&previous, &cached));
                    }
                    assert_eq!(
                        measure_table_columns(&table, 2, &node_cx, window, cx),
                        widths
                    );
                    assert!(Arc::ptr_eq(&cached, &cached_column_widths(&table)));
                });
            }
        });
    }

    #[test]
    fn table_columns_cache_is_rebuilt_for_reparsed_tables() {
        use crate::text::format::markdown;
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Refineable as _, TestApp, TextStyle};

        let mut node_cx = NodeContext::default();
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(20.).into(),
                ..Default::default()
            };
            window.with_text_style(Some(style.subtract(&Default::default())), |window| {
                let mut previous = None;
                for (text, expected) in [("longer cell", 134.), ("x", CELL_MIN_PX)] {
                    let source = format!("| h |\n| - |\n| {text} |\n");
                    let document = markdown::parse(&source, &mut node_cx).unwrap();
                    let BlockNode::Table(table) = &document.blocks[0] else {
                        panic!("expected a parsed table");
                    };
                    assert!(table.column_widths_cache.0.lock().unwrap().is_none());
                    assert_eq!(
                        measure_table_columns(table, 1, &node_cx, window, cx),
                        vec![expected]
                    );
                    let cached = cached_column_widths(table);
                    if let Some(previous) = previous.replace(cached.clone()) {
                        assert!(!Arc::ptr_eq(&previous, &cached));
                    }
                    assert_eq!(document.source.as_ref(), source);
                }
            });
        });
    }

    /// Table columns are sized from shaped text, so a column of inline code
    /// has to be measured in the code family. Measured in the body font, the
    /// wide-mono test font makes `col_w` come out at half the rendered width.
    #[test]
    fn table_column_of_inline_code_cells_fits_the_mono_width() {
        use crate::text::inline::test_fonts::{MONO, WideMonoTextSystem};
        use gpui::{Empty, TestApp};

        let code = "method_name()";
        let mut paragraph = Paragraph::default();
        paragraph
            .push(InlineNode::new(code).marks(vec![(0..code.len(), TextMark::default().code())]));
        let table = Table {
            children: vec![TableRow {
                children: vec![TableCell {
                    children: paragraph,
                    width: None,
                }],
            }],
            column_aligns: vec![],
            span: None,
            table_data_cache: TableDataCache::default(),
            column_widths_cache: TableColumnWidthsCache::default(),
        };
        let node_cx = NodeContext::default();

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Empty);
        let (col_w, font_size) = window.update(|_, window, cx| {
            let mut theme = crate::Theme::default();
            theme.tokens.typography.mono = MONO.into();
            cx.set_global(theme);
            let font_size = window.text_style().font_size.to_pixels(window.rem_size());
            (
                measure_table_columns(&table, 1, &node_cx, window, cx),
                font_size,
            )
        });

        let mono_w = f32::from(WideMonoTextSystem::width_of(code, MONO, font_size * 0.875));
        assert!(
            (col_w[0]
                - (mono_w + CELL_PAD_PX + crate::text::inline_flow::INLINE_CODE_PADDING * 2.))
                .abs()
                < 0.01,
            "col_w {} must fit the mono width {} plus padding {}",
            col_w[0],
            mono_w,
            CELL_PAD_PX
        );
    }

    /// A column must fit the images in its cells, as a browser's column fits
    /// its `<img>`: an image adds no text, so its cell is measured again
    /// outside the cache, where its explicit size counts. Measured at a
    /// fixed 100x50 so the test needs no image to load.
    #[test]
    fn table_column_of_an_image_cell_fits_the_image_width() {
        use crate::text::inline::test_draw::in_prepaint;
        use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem};
        use gpui::{Refineable as _, TestApp, TextStyle};

        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::image(ImageNode {
            url: "https://example.com/photo.png".into(),
            width: Some(px(100.).into()),
            height: Some(px(50.).into()),
            ..Default::default()
        }));
        let table = Table {
            children: vec![TableRow {
                children: vec![TableCell {
                    children: paragraph,
                    width: None,
                }],
            }],
            column_aligns: vec![],
            span: None,
            table_data_cache: TableDataCache::default(),
            column_widths_cache: TableColumnWidthsCache::default(),
        };
        let node_cx = NodeContext::default();

        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        in_prepaint(&mut app, move |window, cx| {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(20.).into(),
                ..Default::default()
            };
            window.with_text_style(Some(style.subtract(&Default::default())), |window| {
                assert_eq!(
                    measure_table_columns(&table, 1, &node_cx, window, cx),
                    vec![100. + CELL_PAD_PX]
                );
            });
        });
    }

    #[test]
    fn code_block_highlights_are_cached_by_highlighter_identity() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_for_highlighter = calls.clone();
        let highlighter: Arc<CodeBlockHighlighterFn> = Arc::new(move |_| {
            calls_for_highlighter.fetch_add(1, Ordering::Relaxed);
            Vec::new()
        });
        let block = CodeBlock::new("fn main() {}".into(), Some("rust".into()), None::<Span>);

        block.highlighted_styles(&highlighter);
        block.highlighted_styles(&highlighter);
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        let replacement: Arc<CodeBlockHighlighterFn> = Arc::new(|_| Vec::new());
        block.highlighted_styles(&replacement);
        assert!(Arc::ptr_eq(
            &block
                .highlight_cache
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .highlighter,
            &replacement
        ));
    }

    #[test]
    fn a_new_highlighter_replaces_styles_instead_of_reusing_the_cache() {
        // Swapping the highlighter is how a theme change reaches a code block:
        // the parsed document is untouched, so the styles must come from the
        // new highlighter rather than from the styles cached for the old one.
        let light: Arc<CodeBlockHighlighterFn> = Arc::new(|_| {
            vec![(
                0..2,
                HighlightStyle {
                    color: Some(gpui::rgb(0x0000ff).into()),
                    ..Default::default()
                },
            )]
        });
        let dark: Arc<CodeBlockHighlighterFn> = Arc::new(|_| {
            vec![(
                0..2,
                HighlightStyle {
                    color: Some(gpui::rgb(0xffff00).into()),
                    ..Default::default()
                },
            )]
        });
        let block = CodeBlock::from_code("42", Some("json"));

        let light_styles = block.highlighted_styles(&light);
        let dark_styles = block.highlighted_styles(&dark);

        assert_eq!(light_styles[0].1.color, Some(gpui::rgb(0x0000ff).into()));
        assert_eq!(dark_styles[0].1.color, Some(gpui::rgb(0xffff00).into()));
        assert_eq!(block.code(), "42", "the document must survive the swap");
    }

    #[test]
    fn reconstruct_markdown_wraps_marked_runs() {
        // "bold" fully covered by a bold mark.
        let marks = vec![(0..4, TextMark::default().bold())];
        assert_eq!(reconstruct_markdown("bold", &marks, 0..4), "**bold**");
        // Partial selection inside the bold run still wraps the slice.
        assert_eq!(reconstruct_markdown("bold", &marks, 1..3), "**ol**");
    }

    #[test]
    fn reconstruct_markdown_emits_unmarked_text_verbatim() {
        // "a b c": plain, code, plain across three runs concatenated.
        let text = "a b c";
        let marks = vec![(2..3, TextMark::default().code())];
        assert_eq!(reconstruct_markdown(text, &marks, 0..5), "a `b` c");
        // Selecting only the plain tail.
        assert_eq!(reconstruct_markdown(text, &marks, 3..5), " c");
    }

    #[test]
    fn reconstruct_markdown_handles_code_italic_strike_link() {
        assert_eq!(
            reconstruct_markdown("x", &[(0..1, TextMark::default().code())], 0..1),
            "`x`"
        );
        assert_eq!(
            reconstruct_markdown("x", &[(0..1, TextMark::default().italic())], 0..1),
            "*x*"
        );
        assert_eq!(
            reconstruct_markdown("x", &[(0..1, TextMark::default().strikethrough())], 0..1),
            "~~x~~"
        );
        let link = TextMark::default().link(LinkMark {
            url: "https://example.com".into(),
            ..Default::default()
        });
        assert_eq!(
            reconstruct_markdown("x", &[(0..1, link)], 0..1),
            "[x](https://example.com)"
        );
    }

    #[test]
    fn reconstruct_markdown_nested_bold_italic() {
        // A single run marked both bold and italic (as produced by `**_x_**`).
        let mark = TextMark::default().bold().italic();
        // Inner (italic) is applied first, then bold: `***x***`.
        assert_eq!(reconstruct_markdown("x", &[(0..1, mark)], 0..1), "***x***");
    }

    /// Build a paragraph whose combined `state.text` is the concatenation of
    /// its children (mirroring `Paragraph::render`), then set the paragraph
    /// selection so `selected_source` can be exercised without a real paint.
    fn paragraph_with_children(children: Vec<InlineNode>) -> Paragraph {
        let combined: String = children.iter().map(|c| c.text.to_string()).collect();
        let paragraph = Paragraph {
            span: None,
            children,
            link_refs: HashMap::new(),
            state: Arc::new(Mutex::new(InlineState::default())),
            render_cache: ParagraphRenderCache::default(),
        };
        if let Ok(mut state) = paragraph.state.lock() {
            state.set_text(combined.into());
        }
        paragraph
    }

    fn set_paragraph_selection(paragraph: &Paragraph, range: Range<usize>) {
        if let Ok(mut state) = paragraph.state.lock() {
            state.selection = Some(range.into());
        }
    }

    #[test]
    fn paragraph_selected_source_maps_partial_selection_across_runs() {
        // "This has **bold** text." rendered as ["This has ", "bold", " text."].
        let children = vec![
            InlineNode::new("This has ").marks(vec![(0..9, TextMark::default())]),
            InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
            InlineNode::new(" text.").marks(vec![(0..6, TextMark::default())]),
        ];
        let paragraph = paragraph_with_children(children);

        // Select the whole paragraph: "This has bold text." -> source with **.
        set_paragraph_selection(&paragraph, 0..(9 + 4 + 6));
        assert_eq!(paragraph.selected_source(), "This has **bold** text.");

        // Select only across the boundary "has **bold** te".
        // Rendered offsets: "has " starts at 5, "bold" at 9..13, " te" 13..16.
        set_paragraph_selection(&paragraph, 5..16);
        assert_eq!(paragraph.selected_source(), "has **bold** te");

        // Select entirely inside the bold run -> still wrapped.
        set_paragraph_selection(&paragraph, 10..12);
        assert_eq!(paragraph.selected_source(), "**ol**");
    }

    #[test]
    fn paragraph_selected_source_matches_text_when_no_marks() {
        let children =
            vec![InlineNode::new("plain words").marks(vec![(0..11, TextMark::default())])];
        let paragraph = paragraph_with_children(children);
        set_paragraph_selection(&paragraph, 0..11);
        assert_eq!(paragraph.selected_source(), "plain words");
        assert_eq!(paragraph.selected_text(), "plain words");
    }

    /// Copy `blocks` the way a view in [`SelectionFormat::SourceAcrossStyles`]
    /// does, with every block painted.
    fn copy_across_styles(blocks: Vec<BlockNode>) -> String {
        let document = crate::text::document::ParsedDocument {
            blocks: blocks.into(),
            ..Default::default()
        };
        document.selected_text(SelectionFormat::SourceAcrossStyles, None)
    }

    #[test]
    fn source_across_styles_copies_plain_text_within_one_style() {
        // "This has **bold** text." rendered as ["This has ", "bold", " text."].
        let paragraph = || {
            paragraph_with_children(vec![
                InlineNode::new("This has ").marks(vec![(0..9, TextMark::default())]),
                InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
                InlineNode::new(" text.").marks(vec![(0..6, TextMark::default())]),
            ])
        };
        let copy = |range: Range<usize>| {
            let paragraph = paragraph();
            set_paragraph_selection(&paragraph, range);
            copy_across_styles(vec![BlockNode::Paragraph(paragraph)])
        };

        // Inside the bold run, and up to both of its boundaries.
        assert_eq!(copy(10..12), "ol\n");
        assert_eq!(copy(9..13), "bold\n");
        // Inside the plain text before it, up to the boundary.
        assert_eq!(copy(0..9), "This has \n");
        // Across the boundary, the selection takes in two styles.
        assert_eq!(copy(5..16), "has **bold** te");
        assert_eq!(copy(8..10), " **b**");
    }

    #[test]
    fn source_across_styles_drops_the_url_of_a_link_selected_alone() {
        let link = TextMark::default().link(LinkMark {
            url: "https://example.com".into(),
            ..Default::default()
        });
        let paragraph = paragraph_with_children(vec![
            InlineNode::new("see ").marks(vec![(0..4, TextMark::default())]),
            InlineNode::new("the docs").marks(vec![(0..8, link)]),
        ]);

        set_paragraph_selection(&paragraph, 4..12);
        assert_eq!(
            copy_across_styles(vec![BlockNode::Paragraph(paragraph.clone())]),
            "the docs\n"
        );

        set_paragraph_selection(&paragraph, 0..12);
        assert_eq!(
            copy_across_styles(vec![BlockNode::Paragraph(paragraph)]),
            "see [the docs](https://example.com)"
        );
    }

    #[test]
    fn source_across_styles_drops_the_markup_of_a_single_block() {
        let heading = BlockNode::Heading {
            level: 2,
            children: selected_paragraph("Title"),
            span: None,
        };
        assert_eq!(copy_across_styles(vec![heading]), "Title\n");

        let code = CodeBlock::from_code("let a = 1;\nlet b = 2;", Some("rust"));
        code.set_selection(0..10);
        assert_eq!(
            copy_across_styles(vec![BlockNode::CodeBlock(code)]),
            "let a = 1;\n"
        );

        let item = |text: &str| BlockNode::ListItem {
            children: vec![BlockNode::Paragraph(selected_paragraph(text))],
            spread: false,
            checked: None,
            task_marker: None,
            span: None,
        };
        let unselected_item = BlockNode::ListItem {
            children: vec![BlockNode::Paragraph(paragraph_with_children(vec![
                InlineNode::new("two"),
            ]))],
            spread: false,
            checked: None,
            task_marker: None,
            span: None,
        };
        let list = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![item("one"), unselected_item],
        };
        assert_eq!(copy_across_styles(vec![list]), "one\n");
    }

    #[test]
    fn source_across_styles_keeps_the_source_across_blocks() {
        let item = |text: &str| BlockNode::ListItem {
            children: vec![BlockNode::Paragraph(selected_paragraph(text))],
            spread: false,
            checked: None,
            task_marker: None,
            span: None,
        };
        let list = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![item("one"), item("two")],
        };
        assert_eq!(copy_across_styles(vec![list]), "- one\n- two");

        assert_eq!(
            copy_across_styles(vec![
                BlockNode::Paragraph(selected_paragraph("start")),
                BlockNode::Paragraph(selected_paragraph("end")),
            ]),
            "start\n\nend"
        );
    }

    #[test]
    fn source_across_styles_keeps_the_source_of_an_inline_object() {
        let formula = InlineNode::custom(MarkdownNode::new("math", ()).text("x").markdown("$x$"));
        *formula.custom_selection.lock().unwrap() = true;
        let paragraph = Paragraph {
            children: vec![formula],
            ..Default::default()
        };
        assert_eq!(
            copy_across_styles(vec![BlockNode::Paragraph(paragraph)]),
            "$x$"
        );
    }

    fn selected_paragraph(text: &str) -> Paragraph {
        let len = text.len();
        let paragraph = paragraph_with_children(vec![
            InlineNode::new(text).marks(vec![(0..len, TextMark::default())]),
        ]);
        set_paragraph_selection(&paragraph, 0..len);
        paragraph
    }

    #[test]
    fn heading_selected_source_prefixes_hashes() {
        let heading = BlockNode::Heading {
            level: 2,
            children: selected_paragraph("Title"),
            span: None,
        };
        assert_eq!(heading.selected_text(SelectionFormat::Source), "## Title\n");
        // Rendered text keeps no marker.
        assert_eq!(heading.selected_text(SelectionFormat::Plain), "Title\n");
    }

    #[test]
    fn unordered_list_selected_source_prefixes_dash() {
        let list = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("one"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(
            list.selected_text(SelectionFormat::Source),
            "- one\n- two\n"
        );
    }

    #[test]
    fn ordered_list_selected_source_preserves_start() {
        let list = BlockNode::List {
            ordered: true,
            start: Some(3),
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("three"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(list.to_markdown(), "3. three\n4. four");
        assert_eq!(
            list.selected_text(SelectionFormat::Source),
            "3. three\n4. four\n"
        );
    }

    #[test]
    fn ordered_list_selected_source_preserves_nested_starts_and_continuations() {
        let nested = BlockNode::List {
            ordered: true,
            start: Some(4),
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("nested"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("again"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        let nested_list = BlockNode::List {
            ordered: true,
            start: Some(3),
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("three")), nested],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(
            nested_list.selected_text(SelectionFormat::Source),
            "3. three\n   4. nested\n   5. again\n4. four\n"
        );

        let loose_list = BlockNode::List {
            ordered: true,
            start: Some(3),
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![
                        BlockNode::Paragraph(selected_paragraph("loose")),
                        BlockNode::Paragraph(selected_paragraph("continuation")),
                    ],
                    spread: true,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("four"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(
            loose_list.selected_text(SelectionFormat::Source),
            "3. loose\n   continuation\n4. four\n"
        );
    }

    #[test]
    fn nested_list_selected_source_indents_sublists() {
        // - one
        //   - nested
        // - two
        let nested = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![BlockNode::ListItem {
                children: vec![BlockNode::Paragraph(selected_paragraph("nested"))],
                spread: false,
                checked: None,
                task_marker: None,
                span: None,
            }],
        };
        let list = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("one")), nested],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(
            list.selected_text(SelectionFormat::Source),
            "- one\n  - nested\n- two\n"
        );
    }

    #[test]
    fn task_list_selected_source_restores_checkboxes() {
        let list = BlockNode::List {
            ordered: false,
            start: None,
            span: None,
            children: vec![
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("done"))],
                    spread: false,
                    checked: Some(true),
                    task_marker: None,
                    span: None,
                },
                BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(selected_paragraph("todo"))],
                    spread: false,
                    checked: Some(false),
                    task_marker: None,
                    span: None,
                },
            ],
        };
        assert_eq!(
            list.selected_text(SelectionFormat::Source),
            "- [x] done\n- [ ] todo\n"
        );
    }

    #[test]
    fn blockquote_selected_source_prefixes_gt() {
        let quote = BlockNode::Blockquote {
            span: None,
            children: vec![BlockNode::Paragraph(selected_paragraph("quoted text"))],
        };
        assert_eq!(
            quote.selected_text(SelectionFormat::Source),
            "> quoted text\n"
        );
    }

    #[test]
    fn table_selected_source_pipes_cells_with_alignment_row() {
        let cell = |text: &str| TableCell {
            children: selected_paragraph(text),
            width: None,
        };
        let table = Table {
            children: vec![
                TableRow {
                    children: vec![cell("Name"), cell("Age")],
                },
                TableRow {
                    children: vec![cell("Alice"), cell("30")],
                },
            ],
            column_aligns: vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
            span: None,
            table_data_cache: TableDataCache::default(),
            column_widths_cache: TableColumnWidthsCache::default(),
        };
        let block = BlockNode::Table(table);
        assert_eq!(
            block.selected_text(SelectionFormat::Source),
            "| Name | Age |\n| :-- | --: |\n| Alice | 30 |\n"
        );
    }

    /// A drag that starts in a table cell stays in it, so the copy is the
    /// cell's text alone: no pipes, no delimiter row, no other cells or rows.
    #[test]
    fn a_selection_in_one_table_cell_copies_only_that_cell() {
        let table = table_of(
            vec![
                vec![plain_cell("Name"), plain_cell("Age")],
                vec![
                    TableCell {
                        children: selected_paragraph("Alice"),
                        width: None,
                    },
                    plain_cell("30"),
                ],
            ],
            vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
        );
        let block = BlockNode::Table(table);
        assert_eq!(block.selected_text(SelectionFormat::Plain).trim(), "Alice");
        assert_eq!(block.selected_text(SelectionFormat::Source), "Alice\n");
    }

    /// A cell holding plain text, as `Table::to_markdown` and
    /// `Table::table_data` see it (neither needs a selection).
    fn plain_cell(text: &str) -> TableCell {
        TableCell {
            children: Paragraph::new(text.to_string()),
            width: None,
        }
    }

    fn table_of(rows: Vec<Vec<TableCell>>, column_aligns: Vec<ColumnumnAlign>) -> Table {
        Table {
            children: rows
                .into_iter()
                .map(|children| TableRow { children })
                .collect(),
            column_aligns,
            span: None,
            table_data_cache: TableDataCache::default(),
            column_widths_cache: TableColumnWidthsCache::default(),
        }
    }

    #[test]
    fn table_to_markdown_pipes_cells_with_alignment_row() {
        let table = table_of(
            vec![
                vec![plain_cell("Name"), plain_cell("Age"), plain_cell("Score")],
                vec![plain_cell("Alice"), plain_cell("30"), plain_cell("9.5")],
            ],
            vec![
                ColumnumnAlign::Left,
                ColumnumnAlign::Center,
                ColumnumnAlign::Right,
            ],
        );

        assert_eq!(
            table.to_markdown(),
            "| Name | Age | Score |\n| :-- | :-: | --: |\n| Alice | 30 | 9.5 |"
        );
        // The block arm delegates to it.
        assert_eq!(
            BlockNode::Table(table.clone()).to_markdown(),
            table.to_markdown()
        );
    }

    #[test]
    fn table_to_markdown_keeps_outer_pipes_for_a_single_column() {
        let table = table_of(
            vec![vec![plain_cell("Symbol")], vec![plain_cell("TSLA.US")]],
            vec![ColumnumnAlign::Left],
        );

        assert_eq!(table.to_markdown(), "| Symbol |\n| :-- |\n| TSLA.US |");
    }

    #[test]
    fn table_to_markdown_escapes_pipes_and_keeps_inline_marks() {
        let bold = TableCell {
            children: paragraph_with_children(vec![
                InlineNode::new("bold").marks(vec![(0..4, TextMark::default().bold())]),
            ]),
            width: None,
        };
        let table = table_of(
            vec![
                vec![plain_cell("a | b"), plain_cell("plain")],
                vec![plain_cell("c"), bold],
            ],
            vec![ColumnumnAlign::Left, ColumnumnAlign::Left],
        );

        assert_eq!(
            table.to_markdown(),
            "| a \\| b | plain |\n| :-- | :-- |\n| c | **bold** |"
        );
    }

    #[test]
    fn table_data_snapshots_plain_cells_and_markdown() {
        let mut table = table_of(
            vec![
                vec![plain_cell("  Name  "), plain_cell("Age")],
                vec![plain_cell("Alice"), plain_cell("30")],
            ],
            vec![ColumnumnAlign::Left, ColumnumnAlign::Right],
        );
        table.span = Some(Span { start: 4, end: 42 });

        let data = table.table_data();
        assert_eq!(data.headers, vec!["Name", "Age"]);
        assert_eq!(data.rows, vec![vec!["Alice", "30"]]);
        assert_eq!(data.markdown, table.to_markdown());
        assert_eq!(data.span, Some(4..42));
    }

    #[test]
    fn cloned_table_keeps_cached_table_data() {
        // Streaming appends deep-clone every block; the clone must reuse the
        // cached snapshot instead of rebuilding it.
        let table = table_of(
            vec![vec![plain_cell("Name")], vec![plain_cell("Alice")]],
            vec![ColumnumnAlign::Left],
        );
        let data = table.cached_table_data();

        #[expect(
            clippy::redundant_clone,
            reason = "This test verifies that cloning a table shares its cached snapshot"
        )]
        let cloned = table.clone();
        assert!(Arc::ptr_eq(&data, &cloned.cached_table_data()));
    }

    #[test]
    fn table_data_handles_tables_without_rows() {
        // Header only: still a valid table, with no data rows.
        let header_only = table_of(
            vec![vec![plain_cell("Name"), plain_cell("Age")]],
            vec![ColumnumnAlign::Left, ColumnumnAlign::Left],
        );
        let data = header_only.table_data();
        assert_eq!(data.headers, vec!["Name", "Age"]);
        assert!(data.rows.is_empty());
        assert_eq!(data.markdown, "| Name | Age |\n| :-- | :-- |");

        // No rows at all (a table still streaming in): an empty snapshot.
        assert_eq!(Table::default().table_data(), TableData::default());
    }

    #[test]
    fn test_image_node_source() {
        use gpui::{ImageFormat, ImageSource, Resource};

        fn image_node(url: &str) -> ImageNode {
            ImageNode {
                url: url.into(),
                ..Default::default()
            }
        }

        // Document-provided values stay URI-backed, including `file://` and
        // scheme-less strings, so the document never gets implicit
        // filesystem access through `Resource::Embedded`.
        fn assert_uri(url: &str) {
            match image_node(url).source() {
                ImageSource::Resource(Resource::Uri(uri)) => assert_eq!(uri.as_ref(), url),
                _ => panic!("expected Uri for {url:?}"),
            }
        }
        assert_uri("https://example.com/logo.png");
        assert_uri("http://example.com/logo.png");
        assert_uri("website/public/logo.svg");
        assert_uri("./images/a.png");
        assert_uri("../images/a.png");
        assert_uri("/absolute/path/logo.svg");
        assert_uri("file:///absolute/path/logo.svg");
        assert_uri(r"C:\images\logo.png");
        assert_uri("docs/a:b.png");
        assert_uri("data:text/plain;base64,aGVsbG8=");

        // A `data:` image is decoded once and the same decoded image is
        // handed to every render.
        let node = image_node("data:image/png;base64,iVBORw0KGgo=");
        let ImageSource::Image(first) = node.source() else {
            panic!("expected an embedded image");
        };
        assert_eq!(first.format(), ImageFormat::Png);
        assert_eq!(first.bytes(), b"\x89PNG\r\n\x1a\n");
        let ImageSource::Image(second) = node.source() else {
            panic!("expected an embedded image");
        };
        assert!(Arc::ptr_eq(&first, &second));
    }

    /// Images with nothing between them share a line, as a browser draws
    /// `<img>` inline; the plain image path stacked them one per row.
    #[test]
    fn a_paragraph_of_several_images_is_an_inline_flow() {
        use crate::text::format::markdown;

        let mut node_cx = NodeContext::default();
        for (source, expected) in [
            ("![a](a.png)", false),
            ("![a](a.png)![b](b.png)", true),
            (
                "[![a](a.png)](https://a.com)[![b](b.png)](https://b.com)",
                true,
            ),
            ("![a](a.png) ![b](b.png)", true),
        ] {
            let document = markdown::parse(source, &mut node_cx).unwrap();
            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected a paragraph for {source}");
            };
            assert_eq!(paragraph.should_render_inline_flow(), expected, "{source}");
        }
    }

    /// Superscript and subscript change size and baseline, which a plain
    /// `Inline` cannot paint, so a script mark takes the inline flow.
    #[test]
    fn a_paragraph_with_a_superscript_is_an_inline_flow() {
        use crate::text::format::markdown;

        let mut node_cx = NodeContext::default();
        for (source, expected) in [
            ("plain body", false),
            ("mc<sup>2</sup>", true),
            ("H<sub>2</sub>O", true),
        ] {
            let document = markdown::parse(source, &mut node_cx).unwrap();
            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected a paragraph for {source}");
            };
            assert_eq!(paragraph.should_render_inline_flow(), expected, "{source}");
        }
    }

    fn image_paragraph(alt: &str, url: &str) -> Paragraph {
        let image = ImageNode {
            url: url.into(),
            alt: Some(alt.into()),
            ..Default::default()
        };
        Paragraph {
            span: None,
            children: vec![InlineNode::image(image)],
            link_refs: HashMap::new(),
            state: Arc::new(Mutex::new(InlineState::default())),
            render_cache: ParagraphRenderCache::default(),
        }
    }

    /// A paragraph that is only an image takes the plain image path, not the
    /// flow; when the image fails to load it still shows the broken image
    /// icon and alt text in the paragraph's typography, instead of nothing.
    #[test]
    fn image_only_paragraph_that_fails_to_load_shows_its_alt_text() {
        use super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
        use super::super::inline_flow::broken_image_size;
        use gpui::{
            AbsoluteLength, AvailableSpace, Context, Render, Size, TestApp, TextStyle, canvas, size,
        };
        use std::{cell::Cell, rc::Rc};

        struct Probe {
            measured: Rc<Cell<Option<(Size<Pixels>, Size<Pixels>)>>>,
        }

        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let measured = self.measured.clone();
                canvas(
                    move |_, window, cx| {
                        let style = TextStyle {
                            font_family: BODY.into(),
                            font_size: AbsoluteLength::Pixels(px(10.)),
                            line_height: px(20.).into(),
                            ..Default::default()
                        };
                        let mut node_cx = NodeContext::default();
                        node_cx.image_source = Some(Arc::new(|_: &gpui::SharedUri| {
                            ImageSource::from(|_: &mut Window, _: &mut App| {
                                Some(Err(gpui::ImageCacheError::Asset("not found".into())))
                            })
                        }));
                        let paragraph = image_paragraph("The build graph", "missing.png");
                        assert!(!paragraph.should_render_inline_flow());
                        window.with_text_style(
                            Some(style.subtract(&Default::default())),
                            |window| {
                                let mut element = paragraph.render(None, &node_cx, window, cx);
                                let laid_out = element.layout_as_root(
                                    size(
                                        AvailableSpace::Definite(px(300.)),
                                        AvailableSpace::MinContent,
                                    ),
                                    window,
                                    cx,
                                );
                                let expected = broken_image_size(
                                    "The build graph",
                                    &window.text_style(),
                                    window.line_height(),
                                    window.rem_size(),
                                    window,
                                );
                                measured.set(Some((laid_out, expected)));
                            },
                        );
                    },
                    |_, _, _, _| {},
                )
                .size_full()
            }
        }

        let measured = Rc::new(Cell::new(None));
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        let mut window = app.open_window(|_, _| Probe {
            measured: measured.clone(),
        });
        window.draw();

        let (laid_out, expected) = measured.get().expect("measured in prepaint");
        let alt_width = WideMonoTextSystem::width_of("The build graph", BODY, px(10.));
        assert!(
            expected.width > alt_width,
            "{expected:?} has room for the icon and the alt text"
        );
        assert_eq!(laid_out.height, expected.height);
        assert!(
            laid_out.width >= expected.width,
            "{laid_out:?} holds the broken image {expected:?}"
        );
    }

    #[test]
    fn reconstruct_markdown_emits_sup_and_sub_tags() {
        assert_eq!(
            reconstruct_markdown("2", &[(0..1, TextMark::default().superscript())], 0..1),
            "<sup>2</sup>"
        );
        assert_eq!(
            reconstruct_markdown("2", &[(0..1, TextMark::default().subscript())], 0..1),
            "<sub>2</sub>"
        );
    }

    #[test]
    fn paragraph_to_markdown_emits_superscript_link() {
        let link = LinkMark {
            url: "https://x.test/2".into(),
            ..Default::default()
        };
        let children = vec![
            InlineNode::new("2").marks(vec![(0..1, TextMark::default().superscript().link(link))]),
        ];
        let paragraph = paragraph_with_children(children);
        assert_eq!(
            paragraph.to_markdown().trim_end(),
            "[<sup>2</sup>](https://x.test/2)"
        );
    }

    #[test]
    fn paragraph_to_markdown_emits_sup_and_sub_tags() {
        let children = vec![
            InlineNode::new("mc").marks(vec![(0..2, TextMark::default())]),
            InlineNode::new("2").marks(vec![(0..1, TextMark::default().superscript())]),
            InlineNode::new(" H").marks(vec![(0..2, TextMark::default())]),
            InlineNode::new("2").marks(vec![(0..1, TextMark::default().subscript())]),
            InlineNode::new("O").marks(vec![(0..1, TextMark::default())]),
        ];
        let paragraph = paragraph_with_children(children);
        assert_eq!(paragraph.to_markdown(), "mc<sup>2</sup> H<sub>2</sub>O\n\n");
    }

    /// Every mark round-trips, including the two Markdown has no plain syntax
    /// for.
    #[test]
    fn marks_round_trip_through_reconstruction() {
        let wrap = |mark: TextMark| reconstruct_markdown("x", &[(0..1, mark)], 0..1);

        assert_eq!(wrap(TextMark::default().bold()), "**x**");
        assert_eq!(wrap(TextMark::default().italic()), "*x*");
        assert_eq!(wrap(TextMark::default().code()), "`x`");
        assert_eq!(wrap(TextMark::default().strikethrough()), "~~x~~");
        assert_eq!(
            wrap(TextMark::default().highlight(gpui::rgb(0xfef08a).into())),
            "==x=="
        );
        // No Markdown syntax for underline, so it keeps the tag it came from.
        assert_eq!(wrap(TextMark::default().underline()), "<u>x</u>");
        assert_eq!(wrap(TextMark::default().superscript()), "<sup>x</sup>");
        assert_eq!(wrap(TextMark::default().subscript()), "<sub>x</sub>");

        // A link keeps its title, which Markdown carries after the URL.
        assert_eq!(
            wrap(TextMark::default().link(LinkMark {
                url: "https://example.com".into(),
                title: Some("Tip".into()),
                ..Default::default()
            })),
            "[x](https://example.com \"Tip\")"
        );
    }

    /// A parent mark covers its children's, so the marks of one run overlap.
    /// Copying such a run writes each byte once, with every mark on it.
    #[test]
    fn paragraph_selected_source_keeps_overlapping_marks() {
        let children = vec![InlineNode::new("abcd").marks(vec![
            (0..2, TextMark::default().underline()),
            (0..4, TextMark::default().strikethrough()),
        ])];
        let paragraph = paragraph_with_children(children);
        set_paragraph_selection(&paragraph, 0..4);
        assert_eq!(paragraph.selected_source(), "~~<u>ab</u>cd~~");

        let children = vec![InlineNode::new("bold code").marks(vec![
            (5..9, TextMark::default().code()),
            (0..9, TextMark::default().bold()),
        ])];
        let paragraph = paragraph_with_children(children);
        set_paragraph_selection(&paragraph, 0..9);
        assert_eq!(paragraph.selected_source(), "**bold `code`**");
    }

    /// A block the selection covers whole comes straight from the source, so it
    /// keeps what the author wrote instead of a normalized reconstruction.
    #[test]
    fn document_selected_source_slices_covered_blocks_from_the_source() {
        use crate::text::document::ParsedDocument;

        // `_italic_`, the `3.` start and the column padding all survive only
        // because the block is copied, not rebuilt.
        let source = "start\n\n3. _one_\n4. two\n\n---\n\nend";
        let list = "3. _one_\n4. two";
        let list_start = source.find(list).unwrap();
        let rule_start = source.find("---").unwrap();

        let document = ParsedDocument {
            source: source.into(),
            footnotes: None,
            blocks: vec![
                BlockNode::Paragraph(selected_paragraph("start")),
                BlockNode::List {
                    ordered: true,
                    start: Some(3),
                    children: vec![],
                    span: Some(Span {
                        start: list_start,
                        end: list_start + list.len(),
                    }),
                },
                BlockNode::HorizontalRule {
                    span: Some(Span {
                        start: rule_start,
                        end: rule_start + 3,
                    }),
                },
                BlockNode::Paragraph(selected_paragraph("end")),
            ]
            .into(),
        };

        assert_eq!(
            document.selected_text(SelectionFormat::Source, None),
            "start\n\n3. _one_\n4. two\n\n---\n\nend"
        );
    }

    #[test]
    fn document_selected_source_includes_enclosed_image() {
        use crate::text::document::ParsedDocument;

        // A standalone image between two selected paragraphs is covered by the
        // selection, so it is copied whole even though it holds no selection of
        // its own — straight out of the source the parser located it in.
        let source = "before\n\n![alt](https://example.com/i.png)\n\nafter";
        let image_markdown = "![alt](https://example.com/i.png)";
        let start = source.find(image_markdown).unwrap();
        let mut image = image_paragraph("alt", "https://example.com/i.png");
        image.span = Some(Span {
            start,
            end: start + image_markdown.len(),
        });

        let document = ParsedDocument {
            source: source.into(),
            footnotes: None,
            blocks: vec![
                BlockNode::Paragraph(selected_paragraph("before")),
                BlockNode::Paragraph(image),
                BlockNode::Paragraph(selected_paragraph("after")),
            ]
            .into(),
        };
        assert_eq!(
            document.selected_text(SelectionFormat::Source, None),
            "before\n\n![alt](https://example.com/i.png)\n\nafter"
        );
    }

    #[test]
    fn document_selected_source_drops_unenclosed_image() {
        use crate::text::document::ParsedDocument;

        // An image after the only selected block, with nothing selected after
        // it, is not enclosed and is dropped.
        let document = ParsedDocument {
            source: String::new().into(),
            footnotes: None,
            blocks: vec![
                BlockNode::Paragraph(selected_paragraph("before")),
                BlockNode::Paragraph(image_paragraph("alt", "u")),
            ]
            .into(),
        };
        assert_eq!(
            document.selected_text(SelectionFormat::Source, None),
            "before"
        );
    }

    fn selected_code_block(code: &str, lang: Option<&str>) -> BlockNode {
        let block = CodeBlock::new(
            code.to_string().into(),
            lang.map(|l| l.to_string().into()),
            None::<Span>,
        );
        if let Ok(mut state) = block.state.lock() {
            let len = state.text.len();
            state.selection = Some((0..len).into());
        }
        BlockNode::CodeBlock(block)
    }

    #[test]
    fn code_block_selected_source_wraps_in_fence_with_lang() {
        let block = selected_code_block("let x = 1;\n", Some("rust"));
        let code = block.selected_text(SelectionFormat::Plain);
        let code_trimmed = code.trim_end_matches('\n');
        // The source wraps the (trailing-newline-trimmed) selected code in a
        // fenced block carrying the language; the block arm adds one trailing
        // newline.
        assert_eq!(
            block.selected_text(SelectionFormat::Source),
            format!("```rust\n{}\n```\n", code_trimmed)
        );
        assert!(
            block
                .selected_text(SelectionFormat::Source)
                .starts_with("```rust\n")
        );
        assert!(
            block
                .selected_text(SelectionFormat::Source)
                .trim_end()
                .ends_with("\n```")
        );
    }

    #[test]
    fn code_block_selected_source_without_lang() {
        let block = selected_code_block("plain\n", None);
        let code_trimmed = block.selected_text(SelectionFormat::Plain);
        let code_trimmed = code_trimmed.trim_end_matches('\n');
        assert_eq!(
            block.selected_text(SelectionFormat::Source),
            format!("```\n{}\n```\n", code_trimmed)
        );
    }

    #[test]
    fn document_selected_source_joins_blocks_with_blank_line() {
        use crate::text::document::ParsedDocument;

        // A heading, a paragraph, and a two-item ordered list, each fully
        // selected. Top-level blocks must be separated by a blank line so the
        // copied Markdown re-renders with the same structure.
        let document = ParsedDocument {
            source: String::new().into(),
            footnotes: None,
            blocks: vec![
                BlockNode::Heading {
                    level: 1,
                    children: selected_paragraph("Title"),
                    span: None,
                },
                BlockNode::Paragraph(selected_paragraph("A paragraph.")),
                selected_code_block("let x = 1;\n", Some("rust")),
                BlockNode::List {
                    ordered: true,
                    start: Some(1),
                    span: None,
                    children: vec![
                        BlockNode::ListItem {
                            children: vec![BlockNode::Paragraph(selected_paragraph("one"))],
                            spread: false,
                            checked: None,
                            task_marker: None,
                            span: None,
                        },
                        BlockNode::ListItem {
                            children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                            spread: false,
                            checked: None,
                            task_marker: None,
                            span: None,
                        },
                    ],
                },
            ]
            .into(),
        };

        assert_eq!(
            document.selected_text(SelectionFormat::Source, None),
            "# Title\n\nA paragraph.\n\n```rust\nlet x = 1;\n```\n\n1. one\n2. two"
        );
    }

    #[test]
    fn code_block_equality_includes_code_content() {
        let first = CodeBlock::new("let value = 1;".into(), Some("rust".into()), None::<Span>);
        let second = CodeBlock::new("let value = 2;".into(), Some("rust".into()), None::<Span>);

        assert_ne!(first, second);
    }
}
