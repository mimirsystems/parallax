#[cfg(test)]
mod tests {
    use gpui::{TextAlign, px, relative};
    use std::sync::Arc;

    use crate::text::{
        document::ParsedDocument,
        node::{BlockNode, ImageNode, InlineNode, NodeContext, Paragraph, TextScript},
    };

    use super::trim_text;

    #[test]
    fn test_cleanup_html() {
        let html = r#"<p>
            and
            <code>code</code>
            text
        </p>"#;
        let cleaned = super::cleanup_html(html);
        assert_eq!(
            String::from_utf8(cleaned).unwrap(),
            "<p>and <code>code</code> text"
        );

        let html = r#"<p>
            and
            <em>   <code>code</code>   <i>italic</i>   </em>
            text
        </p>"#;
        let cleaned = super::cleanup_html(html);
        assert_eq!(
            String::from_utf8(cleaned).unwrap(),
            "<p>and <em><code>code</code> <i>italic</i></em> text"
        );
    }

    /// The code and language of the one code block `html` parses to.
    fn code_block(html: &str) -> (String, Option<String>) {
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        let BlockNode::CodeBlock(code_block) = &document.blocks[0] else {
            panic!("expected one code block, got {:?}", document.blocks);
        };
        (
            code_block.code().to_string(),
            code_block.lang().map(|lang| lang.to_string()),
        )
    }

    #[test]
    fn test_pre_is_a_code_block() {
        assert_eq!(
            code_block("<pre>\nname    size\na.txt     12\nb.txt   3456\n</pre>"),
            ("name    size\na.txt     12\nb.txt   3456".to_string(), None)
        );

        let mut cx = NodeContext::default();
        // Text around it stays in paragraphs of its own.
        let document = super::parse("one<pre>two</pre>three", &mut cx).unwrap();
        assert_eq!(document.to_markdown(), "one\n\n```\ntwo\n```\n\nthree");

        // A Markdown HTML block takes the same path.
        let document =
            super::super::markdown::parse("<pre>\na  1\nbb 2\n</pre>\n", &mut cx).unwrap();
        assert_eq!(document.to_markdown(), "```\na  1\nbb 2\n```");

        // An empty `<pre>` draws nothing, as in a browser.
        let document = super::parse("<pre>\n</pre>", &mut cx).unwrap();
        assert!(
            !document.to_markdown().contains("```"),
            "{:?}",
            document.blocks
        );
    }

    #[test]
    fn test_pre_lang() {
        for (html, lang) in [
            (
                "<pre><code class=\"language-rust\">x</code></pre>",
                Some("rust"),
            ),
            (
                "<pre><code class=\"hljs lang-js\">x</code></pre>",
                Some("js"),
            ),
            (
                "<pre class=\"language-py\"><code>x</code></pre>",
                Some("py"),
            ),
            (
                "<pre class=\"language-py\"><code class=\"language-rust\">x</code></pre>",
                Some("rust"),
            ),
            ("<pre><code class=\"language-\">x</code></pre>", None),
            ("<pre><code class=\"rust\">x</code></pre>", None),
            ("<pre>x</pre>", None),
        ] {
            assert_eq!(code_block(html).1.as_deref(), lang, "{html}");
        }
    }

    #[test]
    fn test_pre_text_stays_text() {
        for (html, text) in [
            // Escaped markup is text, not elements.
            (
                "<pre>&lt;b&gt;bold&lt;/b&gt; &amp;amp;</pre>",
                "<b>bold</b> &amp;",
            ),
            // Spaces, tabs and line feeds stay as they are.
            ("<pre>  one\n\n\ttwo  </pre>", "  one\n\n\ttwo  "),
            // The parser drops only the line feed right after `<pre>`.
            ("<pre>\none</pre>", "one"),
            ("<pre>\n\none</pre>", "\none"),
            // A comment is left out, and the line feed after it kept.
            ("<pre><!-- note -->\none</pre>", "\none"),
            // Only the last line feed or `<br>` is dropped.
            ("<pre>one\n</pre>", "one"),
            ("<pre>one\n\n</pre>", "one\n"),
            ("<pre>one\n<br></pre>", "one\n"),
            ("<pre>one<br>\n</pre>", "one\n"),
        ] {
            assert_eq!(code_block(html).0, text, "{html}");
        }
    }

