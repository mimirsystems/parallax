#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::node::TextScript;
    use gpui::ParentElement;

    #[test]
    fn parser_panic_falls_back_to_plain_text() {
        // markdown 1.0.0 panics on this input (wooorm/markdown-rs#275).
        let source = "a\n===\n---\nb\n===";
        let document = parse(source, &mut NodeContext::default()).expect("parse");
        assert_eq!(document.source.as_ref(), source);
        let [BlockNode::Paragraph(paragraph)] = document.blocks.as_slice() else {
            panic!("expected one paragraph, got {:?}", document.blocks);
        };
        let text: String = paragraph.children.iter().map(|c| c.text.as_ref()).collect();
        assert_eq!(text, "a\n===\n---\nb\n===");
    }

    use crate::text::{MarkdownExtensions, MarkdownNode, MarkdownPlugin};

    /// The alignment of each top-level block of `source`.
    fn top_level_aligns(source: &str) -> Vec<(String, Option<TextAlign>)> {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        document
            .blocks
            .iter()
            .map(|block| {
                let align = match block {
                    BlockNode::Root { align, .. } => *align,
                    _ => None,
                };
                (block.text().trim().to_string(), align)
            })
            .filter(|(text, _)| !text.is_empty())
            .collect()
    }

    #[test]
    fn test_markdown_inside_an_aligned_div() {
        let center = Some(TextAlign::Center);
        let source = "<div align=\"center\">\n\n# Title\n\nSubtitle\n\n</div>\n\nBody";
        assert_eq!(
            top_level_aligns(source),
            vec![
                ("Title".to_string(), center),
                ("Subtitle".to_string(), center),
                ("Body".to_string(), None),
            ]
        );

        // A `<div>` without `align` keeps the outer one.
        let source = "<div align=\"right\">\n\n<div>\n\nInner\n\n</div>\n\nOuter\n\n</div>";
        assert_eq!(
            top_level_aligns(source),
            vec![
                ("Inner".to_string(), Some(TextAlign::Right)),
                ("Outer".to_string(), Some(TextAlign::Right)),
            ]
        );

        // A one-block `<p align>` is aligned by the HTML parser.
        let mut cx = NodeContext::default();
        let document = parse("<p align=\"center\">Logo</p>\n\nBody", &mut cx).unwrap();
        let BlockNode::Root { children, .. } = &document.blocks[0] else {
            panic!("expected a root, got {:?}", document.blocks[0]);
        };
        assert!(matches!(
            &children[0],
            BlockNode::Root {
                align: Some(TextAlign::Center),
                ..
            }
        ));
    }

    fn first_paragraph(block: &BlockNode) -> Option<&Paragraph> {
        match block {
            BlockNode::Paragraph(paragraph)
            | BlockNode::Heading {
                children: paragraph,
                ..
            } => Some(paragraph),
            BlockNode::Root { children, .. }
            | BlockNode::Blockquote { children, .. }
            | BlockNode::List { children, .. }
            | BlockNode::ListItem { children, .. } => children.iter().find_map(first_paragraph),
            _ => None,
        }
    }

    fn first_code_block(block: &BlockNode) -> Option<&CodeBlock> {
        match block {
            BlockNode::CodeBlock(code) => Some(code),
            BlockNode::Root { children, .. }
            | BlockNode::Blockquote { children, .. }
            | BlockNode::List { children, .. }
            | BlockNode::ListItem { children, .. } => children.iter().find_map(first_code_block),
            _ => None,
        }
    }

    fn selected_rendered_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let paragraph = document
            .blocks
            .iter()
            .find_map(first_paragraph)
            .expect("expected paragraph");
        let rendered = paragraph.text();
        let mut state = paragraph.state.lock().unwrap();
        state.set_text(rendered.into());
        state.selection = Some(selection.into());
        drop(state);
        document.selected_source_range()
    }

    fn select_rendered_range(source: &str, selection: Range<usize>) -> Range<usize> {
        selected_rendered_range(source, selection).expect("source range")
    }

    fn selected_code_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let code = document
            .blocks
            .iter()
            .find_map(first_code_block)
            .expect("expected code block");
        code.set_selection(selection);
        document.selected_source_range()
    }

    fn selected_mdx_rendered_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
        let mut cx = NodeContext {
            markdown_extensions: Arc::new(MarkdownExtensions::default().mdx()),
            ..Default::default()
        };
        let document = parse(source, &mut cx).unwrap();
        let paragraph = document
            .blocks
            .iter()
            .find_map(first_paragraph)
            .expect("expected MDX paragraph");
        let rendered = paragraph.text();
        let mut state = paragraph.state.lock().unwrap();
        state.set_text(rendered.into());
        state.selection = Some(selection.into());
        drop(state);
        document.selected_source_range()
    }

    fn selected_mdx_code(source: &str, selected_text: &str) -> Option<Range<usize>> {
        let mut cx = NodeContext {
            markdown_extensions: Arc::new(MarkdownExtensions::default().mdx()),
            ..Default::default()
        };
        let document = parse(source, &mut cx).unwrap();
        let code = document
            .blocks
            .iter()
            .find_map(first_code_block)
            .expect("expected MDX code block");
        let code_text = code.code();
        let start = code_text.find(selected_text).expect("selected MDX code");
        code.set_selection(start..start + selected_text.len());
        document.selected_source_range()
    }

    #[test]
    fn table_rows_keep_missing_cells_implicit() {
        let mut cx = NodeContext::default();
        let document = parse(
            "| A | B | C |\n| --- | --- | --- |\n| one |\n| two | three | four | ignored |\n| five | | six |\n",
            &mut cx,
        )
        .unwrap();
        let BlockNode::Table(table) = &document.blocks[0] else {
            panic!("expected table");
        };
        assert_eq!(table.column_aligns.len(), 3);
        assert_eq!(
            table
                .children
                .iter()
                .map(|row| row.children.len())
                .collect::<Vec<_>>(),
            [3, 1, 3, 3]
        );
        assert_eq!(table.children[1].children[0].children.text(), "one");
        assert_eq!(table.children[2].children[2].children.text(), "four");
        assert!(table.children[3].children[1].children.text().is_empty());
        assert_eq!(table.children[3].children[2].children.text(), "six");
    }

    #[test]
    fn sparse_table_cell_count_tracks_source_cells() {
        for (columns, rows) in [(32, 64), (64, 128)] {
            let source = format!(
                "{}|\n{}|\n{}",
                "|h".repeat(columns),
                "|---".repeat(columns),
                "|x|\n".repeat(rows),
            );
            let mut cx = NodeContext::default();
            let document = parse(&source, &mut cx).unwrap();
            let BlockNode::Table(table) = &document.blocks[0] else {
                panic!("expected table");
            };
            assert_eq!(table.column_aligns.len(), columns);
            assert_eq!(table.children.len(), rows + 1);
            assert_eq!(table.children[0].children.len(), columns);
            assert!(
                table.children[1..]
                    .iter()
                    .all(|row| row.children.len() == 1)
            );
            assert_eq!(
                table
                    .children
                    .iter()
                    .map(|row| row.children.len())
                    .sum::<usize>(),
                columns + rows
            );
        }
    }

    #[test]
    fn selected_source_range_uses_the_selected_identical_styled_occurrence() {
        let source = "**same** then **same**";
        assert_eq!(select_rendered_range(source, 10..14), 16..20);
    }

    #[test]
    fn selected_source_range_maps_partial_styled_text() {
        let source = "**same** then **same**";
        assert_eq!(select_rendered_range(source, 11..13), 17..19);
    }

    #[test]
    fn source_segments_compact_contiguous_one_to_one_mappings() {
        let source = "plain text";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let paragraph = first_paragraph(&document.blocks[0]).unwrap();
        assert_eq!(
            paragraph.children[0].source_segments,
            vec![SourceSegment {
                rendered: 0..source.len(),
                source: 0..source.len(),
                linear: true,
            }]
        );

        assert_eq!(select_rendered_range(source, 2..7), 2..7);
    }

    #[test]
    fn source_alignment_compacts_long_whitespace_runs() {
        for raw in [
            "a ".repeat(16_384),
            format!("a{}b", " ".repeat(32_768)),
            format!("a{}b\n", " \t".repeat(16_384)),
        ] {
            let segments = aligned_source_segments(&raw, &raw, 7, true, true);
            assert_eq!(
                segments,
                vec![SourceSegment {
                    rendered: 0..raw.len(),
                    source: 7..7 + raw.len(),
                    linear: true,
                }]
            );
            assert!(
                segments.capacity() < 64,
                "compaction must not retain a per-character allocation"
            );
        }
    }

    #[test]
    fn source_alignment_preserves_multiline_code_and_final_newline() {
        let raw = "x\n".repeat(16_384);
        let rendered = &raw[..raw.len() - 1];
        assert_eq!(
            aligned_source_segments(&raw, rendered, 4, false, false),
            vec![SourceSegment {
                rendered: 0..rendered.len(),
                source: 4..4 + rendered.len(),
                linear: true,
            }]
        );
        assert_eq!(
            aligned_source_segments("a\n> \n", "a\n\n", 0, false, false),
            vec![
                SourceSegment {
                    rendered: 0..2,
                    source: 0..2,
                    linear: true,
                },
                SourceSegment {
                    rendered: 2..3,
                    source: 2..5,
                    linear: false,
                },
            ]
        );
    }

    #[test]
    fn source_alignment_keeps_soft_breaks_and_entities_atomic() {
        assert_eq!(
            aligned_source_segments("a \r\nb", "a b", 9, true, true),
            vec![
                SourceSegment {
                    rendered: 0..1,
                    source: 9..10,
                    linear: true,
                },
                SourceSegment {
                    rendered: 1..2,
                    source: 11..13,
                    linear: false,
                },
                SourceSegment {
                    rendered: 2..3,
                    source: 13..14,
                    linear: true,
                },
            ]
        );
        let entity = "&NotEqualTilde;";
        let decoded = "\u{2242}\u{338}";
        assert_eq!(
            aligned_source_segments(entity, decoded, 3, true, true),
            vec![SourceSegment {
                rendered: 0..decoded.len(),
                source: 3..3 + entity.len(),
                linear: false,
            }]
        );
    }

    #[test]
    fn source_alignment_resumes_after_unmapped_characters() {
        let raw = "abc".repeat(4_096);
        let mut positions = None;
        assert_eq!(source_char_offset(&raw, 0, 'b', &mut positions), Some(1));
        assert!(positions.is_none(), "successful scans need no index");
        assert_eq!(
            source_char_offset(&raw, 0, '\u{fffd}', &mut positions),
            None
        );
        assert!(positions.is_some(), "failed scans must not be repeated");
        assert_eq!(source_char_offset(&raw, 2, 'b', &mut positions), Some(4));
        assert_eq!(
            source_char_offset(&raw, raw.len(), 'a', &mut positions),
            None
        );

        let missing = "\u{fffd}".repeat(4_096);
        assert_eq!(
            aligned_source_segments(&raw, &format!("{missing}abc"), 5, true, true),
            vec![SourceSegment {
                rendered: missing.len()..missing.len() + 3,
                source: 5..8,
                linear: true,
            }]
        );
        assert_eq!(
            aligned_source_segments("&amp;z", &format!("{missing}&z"), 0, true, true),
            vec![
                SourceSegment {
                    rendered: missing.len()..missing.len() + 1,
                    source: 0..5,
                    linear: false,
                },
                SourceSegment {
                    rendered: missing.len() + 1..missing.len() + 2,
                    source: 5..6,
                    linear: true,
                },
            ]
        );
    }

    #[test]
    fn source_alignment_parses_long_text_and_code_without_selection() {
        let source = format!("{}end", "a ".repeat(4_096));
        let mut cx = NodeContext::default();
        let document = parse(&source, &mut cx).unwrap();
        let paragraph = first_paragraph(&document.blocks[0]).unwrap();
        assert_eq!(paragraph.text(), source);
        let segments = &paragraph.children[0].source_segments;
        assert_eq!(segments.len(), 1);
        assert!(segments.capacity() < 64);
        assert_eq!(segments[0].source, 0..source.len());
        assert_eq!(
            selected_rendered_range(&source, source.len() - 3..source.len()),
            Some(source.len() - 3..source.len())
        );

        let body = "x\n".repeat(4_096);
        let source = format!("```\n{body}```");
        let document = parse(&source, &mut cx).unwrap();
        assert!(first_code_block(&document.blocks[0]).is_some());
        assert_eq!(
            selected_code_range(&source, body.len() - 2..body.len() - 1),
            Some(body.len() + 2..body.len() + 3)
        );
    }

    #[test]
    fn source_segments_keep_non_linear_mappings_atomic() {
        let source = r"a\* &amp; b";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let paragraph = first_paragraph(&document.blocks[0]).unwrap();
        let segments = &paragraph.children[0].source_segments;

        assert!(
            segments.len() < paragraph.children[0].text.chars().count(),
            "ordinary characters should be compacted into runs"
        );
        assert!(segments.contains(&SourceSegment {
            rendered: 1..2,
            source: 1..3,
            linear: false,
        }));
        assert!(segments.contains(&SourceSegment {
            rendered: 3..4,
            source: 4..9,
            linear: false,
        }));

        assert_eq!(select_rendered_range(source, 1..2), 1..3);
        assert_eq!(select_rendered_range(source, 3..4), 4..9);
    }

    #[test]
    fn source_segments_keep_an_entity_as_long_as_its_characters_atomic() {
        // `&acE;` decodes to `∾̳`: five bytes each, but not one for one.
        let source = "a &acE; b";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let paragraph = first_paragraph(&document.blocks[0]).unwrap();
        assert_eq!(paragraph.children[0].text.as_ref(), "a ∾̳ b");
        assert_eq!(
            paragraph.children[0].source_segments,
            vec![
                SourceSegment {
                    rendered: 0..2,
                    source: 0..2,
                    linear: true,
                },
                SourceSegment {
                    rendered: 2..7,
                    source: 2..7,
                    linear: false,
                },
                SourceSegment {
                    rendered: 7..9,
                    source: 7..9,
                    linear: true,
                },
            ]
        );
        // Selecting the combining mark alone reports the whole entity.
        assert_eq!(select_rendered_range(source, 5..7), 2..7);
    }

    #[test]
    fn selected_source_range_crosses_style_boundaries() {
        let source = "left **bold** right";
        assert_eq!(select_rendered_range(source, 2..12), 2..16);
    }

    #[test]
    fn selected_source_range_maps_inline_code_in_merged_styled_node() {
        let source = "**left `code` right**";
        assert_eq!(selected_rendered_range(source, 5..9), Some(8..12));
    }

    #[test]
    fn selected_source_range_maps_inline_code_delimiters_and_boundaries() {
        let source = "`code` x";
        assert_eq!(selected_rendered_range(source, 0..4), Some(1..5));
        assert_eq!(selected_rendered_range(source, 5..6), Some(7..8));
        assert_eq!(selected_rendered_range(source, 3..6), Some(4..8));

        let padded = "`` code ` value ``";
        assert_eq!(selected_rendered_range(padded, 0..4), Some(3..7));
        assert_eq!(selected_rendered_range(padded, 5..6), Some(8..9));

        let literal_entity = "`&amp;`";
        assert_eq!(selected_rendered_range(literal_entity, 0..5), Some(1..6));
    }

    #[test]
    fn selected_source_range_keeps_inline_code_escapes_literal() {
        assert_eq!(select_rendered_range("`a\\\\b`", 1..2), 2..3);
        assert_eq!(select_rendered_range("`a\\\\b`", 2..3), 3..4);
        assert_eq!(select_rendered_range(r"`a\*b`", 1..2), 2..3);
        assert_eq!(select_rendered_range(r"`a\*b`", 2..3), 3..4);
        // The same punctuation is still an escape outside code.
        assert_eq!(select_rendered_range(r"a\*b", 1..2), 1..3);
    }

    #[test]
    fn selected_source_range_maps_footnote_reference_syntax() {
        // Renders as `before1 after`: the number stands for all of `[^note]`.
        let source = "before[^note] after\n\n[^note]: body";
        assert_eq!(selected_rendered_range(source, 0..6), Some(0..6));
        assert_eq!(selected_rendered_range(source, 6..7), Some(6..13));
        assert_eq!(selected_rendered_range(source, 7..13), Some(13..19));
        assert_eq!(selected_rendered_range(source, 4..9), Some(4..15));
    }

    #[test]
    fn selected_source_range_maps_mdx_text_expression_body() {
        let source = "before {value + 1} after";
        assert_eq!(selected_mdx_rendered_range(source, 7..16), Some(8..17));
        assert_eq!(selected_mdx_rendered_range(source, 4..19), Some(4..21));
    }

    #[test]
    fn selected_source_range_maps_mdx_flow_expression_body() {
        let source = "{\n  value + 1\n}";
        assert_eq!(selected_mdx_code(source, "value + 1"), Some(4..13));
        assert_eq!(selected_mdx_code(source, "lue +"), Some(6..11));
    }

    #[test]
    fn selected_source_range_maps_math_block_body() {
        let source = "$$\nx + y\n$$";
        assert_eq!(selected_code_range(source, 0..5), Some(3..8));
        assert_eq!(selected_code_range(source, 2..3), Some(5..6));
    }

    #[test]
    fn selected_source_range_rejects_mapped_block_plus_unmappable_entity() {
        let source = "mapped\n\nA &amp; B";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let [BlockNode::Paragraph(mapped), BlockNode::Paragraph(entity)] =
            document.blocks.as_slice()
        else {
            panic!("expected two paragraphs");
        };
        mapped.state.lock().unwrap().selection = Some((0..6).into());

        entity.state.lock().unwrap().selection = Some((2..2).into());
        assert_eq!(document.selected_source_range(), Some(0..6));

        entity.state.lock().unwrap().selection = Some((2..3).into());
        assert_eq!(document.selected_source_range(), Some(0..15));
    }

    #[test]
    fn selected_source_range_maps_fenced_code_body_after_matching_info_string() {
        let source = "```rust\nrust\n```";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::CodeBlock(code) = &document.blocks[0] else {
            panic!("expected code block");
        };
        code.set_selection(0..4);

        assert_eq!(document.selected_source_range(), Some(8..12));
    }

    #[test]
    fn selected_source_range_maps_each_literal_backslash_in_fenced_code() {
        let source = "```\na\\\\b\n```";
        assert_eq!(selected_code_range(source, 1..2), Some(5..6));
        assert_eq!(selected_code_range(source, 2..3), Some(6..7));
        assert_eq!(selected_code_range(source, 1..3), Some(5..7));
        let punctuation = "```\na\\*b\n```";
        assert_eq!(selected_code_range(punctuation, 1..2), Some(5..6));
        assert_eq!(selected_code_range(punctuation, 2..3), Some(6..7));
        assert_eq!(selected_code_range("```\na\\\\b\r\n```", 1..3), Some(5..7));
        let multiline = "```\na\\\\\nb\n```";
        assert_eq!(selected_code_range(multiline, 1..2), Some(5..6));
        assert_eq!(selected_code_range(multiline, 2..3), Some(6..7));
        assert_eq!(selected_code_range(multiline, 3..4), Some(7..8));
        assert_eq!(selected_code_range(multiline, 4..5), Some(8..9));
    }

    #[test]
    fn selected_source_range_excludes_closing_fence_candidate() {
        let source = "````text\n```\n````";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::CodeBlock(code) = &document.blocks[0] else {
            panic!("expected code block");
        };
        code.set_selection(0..3);

        assert_eq!(document.selected_source_range(), Some(9..12));
    }

    #[test]
    fn selected_source_range_maps_indented_code_content() {
        let source = "    rust";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::CodeBlock(code) = &document.blocks[0] else {
            panic!("expected code block");
        };
        code.set_selection(0..4);

        assert_eq!(document.selected_source_range(), Some(4..8));
    }

    #[test]
    fn selected_source_range_maps_multiline_indented_code() {
        let source = "    one\n    two\n    three";
        assert_eq!(selected_code_range(source, 0..3), Some(4..7));
        assert_eq!(selected_code_range(source, 4..7), Some(12..15));
        assert_eq!(selected_code_range(source, 0..13), Some(4..25));
    }

    #[test]
    fn selected_source_range_maps_literal_backslashes_in_indented_code() {
        let source = "    one\n    a\\\\b";
        assert_eq!(selected_code_range(source, 5..6), Some(13..14));
        assert_eq!(selected_code_range(source, 6..7), Some(14..15));
        assert_eq!(selected_code_range(source, 5..7), Some(13..15));
    }

    #[test]
    fn selected_source_range_maps_fenced_code_nested_in_a_list() {
        let source = "- ```rust\n  one\n  two\n  ```";
        assert_eq!(selected_code_range(source, 0..3), Some(12..15));
        assert_eq!(selected_code_range(source, 4..7), Some(18..21));
        assert_eq!(selected_code_range(source, 0..7), Some(12..21));
    }

    #[test]
    fn selected_source_range_maps_literal_backslashes_in_nested_fences() {
        for source in ["- ```\n  a\\\\b\n  ```", "> ```\n> a\\\\b\n> ```"] {
            assert_eq!(selected_code_range(source, 1..2), Some(9..10));
            assert_eq!(selected_code_range(source, 2..3), Some(10..11));
        }
    }

    fn task_markers(block: &BlockNode, markers: &mut Vec<Range<usize>>) {
        match block {
            BlockNode::ListItem {
                children,
                task_marker,
                ..
            } => {
                markers.extend(task_marker.map(|span| span.start..span.end));
                children
                    .iter()
                    .for_each(|child| task_markers(child, markers));
            }
            BlockNode::Root { children, .. }
            | BlockNode::Blockquote { children, .. }
            | BlockNode::List { children, .. } => children
                .iter()
                .for_each(|child| task_markers(child, markers)),
            _ => {}
        }
    }

    #[test]
    fn task_marker_is_the_bracketed_check_wherever_the_item_text_starts() {
        for (source, marker) in [
            // The item text opens with a `[` of its own.
            ("- [ ] [link](https://example.com)", "[ ]"),
            ("> - [x] quoted", "[x]"),
            ("- [X]\n  on the next line", "[X]"),
            (
                "- [a]: https://example.com\n  [ ] after a definition",
                "[ ]",
            ),
        ] {
            let document = parse(source, &mut NodeContext::default()).unwrap();
            let mut markers = Vec::new();
            for block in document.blocks.iter() {
                task_markers(block, &mut markers);
            }
            let start = source.rfind(marker).unwrap();
            assert_eq!(markers, vec![start..start + marker.len()], "{source:?}");
        }
    }

    #[test]
    fn selected_source_range_maps_fenced_code_nested_in_a_blockquote() {
        let source = "> ```\n> one\n> two\n> ```";
        assert_eq!(selected_code_range(source, 0..3), Some(8..11));
        assert_eq!(selected_code_range(source, 4..7), Some(14..17));
        assert_eq!(selected_code_range(source, 0..7), Some(8..17));
    }

    #[test]
    fn selected_source_range_maps_fenced_code_with_blank_lines_and_repeated_text() {
        let source = "```\nsame\n\nsame\n```";
        assert_eq!(selected_code_range(source, 0..4), Some(4..8));
        assert_eq!(selected_code_range(source, 6..10), Some(10..14));
        assert_eq!(selected_code_range(source, 0..10), Some(4..14));
    }

    #[test]
    fn selected_source_range_maps_the_whole_markdown_escape() {
        assert_eq!(selected_rendered_range(r"\*", 0..1), Some(0..2));
    }

    #[test]
    fn selected_source_range_maps_text_after_an_escape_character_for_character() {
        let source = r"\*abc";
        assert_eq!(select_rendered_range(source, 0..1), 0..2);
        assert_eq!(select_rendered_range(source, 2..3), 3..4);
        assert_eq!(select_rendered_range(source, 0..2), 0..3);
        // Only punctuation escapes, so a backslash before a letter is text.
        let source = r"\été";
        assert_eq!(select_rendered_range(source, 0..1), 0..1);
        assert_eq!(select_rendered_range(source, 1..3), 1..3);
    }

    #[test]
    fn selected_source_range_maps_after_an_escaped_backslash() {
        let source = r"a\\b";
        assert_eq!(select_rendered_range(source, 1..2), 1..3);
        assert_eq!(select_rendered_range(source, 2..3), 3..4);
        assert_eq!(select_rendered_range(source, 1..3), 1..4);

        let repeated = r"\\\\b";
        assert_eq!(select_rendered_range(repeated, 2..3), 4..5);
    }

    #[test]
    fn selected_source_range_does_not_borrow_an_escape_from_the_previous_node() {
        let source = r"a\\$x$";
        assert_eq!(select_rendered_range(source, 2..3), 3..4);
        assert_eq!(select_rendered_range(source, 1..3), 1..4);
    }

    #[test]
    fn selected_source_range_does_not_shift_a_hard_break_after_an_escape() {
        let source = "a\\\\  \nb";
        assert_eq!(select_rendered_range(source, 2..3), 3..6);
        assert_eq!(select_rendered_range(source, 1..3), 1..6);
    }

    /// The three shapes of #3710, drawn the way a browser draws
    /// CommonMark's HTML: a run of spaces folds to one, a dropped comment
    /// leaves one, and nothing follows a `<br>` indented by the space its
    /// line ending became.
    #[test]
    fn white_space_folds_like_html() {
        let mut cx = NodeContext::default();
        let document = parse(
            "two  spaces\n\nText <!-- note --> after.\n\nline one<br>\nline two",
            &mut cx,
        )
        .unwrap();
        let paragraphs: Vec<String> = document
            .blocks
            .iter()
            .filter_map(|block| match block {
                BlockNode::Paragraph(paragraph) => Some(
                    paragraph
                        .children
                        .iter()
                        .map(|node| node.text.as_ref())
                        .collect(),
                ),
                _ => None,
            })
            .collect();
        assert_eq!(
            paragraphs,
            ["two spaces", "Text after.", "line one\nline two"]
        );
    }

    /// A line break inside an inline element folds the white space after
    /// it like any other line start: the marks the break carries change
    /// nothing, and the run after it is trimmed the same way.
    #[test]
    fn white_space_folds_after_a_marked_break() {
        for (source, expected) in [
            ("**line one<br>\nline two**", "line one\nline two"),
            ("<u>line one<br></u>\nline two", "line one\nline two"),
            ("<b>a<br></b>\nb", "a\nb"),
            ("**a<br>\n   b**", "a\nb"),
            ("a<br><br>b", "a\n\nb"),
        ] {
            let mut cx = NodeContext::default();
            let document = parse(source, &mut cx).unwrap();
            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected paragraph, source {source:?}");
            };
            let text: String = paragraph
                .children
                .iter()
                .map(|node| node.text.as_ref())
                .collect();
            assert_eq!(text, expected, "source {source:?}");
        }
    }

    /// A code span keeps its white space, so a fold that starts when the run
    /// before the span ends with a space must not reach into the span
    /// (follow-up to #3710, from the review of #3949).
    #[test]
    fn white_space_folds_do_not_reach_into_a_code_span() {
        for (source, expected) in [
            ("x `  y`", "x   y"),
            ("`  y` x", "  y x"),
            ("x *`  y`*", "x   y"),
        ] {
            let mut cx = NodeContext::default();
            let document = parse(source, &mut cx).unwrap();
            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected paragraph");
            };
            let text: String = paragraph
                .children
                .iter()
                .map(|node| node.text.as_ref())
                .collect();
            assert_eq!(text, expected, "source {source:?}");
        }
    }

    #[test]
    fn selected_source_range_survives_a_folded_space_run() {
        let source = "two  spaces";
        // Rendered "two spaces" is ten bytes: the second source space folds
        // away, so the drawn space maps to the first source space, and the
        // run after it maps to the run after it.
        assert_eq!(select_rendered_range(source, 0..4), 0..4);
        assert_eq!(select_rendered_range(source, 3..4), 3..4);
        assert_eq!(select_rendered_range(source, 4..5), 5..6);
        assert_eq!(select_rendered_range(source, 4..10), 5..11);
    }

    #[test]
    fn selected_source_range_survives_a_dropped_comment() {
        let source = "Text <!-- note --> after.";
        // Rendered "Text after.": the comment drops out and the space after
        // it folds, so "after." maps past the whole comment.
        assert_eq!(select_rendered_range(source, 0..4), 0..4);
        assert_eq!(select_rendered_range(source, 5..11), 19..25);
    }

    #[test]
    fn selected_source_range_drops_the_space_after_a_break() {
        let source = "line one<br>\nline two";
        // Rendered "line one\nline two" is seventeen bytes: "line two"
        // starts at ten, flush against the break.
        assert_eq!(selected_rendered_range(source, 9..17), Some(13..21));
        assert_eq!(selected_rendered_range(source, 10..17), Some(14..21));
    }

    #[test]
    fn selected_source_range_includes_a_trailing_inline_image() {
        let source = "before ![alt](image.png)";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let image = paragraph
            .children
            .iter()
            .find(|child| child.image.is_some())
            .expect("expected image");
        let mut state = image.state.lock().unwrap();
        state.set_text("before ".into());
        state.selection = Some((0..7).into());
        drop(state);

        assert_eq!(document.selected_source_range(), Some(0..source.len()));
    }

    #[test]
    fn selected_source_range_includes_a_leading_inline_image() {
        let source = "![alt](image.png) after";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let mut state = paragraph.state.lock().unwrap();
        state.set_text(" after".into());
        state.selection = Some((0..6).into());
        drop(state);

        assert_eq!(document.selected_source_range(), Some(0..source.len()));
    }

    #[test]
    fn selected_source_range_includes_an_enclosed_inline_image() {
        let source = "before ![alt](image.png) after";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let image = paragraph
            .children
            .iter()
            .find(|child| child.image.is_some())
            .expect("expected image");
        let mut before = image.state.lock().unwrap();
        before.set_text("before ".into());
        before.selection = Some((0..7).into());
        drop(before);
        let mut after = paragraph.state.lock().unwrap();
        after.set_text(" after".into());
        after.selection = Some((0..6).into());
        drop(after);

        assert_eq!(document.selected_source_range(), Some(0..source.len()));
    }

    #[test]
    fn selected_source_range_excludes_an_unreached_inline_image() {
        let source = "before ![alt](image.png) after";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let image = paragraph
            .children
            .iter()
            .find(|child| child.image.is_some())
            .expect("expected image");
        let mut before = image.state.lock().unwrap();
        before.set_text("before ".into());
        before.selection = Some((0..3).into());
        drop(before);

        assert_eq!(document.selected_source_range(), Some(0..3));

        image.state.lock().unwrap().selection = None;
        let after_start = source.find("after").unwrap();
        let mut after = paragraph.state.lock().unwrap();
        after.set_text(" after".into());
        after.selection = Some((2..6).into());
        drop(after);

        assert_eq!(
            document.selected_source_range(),
            Some(after_start + 1..source.len())
        );
    }

    #[test]
    fn selected_source_range_includes_consecutive_inline_images() {
        let source = "![first](one.png)![second](two.png) after";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let mut state = paragraph.state.lock().unwrap();
        state.set_text(" after".into());
        state.selection = Some((0..6).into());
        drop(state);

        assert_eq!(document.selected_source_range(), Some(0..source.len()));
    }

    #[test]
    fn selected_source_range_maps_decoded_entity_to_its_source_syntax() {
        let source = "A &amp; B";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        assert_eq!(paragraph.text(), "A & B");

        assert_eq!(selected_rendered_range(source, 2..3), Some(2..7));
    }

    #[test]
    fn selected_source_range_maps_around_named_and_numeric_entities() {
        let source = "Copyright &copy; &#x1F600; &#169; 2024";
        assert_eq!(selected_rendered_range(source, 0..9), Some(0..9));
        assert_eq!(selected_rendered_range(source, 10..12), Some(10..16));
        assert_eq!(selected_rendered_range(source, 13..17), Some(17..26));
        assert_eq!(selected_rendered_range(source, 18..20), Some(27..33));
        assert_eq!(selected_rendered_range(source, 21..25), Some(34..38));
        assert_eq!(selected_rendered_range(source, 8..22), Some(8..35));
    }

    #[test]
    fn selected_source_range_maps_soft_breaks_with_source_prefixes() {
        assert_eq!(selected_rendered_range("a\n   b", 0..1), Some(0..1));
        assert_eq!(selected_rendered_range("a\n   b", 2..3), Some(5..6));
        assert_eq!(selected_rendered_range("a\n   b", 0..3), Some(0..6));

        assert_eq!(selected_rendered_range("> a\n> b", 0..1), Some(2..3));
        assert_eq!(selected_rendered_range("> a\n> b", 2..3), Some(6..7));
        assert_eq!(selected_rendered_range("> a\n> b", 0..3), Some(2..7));

        assert_eq!(selected_rendered_range("- a\n  b", 0..1), Some(2..3));
        assert_eq!(selected_rendered_range("- a\n  b", 2..3), Some(6..7));
        assert_eq!(selected_rendered_range("- a\n  b", 0..3), Some(2..7));
    }

    #[test]
    fn selected_source_range_maps_soft_breaks_with_trailing_spaces_and_crlf() {
        assert_eq!(selected_rendered_range("a \nb", 0..1), Some(0..1));
        assert_eq!(selected_rendered_range("a \nb", 1..2), Some(2..3));
        assert_eq!(selected_rendered_range("a \nb", 2..3), Some(3..4));
        assert_eq!(selected_rendered_range("a \nb", 0..3), Some(0..4));

        assert_eq!(selected_rendered_range("a \r\nb", 1..2), Some(2..4));
        assert_eq!(selected_rendered_range("a \r\nb", 2..3), Some(4..5));

        assert_eq!(selected_rendered_range("a\r\nb", 0..1), Some(0..1));
        assert_eq!(selected_rendered_range("a\r\nb", 2..3), Some(3..4));
        assert_eq!(selected_rendered_range("a\r\nb", 0..3), Some(0..4));
    }

    #[test]
    fn test_nested_emphasis_merges_text_marks() {
        let mut cx = NodeContext::default();
        let document = parse("This has **_bold and italic_** text.", &mut cx).unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        let bold_italic = paragraph
            .children
            .iter()
            .find(|child| child.text.as_ref() == "bold and italic")
            .expect("expected emphasized text");

        assert!(
            bold_italic
                .marks
                .iter()
                .any(|(_, mark)| mark.bold && mark.italic),
            "nested emphasis should produce a bold and italic mark"
        );
    }

    #[test]
    fn test_reference_images() {
        for (reference, alt) in [
            ("![Alt &amp; text][PiCtUrE]", "Alt & text"),
            ("![picture][]", "picture"),
            ("![picture]", "picture"),
        ] {
            for destination in [
                "https://example.com/image.png",
                "./image.png",
                "file:///image.png",
                "data:image/png;base64,iVBORw0KGgo=",
            ] {
                let source =
                    format!("Before {reference} after.\n\n[picture]: {destination} \"Title\"\n");
                let mut cx = NodeContext {
                    offset: 17,
                    ..Default::default()
                };
                let document = parse(&source, &mut cx).unwrap();
                let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
                assert_eq!(paragraph.children.len(), 3, "{source}");
                assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
                assert_eq!(paragraph.children[2].text.as_ref(), " after.");
                let image = paragraph.children[1].as_image().expect("reference image");
                assert_eq!(image.url.as_ref(), destination);
                assert_eq!(image.alt.as_deref(), Some(alt));
                assert_eq!(image.title.as_deref(), Some("Title"));
                assert_eq!(
                    image.span,
                    Some(Span {
                        start: 24,
                        end: 24 + reference.len()
                    })
                );
                assert_eq!(image.width, None);
                assert_eq!(image.height, None);
                match image.source() {
                    gpui::ImageSource::Image(_) => assert!(destination.starts_with("data:")),
                    gpui::ImageSource::Resource(gpui::Resource::Uri(uri)) => {
                        assert!(!destination.starts_with("data:"));
                        assert_eq!(uri.as_ref(), destination);
                    }
                    _ => panic!("unexpected image source"),
                }
            }
        }
    }

    #[test]
    fn test_reference_image_definition_lookup() {
        let source = "![alt][Some   LABEL]\n\n> [some label]: first.png\n\n[some label]: second.png \"Ignored\"\n";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
        let image = paragraph.children[0].as_image().expect("reference image");
        assert_eq!(image.url.as_ref(), "first.png");
        assert_eq!(image.title, None);
        assert_eq!(image.alt.as_deref(), Some("alt"));

        let source = "[picture]: image.png\n\n[![alt][picture]](https://example.com)";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
        let image = paragraph.children[0]
            .as_image()
            .expect("linked reference image");
        assert_eq!(image.url.as_ref(), "image.png");
        assert_eq!(
            image.link.as_ref().unwrap().url.as_ref(),
            "https://example.com"
        );

        let source = "![missing][unknown] ![collapsed][] ![shortcut]";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
        assert_eq!(paragraph.text(), source);
        assert!(
            paragraph
                .children
                .iter()
                .all(|child| child.as_image().is_none())
        );
    }

    #[test]
    fn test_inline_html_image_stays_in_markdown_paragraph() {
        let mut cx = NodeContext::default();
        let document = parse(
            r#"Before <img src="https://example.com/avatar.png" alt="Avatar" width="32" height="32" /> after."#,
            &mut cx,
        )
        .unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        assert_eq!(paragraph.children.len(), 3);
        assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
        assert_eq!(paragraph.children[2].text.as_ref(), " after.");

        let image = paragraph.children[1]
            .image
            .as_ref()
            .expect("expected inline html image");
        assert_eq!(image.url.as_ref(), "https://example.com/avatar.png");
        assert_eq!(image.width, Some(gpui::px(32.).into()));
        assert_eq!(image.height, Some(gpui::px(32.).into()));
    }

    #[test]
    fn test_inline_html_image_without_size_stays_in_markdown_paragraph() {
        let mut cx = NodeContext::default();
        let document = parse(
            r#"Before <img src="https://avatars.githubusercontent.com/u/5518"> after."#,
            &mut cx,
        )
        .unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        assert_eq!(paragraph.children.len(), 3);
        assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
        assert_eq!(paragraph.children[2].text.as_ref(), " after.");

        let image = paragraph.children[1]
            .image
            .as_ref()
            .expect("expected inline html image");
        assert_eq!(
            image.url.as_ref(),
            "https://avatars.githubusercontent.com/u/5518"
        );
        assert_eq!(image.width, None);
        assert_eq!(image.height, None);
    }

    /// A CommonMark soft break — a bare line ending inside a paragraph —
    /// reflows to a space, so prose hard-wrapped in the source fills the
    /// available width instead of keeping the source's line structure.
    ///
    /// Every line ending CommonMark recognises has to collapse, not just LF:
    /// mdast passes the source's bytes through, so a CRLF document would
    /// otherwise strand its carriage return in the middle of the line.
    #[test]
    fn test_soft_break_reflows_to_space() {
        for source in [
            "this sentence\ncontinues as a soft wrap",
            "this sentence\r\ncontinues as a soft wrap",
            "this sentence\rcontinues as a soft wrap",
        ] {
            let mut cx = NodeContext::default();
            let document = parse(source, &mut cx).unwrap();

            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected paragraph");
            };

            assert_eq!(paragraph.children.len(), 1, "source: {source:?}");
            assert_eq!(
                paragraph.children[0].text.as_ref(),
                "this sentence continues as a soft wrap",
                "source: {source:?}"
            );
            assert_eq!(paragraph.children[0].soft_break_ranges(), &[13..14]);
        }
    }

    #[test]
    fn editor_host_can_distinguish_soft_breaks_from_typed_spaces() {
        let mut cx = NodeContext::default();
        let document = parse("# T\n\nLine four.\nLine five.\n", &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[1] else {
            panic!("expected paragraph");
        };
        let run = &paragraph.children()[0];

        assert_eq!(run.text(), "Line four. Line five.");
        assert_eq!(run.soft_break_ranges(), &[10..11]);
    }

    #[test]
    fn soft_break_ranges_follow_marked_runs_and_cjk_joins() {
        let mut cx = NodeContext::default();
        let document = parse("**前*中文\n日文* tail\nend**", &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let run = &paragraph.children()[0];

        assert_eq!(run.text(), "前中文日文 tail end");
        assert_eq!(run.soft_break_ranges(), &[9..9, 20..21]);
    }

    /// The two breaks stay distinguishable in one paragraph: the soft one
    /// reflows into the run, the hard one keeps its own newline node.
    ///
    /// This is the invariant the soft-break collapse rests on — a hard break
    /// arrives as `Node::Break` and never as a newline inside `Node::Text`.
    #[test]
    fn test_soft_break_reflows_while_hard_break_survives() {
        let mut cx = NodeContext::default();
        let document = parse("a\nb  \nc", &mut cx).unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        let texts: Vec<_> = paragraph
            .children
            .iter()
            .map(|child| child.text.as_ref())
            .collect();
        assert_eq!(texts, ["a b", "\n", "c"]);
        assert_eq!(paragraph.children()[0].soft_break_ranges(), &[1..2]);
        assert!(paragraph.children()[1].soft_break_ranges().is_empty());
    }

    /// A soft break between two characters of a script written without
    /// spaces joins the lines directly; a space would split a word. Between
    /// anything else, Hangul included, it still reflows to a space.
    #[test]
    fn soft_break_between_cjk_characters_joins_without_a_space() {
        for (source, expected) in [
            ("第一行\n第二行", "第一行第二行"),
            ("第一行\r\n第二行", "第一行第二行"),
            ("第一行\r第二行", "第一行第二行"),
            ("第一行 \n  第二行", "第一行第二行"),
            ("日本語の\nテキスト", "日本語のテキスト"),
            ("句子结束。\n下一句", "句子结束。下一句"),
            ("（括号）\n继续", "（括号）继续"),
            ("ｶﾀｶﾅ\nｶﾀｶﾅ", "ｶﾀｶﾅｶﾀｶﾅ"),
            ("中文\nEnglish", "中文 English"),
            ("English\n中文", "English 中文"),
            ("中文,\n中文", "中文, 中文"),
            ("한국어\n문장", "한국어 문장"),
            ("one\ntwo", "one two"),
        ] {
            let mut cx = NodeContext::default();
            let document = parse(source, &mut cx).unwrap();

            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected paragraph");
            };

            assert_eq!(paragraph.children.len(), 1, "source: {source:?}");
            assert_eq!(
                paragraph.children[0].text.as_ref(),
                expected,
                "source: {source:?}"
            );
        }
    }

    /// The line ending dropped between CJK characters leaves no rendered
    /// character, and the characters after it still map to their source.
    #[test]
    fn selected_source_range_maps_cjk_joined_across_a_soft_break() {
        let source = "第一\n第二";
        let first = "第一".len();
        assert_eq!(selected_rendered_range(source, 0..first), Some(0..first));
        assert_eq!(
            selected_rendered_range(source, first..source.len() - 1),
            Some(first + 1..source.len())
        );
        assert_eq!(
            selected_rendered_range(source, 0..source.len() - 1),
            Some(0..source.len())
        );
    }

    /// A CommonMark hard break — two trailing spaces or a trailing backslash —
    /// renders as a newline, instead of joining the two lines.
    #[test]
    fn test_hard_break_renders_newline() {
        for source in [
            "Owner: Jane  \nPersona: assistant",
            "Owner: Jane\\\nPersona: assistant",
        ] {
            let mut cx = NodeContext::default();
            let document = parse(source, &mut cx).unwrap();

            let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
                panic!("expected paragraph");
            };

            assert_eq!(paragraph.children.len(), 3, "source: {source:?}");
            assert_eq!(paragraph.children[0].text.as_ref(), "Owner: Jane");
            assert_eq!(paragraph.children[1].text.as_ref(), "\n");
            assert_eq!(paragraph.children[2].text.as_ref(), "Persona: assistant");
        }
    }

    #[test]
    fn yaml_frontmatter_is_disabled_by_default() {
        let source = "---\nSome text\n---";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();

        assert!(matches!(
            document.blocks[0],
            BlockNode::HorizontalRule { .. }
        ));
        let BlockNode::Heading {
            level, children, ..
        } = &document.blocks[1]
        else {
            panic!("expected setext heading");
        };
        assert_eq!(*level, 2);
        assert_eq!(children.text(), "Some text");
    }

    #[test]
    fn non_mapping_yaml_frontmatter_falls_back_to_code_block() {
        let extensions = MarkdownExtensions::default().frontmatter();
        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..NodeContext::default()
        };
        let document = parse("---\n- name: example\n---", &mut cx).unwrap();

        let BlockNode::CodeBlock(code_block) = &document.blocks[0] else {
            panic!("expected YAML code block fallback");
        };
        assert_eq!(code_block.lang().as_deref(), Some("yml"));
        assert_eq!(code_block.code().as_ref(), "- name: example");
    }

    #[test]
    fn fenced_yaml_remains_a_code_block() {
        let mut cx = NodeContext::default();
        let document = parse("```yaml\nname: example\n```", &mut cx).unwrap();

        let BlockNode::CodeBlock(code_block) = &document.blocks[0] else {
            panic!("expected fenced YAML code block");
        };
        assert_eq!(code_block.lang().as_deref(), Some("yaml"));
        assert_eq!(code_block.code().as_ref(), "name: example");
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Ticker {
        symbol: String,
    }

    fn parse_ticker_block(node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Paragraph(paragraph) = node else {
            return None;
        };
        let [Node::Text(text)] = paragraph.children.as_slice() else {
            return None;
        };
        let symbol = text.value.strip_prefix('$')?.to_string();
        let node_text = format!("${symbol}");

        Some(
            MarkdownNode::new("ticker", Ticker { symbol })
                .text(node_text)
                .markdown(cx.node_source(node).unwrap_or_default()),
        )
    }

    #[test]
    fn custom_block_parser_converts_ticker_syntax_to_custom_node() {
        let extensions = MarkdownExtensions::default().block_parser(parse_ticker_block);

        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..NodeContext::default()
        };
        let document = parse("$TSLA.US", &mut cx).unwrap();

        let BlockNode::Custom { node, .. } = &document.blocks[0] else {
            panic!("expected custom markdown node");
        };
        assert_eq!(node.name(), "ticker");
        assert_eq!(node.as_text(), "$TSLA.US");
        assert_eq!(node.as_markdown(), "$TSLA.US");
        assert_eq!(
            node.data::<Ticker>(),
            Some(&Ticker {
                symbol: "TSLA.US".to_string()
            })
        );
        assert_eq!(document.text(), "$TSLA.US\n");
        assert_eq!(document.to_markdown(), "$TSLA.US");
    }

    struct TickerPlugin {
        name: &'static str,
    }

    #[test]
    fn inline_math_is_enabled_by_default_and_respects_code_and_escapes() {
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("formula").parse_with(|node, _| {
                let Node::InlineMath(math) = node else {
                    return None;
                };
                assert_eq!(math.value, "x");
                Some(MarkdownNode::new("formula", ()).text("formula"))
            }),
        );
        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..Default::default()
        };
        let document = parse(r"$x$ `$code$` \$escaped\$", &mut cx).unwrap();
        assert_eq!(document.text(), "formula $code$ $escaped$\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        assert_eq!(
            paragraph
                .children
                .iter()
                .filter(|node| node.custom.is_some())
                .count(),
            1
        );
    }

    #[test]
    fn inline_extensions_preserve_nodes_inside_marks_and_global_source_ranges() {
        let source = "中文 **before $x^2$ after** and `$ignored$`";
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, cx| {
                let Node::InlineMath(math) = node else {
                    return None;
                };
                assert_eq!(cx.node_source(node), Some("$x^2$"));
                Some(MarkdownNode::new("formula", math.value.clone()).text("x²"))
            }),
        );
        let mut cx = NodeContext {
            offset: 50,
            markdown_extensions: extensions.into(),
            ..Default::default()
        };
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        let objects: Vec<_> = paragraph
            .children
            .iter()
            .filter_map(|node| node.custom.as_ref())
            .collect();
        assert_eq!(objects.len(), 1);
        let object = objects[0];
        let start = source.find("$x^2$").unwrap() + 50;
        assert_eq!(object.source_range(), Some(start..start + 5));
        assert_eq!(object.as_text(), "x²");
        assert_eq!(object.as_markdown(), "$x^2$");
        assert_eq!(object.accessibility_name(), "x²");
        assert_eq!(document.text(), "中文 before x² after and $ignored$\n");
        assert!(document.to_markdown().contains("**before $x^2$ after**"));
    }

    #[test]
    fn block_math_parses_as_a_block_and_falls_back_to_a_code_block() {
        // `$$` is a block fence. With only the inline construct enabled it was
        // swallowed as one long inline formula, so a block plugin matching
        // `Node::Math` never fired.
        let source = "$$\n\\sum_{i=1}^{n} i\n$$";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::CodeBlock(code) = &document.blocks[0] else {
            panic!("expected a code block fallback")
        };
        assert_eq!(code.code(), "\\sum_{i=1}^{n} i");
        assert!(document.to_markdown().contains("\\sum_{i=1}^{n} i"));
    }

    fn bold_runs(paragraph: &Paragraph) -> Vec<String> {
        paragraph
            .children
            .iter()
            .flat_map(|node| {
                node.marks
                    .iter()
                    .filter(|(_, mark)| mark.bold)
                    .map(|(range, _)| node.text[range.clone()].to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn unclaimed_inline_math_parses_its_span_as_prose() {
        // Two dollar amounts pair up into an unclaimed math span. What lies
        // between them is ordinary prose: inline HTML there must still pair
        // with the tags outside the span, and emphasis inside it must render.
        let source =
            "EPS of <strong>$1.56</strong> beat the <strong>$1.50</strong> consensus, *up $2*";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(
            document.text(),
            "EPS of $1.56 beat the $1.50 consensus, up $2\n"
        );
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        assert_eq!(bold_runs(paragraph), ["$1.56", "$1.50"]);
        assert!(paragraph.children.iter().any(|node| {
            node.marks
                .iter()
                .any(|(range, mark)| mark.italic && node.text[range.clone()] == *"up $2")
        }));
        assert!(document.to_markdown().contains("$1.56"));
    }

    #[test]
    fn claimed_inline_math_survives_prose_flattening() {
        let extensions = MarkdownExtensions::default().plugin(
            crate::text::markdown_ext::TestInlinePlugin::new("formula").parse_with(|node, _| {
                let Node::InlineMath(math) = node else {
                    return None;
                };
                Some(MarkdownNode::new("formula", ()).text(format!("[{}]", math.value)))
            }),
        );
        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..Default::default()
        };
        let document = parse("area $x^2$ costs $5 and $10", &mut cx).unwrap();
        assert_eq!(document.text(), "area [x^2] costs [5 and ]10\n");
    }

    #[test]
    fn raw_html_off_keeps_html_as_text() {
        let source = "a <b>bold</b> <img src=\"https://example.com/x.png\"> <https://example.com>\n\n<div>block</div>";

        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        assert_eq!(bold_runs(paragraph), ["bold"]);

        let mut cx = NodeContext {
            markdown_extensions: Arc::new(MarkdownExtensions::default().raw_html(false)),
            ..Default::default()
        };
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let text = paragraph.text();
        assert!(
            text.starts_with(r#"a <b>bold</b> <img src="https://example.com/x.png"> "#),
            "{text}"
        );
        assert!(bold_runs(paragraph).is_empty());
        assert!(paragraph.children.iter().all(|child| child.image.is_none()));
        assert!(
            paragraph
                .children
                .iter()
                .any(|child| child.marks.iter().any(|(_, mark)| mark.link.is_some())),
            "an autolink is not HTML and stays a link"
        );
        let BlockNode::Paragraph(block) = &document.blocks[1] else {
            panic!("expected the HTML block as a paragraph");
        };
        assert_eq!(block.text(), "<div>block</div>");
    }

    #[test]
    fn inline_html_formatting_tags_pair_across_siblings() {
        let source = "a <strong>b *c* <em>d</em></strong> e <b>f</b> <i>g</i> <del>h</del> <br> <strong>unclosed";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        // The space between the break and the next run is at a line start, so
        // it folds away (#3710).
        assert_eq!(document.text(), "a b c d e f g h \nunclosed\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        assert_eq!(bold_runs(paragraph), ["b c d", "f"]);
        let marked = |predicate: fn(&TextMark) -> bool| -> Vec<String> {
            paragraph
                .children
                .iter()
                .flat_map(|node| {
                    node.marks
                        .iter()
                        .filter(|(_, mark)| predicate(mark))
                        .map(|(range, _)| node.text[range.clone()].to_string())
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        assert_eq!(marked(|mark| mark.italic), ["c", "d", "g"]);
        assert_eq!(marked(|mark| mark.strikethrough), ["h"]);
    }

    fn highlight_runs(paragraph: &Paragraph) -> Vec<(String, gpui::Hsla)> {
        paragraph
            .children
            .iter()
            .flat_map(|node| {
                node.marks
                    .iter()
                    .filter_map(|(range, mark)| {
                        mark.highlight
                            .map(|color| (node.text[range.clone()].to_string(), color))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Inline `<mark>` is paired like `<strong>` and keeps the same color
    /// rules as the block HTML path: default yellow, `color`, then
    /// `style="background-color"`.
    #[test]
    fn inline_html_mark_applies_highlight_colors() {
        let source = concat!(
            r#"Plain <mark>highlighted</mark> text and "#,
            r##"<mark data_id="1" color="#ff000059">red</mark> and "##,
            r#"<mark style="background-color: #336699">hex</mark>."#
        );
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(document.text(), "Plain highlighted text and red and hex.\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        assert_eq!(
            highlight_runs(paragraph),
            [
                ("highlighted".into(), gpui::rgb(0xfef08a).into()),
                (
                    "red".into(),
                    gpui::Rgba::try_from("#ff000059").unwrap().into()
                ),
                (
                    "hex".into(),
                    gpui::Rgba::try_from("#336699").unwrap().into()
                ),
            ]
        );
    }

    /// `<q>` is drawn in quotation marks, single ones when nested, in a
    /// Markdown paragraph and in an HTML block alike (#4425).
    #[test]
    fn q_is_drawn_in_quotation_marks() {
        let source = concat!(
            "A <q>quotation</q> in a line, and one <q>with a <q>quotation</q> in it</q>, ",
            "<strong><q>bold</q></strong>.\n\n",
            "<p>A <q>quotation</q> and <q>a <q>nested</q> one</q>.</p>\n"
        );
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(
            document.text(),
            "A \u{201C}quotation\u{201D} in a line, and one \u{201C}with a \u{2018}quotation\u{2019} in it\u{201D}, \u{201C}bold\u{201D}.\n\
             A \u{201C}quotation\u{201D} and \u{201C}a \u{2018}nested\u{2019} one\u{201D}.\n\n"
        );
    }

    /// Inline `<code>`, `<kbd>`, `<a href>`, `<ins>` and `<var>` get the same
    /// marks as their Markdown equivalents instead of staying plain text.
    #[test]
    fn inline_html_code_link_and_underline_tags_are_marked() {
        let source = concat!(
            "<kbd>K</kbd> <code>C</code> <samp>S</samp> <tt>T</tt> ",
            r#"<a href="https://example.com" title="E">L</a> <a>N</a> "#,
            "<ins>I</ins> <var>V</var>"
        );
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(document.text(), "K C S T L N I V\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        let marked = |pick: fn(&TextMark) -> bool| {
            paragraph
                .children
                .iter()
                .flat_map(|node| {
                    node.marks
                        .iter()
                        .filter(|(_, mark)| pick(mark))
                        .map(|(range, _)| node.text[range.clone()].to_string())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(marked(|mark| mark.code), ["K", "C", "S", "T"]);
        assert_eq!(marked(|mark| mark.link.is_some()), ["L"]);
        assert_eq!(marked(|mark| mark.underline), ["I"]);
        assert_eq!(marked(|mark| mark.italic), ["V"]);
    }

    fn script_runs(paragraph: &Paragraph, script: TextScript) -> Vec<String> {
        paragraph
            .children
            .iter()
            .flat_map(|node| {
                node.marks
                    .iter()
                    .filter(|(_, mark)| mark.script == Some(script))
                    .map(|(range, _)| node.text[range.clone()].to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn markdown_inline_superscript_marks_the_digit() {
        let source = "mc<sup>2</sup>";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(document.text(), "mc2\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Super), ["2"]);
    }

    #[test]
    fn markdown_inline_subscript_marks_the_digit() {
        let source = "H<sub>2</sub>O";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(document.text(), "H2O\n");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Sub), ["2"]);
    }

    #[test]
    fn markdown_nested_subscript_wins_over_superscript() {
        let source = "<sup><sub>x</sub></sup>";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Sub), ["x"]);
        assert!(script_runs(paragraph, TextScript::Super).is_empty());
    }

    #[test]
    fn markdown_inline_superscript_inside_bold_stays_bold() {
        let source = "**x<sup>2</sup>**";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        let node = &paragraph.children[0];
        let bold_at = |ch| {
            let ix = node.text.find(ch).expect(ch);
            node.marks
                .iter()
                .any(|(range, mark)| mark.bold && range.contains(&ix))
        };
        assert!(bold_at("x") && bold_at("2"), "superscript digit stays bold");
        assert_eq!(script_runs(paragraph, TextScript::Super), ["2"]);
    }

    /// Each linked run of `paragraph` and the URL it links to.
    fn links(paragraph: &Paragraph) -> Vec<(String, String)> {
        paragraph
            .children
            .iter()
            .flat_map(|node| {
                node.marks
                    .iter()
                    .filter_map(|(range, mark)| {
                        let link = mark.link.as_ref()?;
                        Some((node.text[range.clone()].to_string(), link.url.to_string()))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The blocks of each footnote, when `block` is the footnote list.
    fn footnote_items(block: &BlockNode) -> Vec<&[BlockNode]> {
        let BlockNode::List {
            children,
            ordered: true,
            start: Some(1),
            span: None,
        } = block
        else {
            panic!("expected the footnote list, got {block:#?}");
        };
        children
            .iter()
            .map(|item| match item {
                BlockNode::ListItem { children, .. } => children.as_slice(),
                _ => panic!("expected a list item, got {item:#?}"),
            })
            .collect()
    }

    #[test]
    fn footnotes_are_numbered_by_first_reference_and_listed_at_the_end() {
        let source = "A sentence with a footnote[^note], another one[^2], and the first again[^note].\n\n\
                      [^note]: The first footnote.\n\
                      [^2]: The second footnote.\n\n\
                      The text goes on after the definitions.";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        assert_eq!(
            document.text(),
            "A sentence with a footnote1, another one2, and the first again1.\n\
             The text goes on after the definitions.\n\
             The first footnote. ↩ ↩2\n\
             The second footnote. ↩\n"
        );
        let [BlockNode::Paragraph(body), BlockNode::Paragraph(_), list] =
            document.blocks.as_slice()
        else {
            panic!("expected two paragraphs and the footnotes");
        };
        assert_eq!(
            links(body),
            [("1", "#fn-1"), ("2", "#fn-2"), ("1", "#fn-1")].map(|(a, b)| (a.into(), b.into()))
        );
        assert_eq!(script_runs(body, TextScript::Super), ["1", "2", "1"]);

        let [
            [BlockNode::Paragraph(first)],
            [BlockNode::Paragraph(second)],
        ] = footnote_items(list).as_slice()
        else {
            panic!("expected two footnotes of a paragraph each");
        };
        assert_eq!(
            links(first),
            [("↩", "#fnref-1"), ("↩", "#fnref-1-2"), ("2", "#fnref-1-2")]
                .map(|(a, b)| (a.into(), b.into()))
        );
        assert_eq!(script_runs(first, TextScript::Super), ["2"]);
        assert_eq!(links(second), [("↩".into(), "#fnref-2".into())]);
    }

    #[test]
    fn footnotes_never_referenced_are_left_out_and_undefined_references_kept() {
        let source = "Defined[^a] and undefined[^x].\n\n[^a]: Used.\n\n[^b]: Never referenced.";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        assert_eq!(document.text(), "Defined1 and undefined[^x].\nUsed. ↩\n");
        assert_eq!(footnote_items(&document.blocks[1]).len(), 1);
    }

    #[test]
    fn a_footnote_referenced_only_from_another_is_numbered_after_it() {
        let source = "First[^a], then[^b].\n\n[^b]: B cites[^c].\n\n[^a]: A.\n\n[^c]: C.";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        assert_eq!(document.text(), "First1, then2.\nA. ↩\nB cites3. ↩\nC. ↩\n");
    }

    #[test]
    fn a_later_footnote_referring_back_adds_a_back_link_to_an_earlier_one() {
        let source = "Text[^a] and[^b].\n\n[^a]: A.\n\n[^b]: B, see[^a].";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        assert_eq!(document.text(), "Text1 and2.\nA. ↩ ↩2\nB, see1. ↩\n");
    }

    #[test]
    fn footnotes_defined_inside_a_container_are_gathered_too() {
        let source =
            "Quoted[^q] and listed[^l].\n\n> [^q]: In a quote.\n\n- item\n\n  [^l]: In a list.";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let items = footnote_items(document.blocks.last().unwrap());
        assert_eq!(items.len(), 2);
        assert_eq!(
            document.text(),
            "Quoted1 and listed2.\nitem\nIn a quote. ↩\nIn a list. ↩\n"
        );
    }

    #[test]
    fn back_links_of_a_footnote_ending_in_a_code_block_take_a_paragraph_of_their_own() {
        let source = "Run it[^run].\n\n[^run]: Like this:\n\n    ```\n    cargo run\n    ```";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let [
            [
                BlockNode::Paragraph(_),
                BlockNode::CodeBlock(_),
                BlockNode::Paragraph(back),
            ],
        ] = footnote_items(&document.blocks[1]).as_slice()
        else {
            panic!("expected the text, the code and the back link");
        };
        assert_eq!(back.text(), "↩");
        assert_eq!(links(back), [("↩".into(), "#fnref-1".into())]);
    }

    #[test]
    fn footnote_links_name_where_their_targets_were_written() {
        let source = "One[^n] two[^n].\n\n[^n]: Note.";
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let target = |url| document.footnote_target(url);
        assert_eq!(target("#fn-1"), Some(18..29));
        assert_eq!(&source[18..29], "[^n]: Note.");
        assert_eq!(target("#fnref-1"), Some(3..7));
        assert_eq!(target("#fnref-1-2"), Some(11..15));
        assert_eq!(target("#fn-2"), None);
        assert_eq!(target("fn-1"), None);
        assert!(document.parses_whole());

        let plain = parse("No footnotes[^here].", &mut NodeContext::default()).unwrap();
        assert!(!plain.parses_whole());
    }

    #[test]
    fn unclaimed_inline_math_keeps_its_literal_source() {
        // Math parsing is on by default, so prose that merely contains dollar
        // signs parses as a math node. With no plugin to render it, the text
        // must survive display and a Markdown round trip untouched.
        let source = "spent $5 and $10 today";
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        assert_eq!(document.text(), "spent $5 and $10 today\n");
        assert!(document.to_markdown().contains("spent $5 and $10 today"));
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        assert!(paragraph.children.iter().all(|node| node.custom.is_none()));
    }

    #[test]
    fn inline_object_markdown_roundtrip_preserves_nested_emphasis() {
        for source in [
            "*before $x$ after*",
            "*before **$x$** after*",
            "**before *$x$* after**",
        ] {
            let mut cx = NodeContext {
                markdown_extensions: MarkdownExtensions::default()
                    .plugin(
                        crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(
                            |node, _| match node {
                                Node::InlineMath(math) => {
                                    Some(MarkdownNode::new("math", ()).text(math.value.clone()))
                                }
                                _ => None,
                            },
                        ),
                    )
                    .into(),
                ..Default::default()
            };
            let original = parse(source, &mut cx).unwrap();
            let markdown = original.to_markdown();
            let reparsed = parse(&markdown, &mut cx).unwrap();
            let BlockNode::Paragraph(before) = &original.blocks[0] else {
                panic!()
            };
            let BlockNode::Paragraph(after) = &reparsed.blocks[0] else {
                panic!()
            };
            let before_object = before
                .children
                .iter()
                .find(|node| node.custom.is_some())
                .unwrap();
            let after_object = after
                .children
                .iter()
                .find(|node| node.custom.is_some())
                .unwrap();
            assert_eq!(before.text(), after.text(), "{source} -> {markdown}");
            assert_eq!(
                before_object.marks, after_object.marks,
                "{source} -> {markdown}"
            );
        }
    }

    #[test]
    fn inline_parser_without_metadata_falls_back_to_original_source() {
        let mut cx = NodeContext {
            markdown_extensions: MarkdownExtensions::default()
                .plugin(
                    crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(
                        |node, _| {
                            matches!(node, Node::InlineCode(_))
                                .then(|| MarkdownNode::new("opaque", ()))
                        },
                    ),
                )
                .into(),
            ..Default::default()
        };
        let document = parse("`原子`", &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!()
        };
        let node = paragraph.children[0].custom.as_ref().unwrap();
        assert_eq!(node.as_text(), "`原子`");
        assert_eq!(node.as_markdown(), "`原子`");
        assert_eq!(node.accessibility_name(), "`原子`");
    }

    impl TickerPlugin {
        fn new(name: &'static str) -> Self {
            Self { name }
        }
    }

    impl MarkdownPlugin for TickerPlugin {
        fn is_block(&self) -> bool {
            true
        }

        fn name(&self) -> &str {
            self.name
        }

        fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
            parse_ticker_block(node, cx)
        }

        fn render(
            &self,
            node: &MarkdownNode,
            _window: &mut gpui::Window,
            _cx: &mut gpui::App,
        ) -> impl gpui::IntoElement {
            gpui::div().child(node.as_text().to_string())
        }
    }

    #[test]
    fn custom_block_plugin_registers_parser_and_renderer() {
        let extensions = MarkdownExtensions::default().plugin(TickerPlugin::new("ticker"));

        let mut cx = NodeContext {
            markdown_extensions: extensions.into(),
            ..NodeContext::default()
        };
        let document = parse("$TSLA.US", &mut cx).unwrap();

        let BlockNode::Custom { node, .. } = &document.blocks[0] else {
            panic!("expected custom markdown node");
        };
        assert_eq!(node.name(), "ticker");
        assert_eq!(
            node.data::<Ticker>(),
            Some(&Ticker {
                symbol: "TSLA.US".to_string()
            })
        );
    }
}