    #[test]
    fn test_pre_keeps_whitespace_in_nested_elements() {
        for (html, text) in [
            // Code in `<pre><code>` keeps its line feeds and indent.
            (
                "<pre><code>fn main() {\n    one();\n}\n</code></pre>",
                "fn main() {\n    one();\n}",
            ),
            // So does text deeper down, and the space between elements.
            (
                "<pre><code><b>one</b>  <i>two\n\tthree</i></code></pre>",
                "one  two\n\tthree",
            ),
            // The parser keeps a line feed after `<code>`, unlike `<pre>`.
            ("<pre><code>\none</code></pre>", "\none"),
            // Escaped markup is still text.
            ("<pre><code>&lt;b&gt; &amp;amp;</code></pre>", "<b> &amp;"),
        ] {
            assert_eq!(code_block(html).0, text, "{html}");
        }

        // Outside `<pre>`, whitespace is collapsed as before.
        assert_eq!(paragraph_text("<p><code>one\n   two</code></p>"), "one two");
    }

    #[test]
    fn test_trim_text() {
        assert_eq!(trim_text("  \n\tHello world \t\r "), " Hello world ",);
    }

    #[test]
    fn test_mark() {
        let mut cx = NodeContext::default();

        // `<mark>` is rendered as a highlight, kept as `==...==` in markdown.
        let html = r#"<p>Hello <mark>world</mark></p>"#;
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(node.to_markdown(), "Hello ==world==");

        let html = r#"<p><mark color="blue">blue</mark> and <mark style="background-color: #336699">hex</mark></p>"#;
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(node.to_markdown(), "==blue== and ==hex==");
    }

    #[test]
    fn test_keep_spaces() {
        let html = r#"<p>and <code>code</code> text</p>"#;
        let mut cx = NodeContext::default();
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(node.to_markdown(), "and `code` text");

        let html = r#"
            <div>
            <p>
                and
                <em>   <code>code</code>   <i>italic</i>   </em>
                text
            </p>
            <p>
                <img src="https://example.com/image.png" alt="Example" width="100" height="200" title="Example Image" />
            </p>
            <ul>
                <li>Item 1</li>
                <li>Item 2
                </li>
            </ul>
            </div>
        "#;
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(
            node.to_markdown(),
            indoc::indoc! {r#"
            and *code italic* text

            ![Example](https://example.com/image.png "Example Image")

            - Item 1
            - Item 2
            "#}
            .trim()
        );
    }

    /// The text of the one paragraph `html` parses to.
    fn paragraph_text(html: &str) -> String {
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph, got {:?}", document.blocks);
        };
        paragraph.text()
    }

    /// The text of each paragraph and heading `html` parses to, with the
    /// alignment of the innermost root around it and the number of indented
    /// roots around it.
    fn block_texts(html: &str) -> Vec<(String, Option<TextAlign>, usize)> {
        fn walk(
            block: &BlockNode,
            align: Option<TextAlign>,
            depth: usize,
            out: &mut Vec<(String, Option<TextAlign>, usize)>,
        ) {
            match block {
                BlockNode::Root {
                    children,
                    align: inner,
                    indent,
                    ..
                } => {
                    for child in children {
                        walk(child, inner.or(align), depth + usize::from(*indent), out);
                    }
                }
                BlockNode::Paragraph(paragraph)
                | BlockNode::Heading {
                    children: paragraph,
                    ..
                } => out.push((paragraph.text(), align, depth)),
                _ => {}
            }
        }

        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        let mut out = vec![];
        for block in document.blocks.iter() {
            walk(block, None, 0, &mut out);
        }
        out
    }

    fn aligned_texts(html: &str) -> Vec<(String, Option<TextAlign>)> {
        block_texts(html)
            .into_iter()
            .map(|(text, align, _)| (text, align))
            .collect()
    }

    #[test]
    fn test_block_align_attribute() {
        let center = Some(TextAlign::Center);
        assert_eq!(
            aligned_texts(r#"<p align="center">Logo</p>"#),
            vec![("Logo".to_string(), center)]
        );
        assert_eq!(
            aligned_texts(r#"<h1 align="center">Title</h1><p>Body</p>"#),
            vec![("Title".to_string(), center), ("Body".to_string(), None)]
        );
        assert_eq!(
            aligned_texts(r#"<div align="RIGHT"><p>One</p><p>Two</p></div>"#),
            vec![
                ("One".to_string(), Some(TextAlign::Right)),
                ("Two".to_string(), Some(TextAlign::Right)),
            ]
        );
        // The text before the block is not part of it.
        assert_eq!(
            aligned_texts(r#"Before<p align="center">Inside</p>"#),
            vec![("Before".to_string(), None), ("Inside".to_string(), center)]
        );
        // A value browsers do not map to a text alignment is ignored.
        assert_eq!(
            aligned_texts(r#"<p align="justify">Text</p>"#),
            vec![("Text".to_string(), None)]
        );
    }

    #[test]
    fn test_dt_and_dd_are_blocks() {
        assert_eq!(
            aligned_texts("<dl><dt>Term</dt><dd>Its description</dd></dl>"),
            vec![
                ("Term".to_string(), None),
                ("Its description".to_string(), None),
            ]
        );
    }

    #[test]
    fn test_dd_is_indented() {
        let text = |text: &str, align, depth| (text.to_string(), align, depth);
        assert_eq!(
            block_texts("<dl><dt>Term</dt><dd>Its description</dd></dl>"),
            vec![text("Term", None, 0), text("Its description", None, 1)]
        );
        // The root of a lone `<dd>` is not compacted away.
        assert_eq!(block_texts("<dd>Alone</dd>"), vec![text("Alone", None, 1)]);
        assert_eq!(
            block_texts("<dl><dt>A</dt><dd>B<dl><dt>C</dt><dd>D</dd></dl></dd></dl>"),
            vec![
                text("A", None, 0),
                text("B", None, 1),
                text("C", None, 1),
                text("D", None, 2),
            ]
        );
        let center = Some(TextAlign::Center);
        assert_eq!(
            block_texts(r#"<div align="center"><dl><dt>T</dt><dd>D</dd></dl></div>"#),
            vec![text("T", center, 0), text("D", center, 1)]
        );
        assert_eq!(
            block_texts(r#"<dl><dd align="right">D</dd></dl>"#),
            vec![text("D", Some(TextAlign::Right), 1)]
        );
    }

    #[test]
    fn test_img_without_src_keeps_the_text_around_it() {
        // A browser draws nothing for an image without a source, and the
        // text on both sides stays.
        assert_eq!(paragraph_text("one<img>two"), "onetwo");
        assert_eq!(paragraph_text("one<img alt=\"x\">two"), "onetwo");
        assert_eq!(paragraph_text("<img>two"), "two");
        assert_eq!(paragraph_text("one<img>"), "one");
    }

    #[test]
    fn test_br_breaks_the_line_where_it_stands() {
        assert_eq!(paragraph_text("<p>one<br>two</p>"), "one\ntwo");
        assert_eq!(
            paragraph_text("one<br>two<br><br>three"),
            "one\ntwo\n\nthree"
        );
        assert_eq!(paragraph_text("<b>one<br>two</b>"), "one\ntwo");
        // The minifier trims the spaces around it.
        assert_eq!(paragraph_text("<p>one <br> two</p>"), "one\ntwo");
        // As in a browser, a break that ends a block adds no line.
        assert_eq!(paragraph_text("<p>one<br></p>"), "one");
        assert_eq!(paragraph_text("<p>one<br><br></p>"), "one\n");
        // Markdown parses inline HTML one tag at a time and needs the break.
        assert_eq!(paragraph_text("<br>"), "\n");
    }

    #[test]
    fn test_br_that_ends_inline_markup() {
        // Inside inline markup the break joins the text before it in one
        // run; at the end of the block it still adds no line.
        for tag in ["b", "span"] {
            assert_eq!(
                paragraph_text(&format!("<p><{tag}>one<br></{tag}></p>")),
                "one",
                "{tag}"
            );
            assert_eq!(
                paragraph_text(&format!("<p><{tag}>one<br><br></{tag}></p>")),
                "one\n",
                "{tag}"
            );
            assert_eq!(
                paragraph_text(&format!("<p><{tag}>one<br>two</{tag}></p>")),
                "one\ntwo",
                "{tag}"
            );
        }
        assert_eq!(paragraph_text("<p>one<b><br></b></p>"), "one");
        assert_eq!(paragraph_text("<p><b>one<br></b><br></p>"), "one\n");

        // The marks end with the text they kept.
        let mut cx = NodeContext::default();
        let document = super::parse("<p><b>one<br></b></p>", &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph, got {:?}", document.blocks);
        };
        let [node] = paragraph.children.as_slice() else {
            panic!("expected one node, got {:?}", paragraph.children);
        };
        assert!(
            node.marks.iter().all(|(range, _)| *range == (0..3)),
            "{:?}",
            node.marks
        );
        assert!(node.marks.iter().any(|(_, mark)| mark.bold));
    }

    #[test]
    fn test_literal_trailing_line_feeds_are_preserved() {
        assert_eq!(paragraph_text("<textarea>one\n</textarea>"), "one\n");
    }

    #[test]
    fn test_trailing_breaks_at_text_block_boundaries() {
        for tag in ["p", "h1", "h6", "td", "th", "li"] {
            for (content, expected) in [
                ("one<br>", "one"),
                ("one<br><br>", "one\n"),
                ("<b>one<br></b>", "one"),
                ("<span>one<br><br></span>", "one\n"),
                ("one<br>two", "one\ntwo"),
                ("one<br><span></span>", "one"),
            ] {
                let html = match tag {
                    "td" | "th" => format!("<table><tr><{tag}>{content}</{tag}></tr></table>"),
                    "li" => format!("<ul><li>{content}</li></ul>"),
                    _ => format!("<{tag}>{content}</{tag}>"),
                };
                let mut cx = NodeContext::default();
                let document = super::parse(&html, &mut cx).unwrap();
                let paragraph = match &document.blocks[0] {
                    BlockNode::Paragraph(paragraph)
                    | BlockNode::Heading {
                        children: paragraph,
                        ..
                    } => paragraph,
                    BlockNode::Table(table) => &table.children[0].children[0].children,
                    BlockNode::List { children, .. } => {
                        let BlockNode::ListItem { children, .. } = &children[0] else {
                            panic!("expected list item: {html}");
                        };
                        let [BlockNode::Paragraph(paragraph)] = children.as_slice() else {
                            panic!("expected one paragraph: {html}");
                        };
                        paragraph
                    }
                    _ => panic!("expected text block: {html}"),
                };
                assert_eq!(paragraph.text(), expected, "{html}");
                for node in &paragraph.children {
                    assert!(
                        node.marks
                            .iter()
                            .all(|(range, _)| range.start < range.end
                                && range.end <= node.text.len()),
                        "mark outside text: {html}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_value_to_length() {
        assert_eq!(super::value_to_length("100px"), Some(px(100.).into()));
        assert_eq!(super::value_to_length("100%"), Some(relative(1.)));
        assert_eq!(super::value_to_length("56%"), Some(relative(0.56)));
        assert_eq!(super::value_to_length("240"), Some(px(240.).into()));
    }

    #[test]
    fn test_image_align() {
        use crate::text::node::VerticalAlign;
        let mut cx = NodeContext::default();
        for (align, expected) in [
            ("absmiddle", VerticalAlign::Middle),
            ("middle", VerticalAlign::Middle),
            ("TextTop", VerticalAlign::TextTop),
            ("top", VerticalAlign::Top),
            ("bottom", VerticalAlign::Baseline),
            ("absbottom", VerticalAlign::Bottom),
            ("left", VerticalAlign::Baseline),
        ] {
            let html =
                format!(r#"<p>Hi <img src="https://example.com/e.png" align="{align}"></p>"#);
            let document = super::parse(&html, &mut cx).unwrap();
            // The image may be wrapped in a root block; its debug output
            // names the alignment wherever it is.
            let debug = format!("{:?}", document.blocks);
            assert!(
                debug.contains(&format!("vertical_align: {expected:?},")),
                "align={align}: {debug}"
            );
        }
    }

    #[test]
    fn test_image() {
        let html = r#"<img src="https://example.com/image.png" alt="Example" width="100" height="200" title="Example Image" />"#;
        let mut cx = NodeContext::default();
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(
            node,
            ParsedDocument {
                source: html.to_string().into(),
                footnotes: None,
                blocks: Arc::new(vec![BlockNode::Paragraph(Paragraph {
                    span: None,
                    children: vec![InlineNode::image(ImageNode {
                        url: "https://example.com/image.png".to_string().into(),
                        alt: Some("Example".to_string().into()),
                        width: Some(px(100.).into()),
                        height: Some(px(200.).into()),
                        title: Some("Example Image".to_string().into()),
                        ..Default::default()
                    })],
                    ..Default::default()
                })])
            }
        );

        let html = r#"<img src="https://example.com/image.png" alt="Example" style="width: 80%" title="Example Image" />"#;
        let node = super::parse(html, &mut cx).unwrap();
        assert_eq!(
            node,
            ParsedDocument {
                source: html.to_string().into(),
                footnotes: None,
                blocks: Arc::new(vec![BlockNode::Paragraph(Paragraph {
                    span: None,
                    children: vec![InlineNode::image(ImageNode {
                        url: "https://example.com/image.png".to_string().into(),
                        alt: Some("Example".to_string().into()),
                        width: Some(relative(0.8)),
                        height: None,
                        title: Some("Example Image".to_string().into()),
                        ..Default::default()
                    })],
                    ..Default::default()
                })])
            }
        );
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
    fn html_superscript_marks_the_digit() {
        let html = "mc<sup>2</sup>";
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        assert_eq!(document.text().trim_end_matches('\n'), "mc2");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Super), ["2"]);
    }

    #[test]
    fn html_subscript_marks_the_digit() {
        let html = "H<sub>2</sub>O";
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        assert_eq!(document.text().trim_end_matches('\n'), "H2O");
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Sub), ["2"]);
    }

    #[test]
    fn html_superscript_inside_strong_stays_bold() {
        let html = "<strong>x<sup>2</sup></strong>";
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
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

    #[test]
    fn html_nested_subscript_wins_over_superscript() {
        let html = "<sup><sub>x</sub></sup>";
        let mut cx = NodeContext::default();
        let document = super::parse(html, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected one paragraph");
        };
        assert_eq!(script_runs(paragraph, TextScript::Sub), ["x"]);
        assert!(script_runs(paragraph, TextScript::Super).is_empty());
    }
}
