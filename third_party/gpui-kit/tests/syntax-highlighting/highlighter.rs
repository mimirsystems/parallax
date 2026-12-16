#[cfg(test)]
mod tests {
    use gpui::Hsla;

    use super::*;
    use crate::Colorize as _;

    fn color_style(color: Hsla) -> HighlightStyle {
        let mut style = HighlightStyle::default();
        style.color = Some(color);
        style
    }

    #[test]
    fn test_parse_input_bytes_inside_multibyte_char() {
        // Stale trees make tree-sitter read from offsets inside a character;
        // the read callback must return bytes instead of panicking.
        let rope = Rope::from("let s = \"你好\";");
        let start = "let s = \"".len();
        assert_eq!(
            parse_input_bytes(&rope, start + 1),
            &"你好\";".as_bytes()[1..]
        );
        assert_eq!(parse_input_bytes(&rope, rope.len()), b"");
        assert_eq!(parse_input_bytes(&rope, rope.len() + 4), b"");
    }

    #[test]
    fn test_injection_ranges_inside_multibyte_char() {
        // Injection ranges come from a tree that can be stale relative to the
        // text, so they may start or end inside a character (#3315).
        let rope = Rope::from("# 你\n*a*");
        let inside = "# ".len() + 1;

        assert!(!markdown_inline_range_has_trigger(
            &rope,
            inside..inside + 1
        ));
        assert!(markdown_inline_range_has_trigger(&rope, inside..rope.len()));
        assert!(markdown_inline_range_has_trigger(
            &rope,
            inside..rope.len() + 4
        ));
        assert!(!markdown_inline_range_has_trigger(
            &rope,
            rope.len() + 1..rope.len() + 4
        ));

        assert_eq!(captured_injection_language(&rope, inside..rope.len()), None);
        assert_eq!(
            captured_injection_language(&rope, "# ".len()..inside + 2),
            Some("你".into())
        );
    }

    #[test]
    fn test_plain_text_never_parses() {
        // "text" has no grammar, the highlighter shouldn't parse.
        let mut highlighter = SyntaxHighlighter::new("text");
        let rope = Rope::from("hello {\"a\": 1}\nworld");
        assert!(highlighter.update(None, &rope, None));
        assert!(highlighter.tree().is_none());
        assert_eq!(highlighter.text().to_string(), rope.to_string());

        let theme = HighlightTheme::default_dark();
        let styles = highlighter.styles(&(0..rope.len()), theme.as_ref());
        assert_eq!(styles, vec![(0..rope.len(), HighlightStyle::default())]);

        // Unregistered languages fall back to plain text.
        let mut highlighter = SyntaxHighlighter::new("no-such-language");
        assert!(highlighter.update(None, &rope, None));
        assert!(highlighter.tree().is_none());
    }

    /// While a background reparse is pending (sync-parse timeout, or the
    /// large-text `edit_tree` path), `styles()` serves ranges from a stale
    /// tree. Those must still land on char boundaries of the current text,
    /// or text shaping panics on multi-byte characters.
    #[cfg(feature = "tree-sitter-languages")]
    #[test]
    fn test_stale_tree_styles_snap_to_char_boundaries() {
        let mut highlighter = SyntaxHighlighter::new("markdown");
        let old = Rope::from("# hello world\n*emphasis* and `code` here\n");
        assert!(highlighter.update(None, &old, None));
        assert!(highlighter.tree().is_some());

        // Swap the text without reparsing: the tree is now stale and its node
        // offsets point into the middle of the new text's CJK characters.
        let new = Rope::from("# 你好，世界\n你好，*世界* 与 `代码`\n");
        highlighter.edit_tree(None, &new);

        let theme = HighlightTheme::default_dark();
        let styles = highlighter.styles(&(0..new.len()), theme.as_ref());
        assert!(!styles.is_empty());
        for (range, _) in &styles {
            assert!(
                new.is_char_boundary(range.start) && new.is_char_boundary(range.end),
                "style range {range:?} is not on char boundaries of the current text"
            );
        }
    }

    #[cfg(feature = "tree-sitter-languages")]
    fn has_highlight_covering(
        highlights: &[HighlightItem],
        source: &str,
        text: &str,
        highlight_name: &str,
    ) -> bool {
        let start = source.find(text).expect("text should exist in source");
        let end = start + text.len();
        highlights.iter().any(|item| {
            item.name.as_ref() == highlight_name
                && item.range.start <= start
                && item.range.end >= end
        })
    }

    #[track_caller]
    fn assert_unique_styles(
        range: Range<usize>,
        left: Vec<(Range<usize>, HighlightStyle)>,
        right: Vec<(Range<usize>, HighlightStyle)>,
    ) {
        fn color_name(c: Option<Hsla>) -> String {
            match c {
                Some(c) => {
                    if c == gpui::red() {
                        "red".to_string()
                    } else if c == gpui::green() {
                        "green".to_string()
                    } else if c == gpui::blue() {
                        "blue".to_string()
                    } else {
                        c.to_hex()
                    }
                }
                None => "clean".to_string(),
            }
        }

        let left = unique_styles(&range, left);
        if left.len() != right.len() {
            println!("\n---------------------------------------------");
            for (range, style) in left.iter() {
                println!("({:?}, {})", range, color_name(style.color));
            }
            println!("---------------------------------------------");
            panic!("left {} styles, right {} styles", left.len(), right.len());
        }
        for (left, right) in left.into_iter().zip(right) {
            if left.1.color != right.1.color || left.0 != right.0 {
                panic!(
                    "\n left: ({:?}, {})\nright: ({:?}, {})\n",
                    left.0,
                    color_name(left.1.color),
                    right.0,
                    color_name(right.1.color)
                );
            }
        }
    }

    /// A C-shaped sample highlights through "cpp": the C++ grammar is a
    /// superset of the C grammar's node types, but tree-sitter-cpp's own
    /// query covers only the C++-specific nodes, so the C query must be
    /// chained under it for comments, strings, numbers and primitive
    /// types to capture. The C++-specific rules keep winning where the
    /// two queries overlap: a template function's name stays a function,
    /// not the variable the C query's identifier rule would make it.
    /// Swift, C#, Protocol Buffers and CMake were registered with empty
    /// highlights, so their comments and strings stayed plain.
    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_shipped_queries_highlight_swift_csharp_proto_and_cmake() {
        let samples = [
            #[cfg(not(target_family = "wasm"))]
            (
                "swift",
                "// a comment\nlet s = \"hi\"\n",
                "// a comment",
                "hi",
            ),
            #[cfg(not(target_family = "wasm"))]
            (
                "csharp",
                "// a comment\nvar s = \"hi\";\n",
                "// a comment",
                "hi",
            ),
            (
                "proto",
                "// a comment\nimport \"other.proto\";\n",
                "// a comment",
                "other.proto",
            ),
            #[cfg(not(target_family = "wasm"))]
            (
                "cmake",
                // Not on the first line: the grammar's shebang rule there depends on a
                // Neovim-only predicate.
                "set(NAME \"hi\")\n# a comment\n",
                "# a comment",
                "hi",
            ),
        ];
        for (language, code, comment, string) in samples {
            let rope = Rope::from_str(code);
            let mut highlighter = SyntaxHighlighter::new(language);
            highlighter.update(None, &rope, None);
            let highlights = highlighter.match_styles(0..code.len());
            assert!(
                has_highlight_covering(&highlights, code, comment, "comment"),
                "{language}: the comment should be highlighted"
            );
            assert!(
                has_highlight_covering(&highlights, code, string, "string"),
                "{language}: the string's text should be highlighted"
            );
        }
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_cpp_highlights_c_shaped_constructs() {
        let cpp = "template <typename T> T identity(T x) { return x; }\nchar *s = \"hi\";\n/* a comment */ int n = 7;\n";

        let rope = Rope::from_str(cpp);
        let mut highlighter = SyntaxHighlighter::new("cpp");
        highlighter.update(None, &rope, None);

        let highlights = highlighter.match_styles(0..cpp.len());
        assert!(
            has_highlight_covering(&highlights, cpp, "/* a comment */", "comment"),
            "C-style comments should be highlighted through the C++ grammar"
        );
        assert!(
            has_highlight_covering(&highlights, cpp, "\"hi\"", "string"),
            "C-style string literals should be highlighted through the C++ grammar"
        );
        assert!(
            has_highlight_covering(&highlights, cpp, "7", "number"),
            "C-style numbers should be highlighted through the C++ grammar"
        );
        assert!(
            has_highlight_covering(&highlights, cpp, "identity", "function"),
            "the C++ query's template-function rule should keep capturing"
        );

        // Through a theme, the sample is styled per token instead of as
        // one unstyled range, and the chain does not disturb the
        // C++-specific captures: the template function's name keeps the
        // function colour where the C query's identifier rule captures
        // the same node as a variable (Default Light colours the two
        // differently), and a C++-only keyword keeps its colour.
        let theme = HighlightTheme::default_light();
        let styles = highlighter.styles(&(0..cpp.len()), theme.as_ref());
        let color_of = |text: &str| {
            let start = cpp.find(text).unwrap();
            styles
                .iter()
                .find(|(range, _)| range.start <= start && range.end >= start + text.len())
                .and_then(|(_, style)| style.color)
        };
        let theme_color = |name: &str| theme.style(name).and_then(|style| style.color);
        assert_eq!(
            color_of("/* a comment */"),
            theme_color("comment"),
            "the comment is styled with the theme's comment colour"
        );
        assert_eq!(
            color_of("\"hi\""),
            theme_color("string"),
            "the string literal is styled with the theme's string colour"
        );
        assert_eq!(
            color_of("7"),
            theme_color("number"),
            "the number is styled with the theme's number colour"
        );
        assert_eq!(
            color_of("identity"),
            theme_color("function"),
            "the template function's name keeps the function colour, not the variable colour the C query's identifier rule would give it"
        );
        assert_eq!(
            color_of("typename"),
            theme_color("keyword"),
            "the C++-only keyword keeps its colour through the chain"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_html_style_injects_css_highlights() {
        let html = r#"<style>
.card { color: #336699; }
</style>
"#;

        let rope = Rope::from_str(html);
        let mut highlighter = SyntaxHighlighter::new("html");
        highlighter.update(None, &rope, None);

        let highlights = highlighter.match_styles(0..html.len());

        assert!(
            has_highlight_covering(&highlights, html, "color", "property"),
            "CSS property names inside style elements should be highlighted"
        );
        assert!(
            has_highlight_covering(&highlights, html, "#336699", "string.special"),
            "CSS color values inside style elements should be highlighted"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_html_script_injects_javascript_highlights() {
        let html = r#"<script>
const answer = 42;
console.log(answer);
</script>
"#;

        let rope = Rope::from_str(html);
        let mut highlighter = SyntaxHighlighter::new("html");
        highlighter.update(None, &rope, None);

        let highlights = highlighter.match_styles(0..html.len());

        assert!(
            has_highlight_covering(&highlights, html, "const", "keyword"),
            "JavaScript keywords inside script elements should be highlighted"
        );
        assert!(
            has_highlight_covering(&highlights, html, "answer", "variable"),
            "JavaScript identifiers inside script elements should be highlighted"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_kotlin_highlights_string_templates() {
        let kotlin = "fun greet(name: String) = \"hi $name, ${name.length}\"\n";

        let rope = Rope::from_str(kotlin);
        let mut highlighter = SyntaxHighlighter::new("kotlin");
        highlighter.update(None, &rope, None);

        let highlights = highlighter.match_styles(0..kotlin.len());

        assert!(
            has_highlight_covering(&highlights, kotlin, "fun", "keyword"),
            "Kotlin keywords should be highlighted"
        );
        assert!(
            has_highlight_covering(&highlights, kotlin, "$", "punctuation.special"),
            "A string template's `$` should be highlighted"
        );
        assert!(
            has_highlight_covering(&highlights, kotlin, "${", "punctuation.special"),
            "A string template's `${{` should be highlighted"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_fenced_code_injects_captured_language() {
        let markdown = "```rs\nfn first() {}\n```\n\n```rust\nfn second() {}\n```\n";
        let rope = Rope::from_str(markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");

        assert!(highlighter.update(None, &rope, None));

        let layers = highlighter.injection_layers.lock().unwrap();
        let rust_layers = layers
            .iter()
            .filter(|layer| layer.language_name.as_ref() == "rust")
            .collect::<Vec<_>>();
        assert_eq!(rust_layers.len(), 2);
        assert!(
            Arc::ptr_eq(
                &rust_layers[0].highlight_query,
                &rust_layers[1].highlight_query
            ),
            "fences using the same canonical language should share one highlight query"
        );
        drop(layers);

        let highlights = highlighter.match_styles(0..markdown.len());
        for function in ["first", "second"] {
            assert!(
                has_highlight_covering(&highlights, markdown, function, "function"),
                "Rust function {function:?} should be highlighted inside its fence"
            );
        }

        let theme = HighlightTheme::default_dark();
        let styles = highlighter.styles(&(0..markdown.len()), theme.as_ref());
        let keyword_start = markdown.find("fn first").unwrap();
        let keyword_color = theme.style("keyword").and_then(|style| style.color);
        assert!(styles.iter().any(|(range, style)| {
            range.start <= keyword_start
                && range.end >= keyword_start + 2
                && style.color == keyword_color
        }));
    }

    /// Injection layers are edited along with the text and reused as old
    /// trees. Every edit must highlight exactly like a from-scratch parse.
    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_incremental_injection_layers_match_fresh_parse() {
        fn point_at(text: &str, offset: usize) -> Point {
            let before = &text[..offset];
            let row = before.matches('\n').count();
            let column = offset - before.rfind('\n').map_or(0, |ix| ix + 1);
            Point::new(row, column)
        }

        let mut source = String::from(
            "# Title\n\nSome *emphasis* and `code`.\n\n```rust\nfn first() {}\n```\n\n\
             More **bold** text.\n\n```html\n<b>x</b>\n```\n",
        );
        let mut highlighter = SyntaxHighlighter::new("markdown");
        assert!(highlighter.update(None, &Rope::from_str(&source), None));

        let theme = HighlightTheme::default_dark();
        for (target, replacement) in [
            // Before every layer, shifting all of them.
            ("# Title", "# Longer title"),
            // Inside a fence.
            ("fn first", "fn renamed_first"),
            // Inside the combined inline text.
            ("*emphasis*", "*more emphasis*"),
            // Adds a new inline range to the combined layer.
            ("text.", "text with `span`."),
            // Inside the last fence, adding a line.
            ("<b>x</b>", "<i>y</i>\n<b>x</b>"),
            // A deletion before every layer.
            ("# Longer title\n\n", ""),
        ] {
            let start = source.find(target).expect("target should exist in source");
            let end = start + target.len();
            let new_source = format!("{}{}{}", &source[..start], replacement, &source[end..]);
            let new_end = start + replacement.len();
            let edit = InputEdit {
                start_byte: start,
                old_end_byte: end,
                new_end_byte: new_end,
                start_position: point_at(&source, start),
                old_end_position: point_at(&source, end),
                new_end_position: point_at(&new_source, new_end),
            };
            source = new_source;

            let rope = Rope::from_str(&source);
            assert!(highlighter.update(Some(edit), &rope, None));
            let mut fresh = SyntaxHighlighter::new("markdown");
            assert!(fresh.update(None, &rope, None));
            assert_eq!(
                highlighter.styles(&(0..rope.len()), theme.as_ref()),
                fresh.styles(&(0..rope.len()), theme.as_ref()),
                "styles differ after replacing {target:?} with {replacement:?}"
            );
        }
    }

    /// The injections query walks the whole tree. Past its budget the pass
    /// gives up, keeps the current layers and reports an incomplete update,
    /// so the caller moves the work to the background parse.
    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_injection_query_past_budget_keeps_layers() {
        let source = (0..500)
            .map(|i| format!("fn f{i}() {{ println!(\"{{}}\", {i}); }}\n"))
            .collect::<String>();
        let rope = Rope::from_str(&source);
        let mut highlighter = SyntaxHighlighter::new("rust");
        assert!(highlighter.update(None, &rope, None));
        let layer_count = highlighter.injection_layers.lock().unwrap().len();
        assert!(layer_count > 0, "every macro should inject a layer");

        let tree = highlighter.tree().cloned().unwrap();
        assert!(!highlighter.parse_injection_layers(&tree, None, Some(Duration::ZERO)));
        assert_eq!(
            highlighter.injection_layers.lock().unwrap().len(),
            layer_count
        );

        let data = highlighter.injection_parse_data().unwrap();
        let injections =
            SyntaxHighlighter::compute_injection_layers(data, &tree, &rope, None, None)
                .expect("an unbounded query completes");
        assert_eq!(injections.layers.len(), layer_count);
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_unknown_fence_language_does_not_allocate_layer() {
        let markdown = "```not-a-registered-language\nplain content\n```\n";
        let rope = Rope::from_str(markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");

        assert!(highlighter.update(None, &rope, None));
        assert!(
            highlighter
                .injection_layers
                .lock()
                .unwrap()
                .iter()
                .all(|layer| { layer.language_name.as_ref() != "not-a-registered-language" })
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_fenced_code_highlights_blocks_beyond_previous_limit() {
        const FENCE_COUNT: usize = 384;
        const _: () = assert!(FENCE_COUNT <= MAX_NON_COMBINED_INJECTION_PARSES);
        let markdown = (0..FENCE_COUNT)
            .map(|i| format!("```rust\nfn function_{i}() {{}}\n```\n"))
            .collect::<String>();
        let rope = Rope::from_str(&markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");

        assert!(highlighter.update(None, &rope, None));
        assert_eq!(
            highlighter.injection_layers.lock().unwrap().len(),
            FENCE_COUNT
        );
        assert!(
            highlighter
                .injection_layers
                .lock()
                .unwrap()
                .iter()
                .all(|layer| layer.language_name.as_ref() == "rust")
        );

        let highlights = highlighter.match_styles(0..markdown.len());
        assert!(has_highlight_covering(
            &highlights,
            &markdown,
            "function_383",
            "function"
        ));
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_fenced_code_injection_layers_are_bounded() {
        const FENCE_COUNT: usize = MAX_NON_COMBINED_INJECTION_PARSES + 128;
        // The paragraph trails the fences so the combined match is only reached
        // once the non-combined budget is already exhausted.
        let markdown = format!(
            "{}\nparagraph *inline*\n",
            (0..FENCE_COUNT)
                .map(|i| format!("```rust\nfn function_{i}() {{}}\n```\n"))
                .collect::<String>()
        );
        let rope = Rope::from_str(&markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");

        assert!(highlighter.update(None, &rope, None));
        assert_eq!(
            highlighter
                .injection_layers
                .lock()
                .unwrap()
                .iter()
                .filter(|layer| layer.language_name.as_ref() == "rust")
                .count(),
            MAX_NON_COMBINED_INJECTION_PARSES
        );
        assert!(
            highlighter
                .injection_layers
                .lock()
                .unwrap()
                .iter()
                .any(|layer| layer.language_name.as_ref() == "markdown_inline"),
            "the non-combined budget should not starve combined injection layers"
        );

        let highlights = highlighter.match_styles(0..markdown.len());
        assert!(has_highlight_covering(
            &highlights,
            &markdown,
            "function_0",
            "function"
        ));
        assert!(
            !has_highlight_covering(
                &highlights,
                &markdown,
                &format!("function_{}", FENCE_COUNT - 1),
                "function"
            ),
            "fences past the budget are left unparsed until styles reaches them"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_deferred_fences_highlight_when_styled() {
        const DEFERRED: usize = MAX_DEFERRED_PARSES_PER_CALL + 64;
        const FENCE_COUNT: usize = MAX_NON_COMBINED_INJECTION_PARSES + DEFERRED;
        let markdown = (0..FENCE_COUNT)
            .map(|i| format!("```rust\nfn function_{i}() {{}}\n```\n"))
            .collect::<String>();
        let rope = Rope::from_str(&markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");
        assert!(highlighter.update(None, &rope, None));
        assert_eq!(
            highlighter.deferred_injections.lock().unwrap().len(),
            DEFERRED
        );

        let theme = HighlightTheme::default_dark();
        let keyword_color = theme.style("keyword").and_then(|style| style.color);
        let has_keyword_at = |styles: &[(Range<usize>, HighlightStyle)], offset: usize| {
            styles.iter().any(|(range, style)| {
                range.start <= offset && range.end >= offset + 2 && style.color == keyword_color
            })
        };

        // The last fence is past the parse budget, and `styles` parses it.
        let last = format!("fn function_{}", FENCE_COUNT - 1);
        let last_start = markdown.find(&last).unwrap();
        let tail = last_start..markdown.len();
        let styles = highlighter.styles(&tail, theme.as_ref());
        assert!(has_keyword_at(&styles, last_start));
        assert_eq!(
            highlighter.deferred_injections.lock().unwrap().len(),
            DEFERRED - 1
        );

        // One call parses a bounded number of deferred layers.
        let parsed = highlighter.parse_deferred_injections(&(0..markdown.len()));
        assert!(parsed > 0 && parsed <= MAX_DEFERRED_PARSES_PER_CALL);
        assert_eq!(
            highlighter.deferred_injections.lock().unwrap().len(),
            DEFERRED - 1 - parsed
        );
        let layers = highlighter.injection_layers.lock().unwrap();
        assert!(
            layers
                .windows(2)
                .all(|pair| pair[0].byte_range.start <= pair[1].byte_range.start)
        );
        drop(layers);

        // An edit before every fence shifts the deferred ones, and the tail
        // still highlights like a fresh parse.
        let edit = InputEdit {
            start_byte: 0,
            old_end_byte: 0,
            new_end_byte: 1,
            start_position: Point::new(0, 0),
            old_end_position: Point::new(0, 0),
            new_end_position: Point::new(1, 0),
        };
        let markdown = format!("\n{markdown}");
        let rope = Rope::from_str(&markdown);
        assert!(highlighter.update(Some(edit), &rope, None));
        let mut fresh = SyntaxHighlighter::new("markdown");
        assert!(fresh.update(None, &rope, None));
        let tail = (tail.start + 1)..markdown.len();
        let styles = highlighter.styles(&tail, theme.as_ref());
        assert!(has_keyword_at(&styles, tail.start));
        assert_eq!(styles, fresh.styles(&tail, theme.as_ref()));
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_php_combined_injection_closing_tags() {
        let php_code = r#"<?php
$x = 1;
?>
<html>
<body>
  <h1><?php echo "Hello"; ?></h1>
  <ul>
    <?php foreach ($items as $item): ?>
      <li><?php echo $item; ?></li>
    <?php endforeach; ?>
  </ul>
</body>
</html>
"#;

        let rope = Rope::from_str(php_code);
        let mut highlighter = SyntaxHighlighter::new("php");
        highlighter.update(None, &rope, None);

        let full_range = 0..php_code.len();
        let highlights = highlighter.match_styles(full_range);

        // Verify all closing HTML tags are highlighted
        let closing_tags = ["</h1>", "</li>", "</ul>", "</body>", "</html>"];
        for tag in closing_tags {
            let pos = php_code.find(tag).unwrap();
            let tag_name_start = pos + 2; // after "</"
            let tag_name_end = tag_name_start + tag.len() - 3; // before ">"

            let has_highlight = highlights
                .iter()
                .any(|item| item.range.start <= tag_name_start && item.range.end >= tag_name_end);

            assert!(
                has_highlight,
                "closing tag {} at byte {} should be highlighted",
                tag, pos
            );
        }
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_inline_injection_layers_are_bounded() {
        let markdown = (0..(MAX_INJECTION_RANGES + 1024))
            .map(|i| format!("paragraph {i} *x*\n\n"))
            .collect::<String>();
        let rope = Rope::from_str(markdown.as_str());
        let mut highlighter = SyntaxHighlighter::new("markdown");

        assert!(highlighter.update(None, &rope, None));
        assert!(
            highlighter.injection_layers.lock().unwrap().len() <= 1,
            "markdown_inline should be combined instead of one layer per inline node"
        );

        if let Some(layer) = highlighter
            .injection_layers
            .lock()
            .unwrap()
            .iter()
            .find(|layer| layer.language_name.as_ref() == "markdown_inline")
        {
            assert!(layer.ranges.len() <= MAX_INJECTION_RANGES);
            assert!(injection_ranges_byte_count(&layer.ranges) <= MAX_INJECTION_BYTES);
        }

        let plain_markdown = (0..1024)
            .map(|i| format!("paragraph {i} plain\n\n"))
            .collect::<String>();
        let plain_rope = Rope::from_str(plain_markdown.as_str());
        let mut plain_highlighter = SyntaxHighlighter::new("markdown");

        assert!(plain_highlighter.update(None, &plain_rope, None));
        assert!(
            plain_highlighter
                .injection_layers
                .lock()
                .unwrap()
                .iter()
                .all(|layer| layer.language_name.as_ref() != "markdown_inline"),
            "plain inline ranges should not create markdown_inline injection layers"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_inline_injection_without_timeout_runs_to_completion() {
        fn emphasis_of_b(markdown: &str) -> Option<gpui::FontStyle> {
            let rope = Rope::from_str(markdown);
            let mut highlighter = SyntaxHighlighter::new("markdown");
            assert!(highlighter.update(None, &rope, None));
            let b = markdown.find("*b*").unwrap() + 1;
            let theme = HighlightTheme::default_dark();
            highlighter.styles(&(b..b + 1), theme.as_ref())[0]
                .1
                .font_style
        }

        let heading = "# A *b* c\n\n";
        assert_eq!(emphasis_of_b(heading), Some(gpui::FontStyle::Italic));

        // 3000 inline ranges, 180 KB: under the injection count and size
        // limits, but a parse of the combined inline layer well over
        // `INJECTION_PARSE_TIMEOUT`. Without a timeout it must still finish.
        let paragraph = "Some *text* with `code` and a [link](https://example.com).\n\n";
        let long = format!("{heading}{}", paragraph.repeat(3000));
        assert_eq!(emphasis_of_b(&long), Some(gpui::FontStyle::Italic));
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_markdown_inline_code_spans_in_list_items() {
        let markdown = "- `one`\n- `two`\n- `three`\n\nLater `four`\n";
        let rope = Rope::from_str(markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");
        highlighter.update(None, &rope, None);

        let highlights = highlighter.match_styles(0..markdown.len());
        for text in ["one", "two", "three", "four"] {
            assert!(
                has_highlight_covering(&highlights, markdown, text, "text.code.span"),
                "{text:?} should be highlighted as a code span"
            );
        }

        let prose_start = markdown.find("Later").unwrap();
        let prose_end = prose_start + "Later".len();
        assert!(
            !highlights.iter().any(|item| {
                item.name.as_ref() == "text.code.span"
                    && item.range.start <= prose_start
                    && item.range.end >= prose_end
            }),
            "plain prose after the list should not be highlighted as a code span"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_highlight_allow_overlap_property_combines_nested_captures() {
        let markdown = "This has **_bold and italic_** and **bold _with_ italic** text.";
        let rope = Rope::from_str(markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");
        highlighter.update(None, &rope, None);

        let theme = HighlightTheme::default_dark();
        let styles = highlighter.styles(&(0..markdown.len()), theme.as_ref());
        for text in ["bold and italic", "with"] {
            let start = markdown.find(text).unwrap();
            let end = start + text.len();

            assert!(
                styles.iter().any(|(range, style)| {
                    range.start <= start
                        && range.end >= end
                        && style.font_weight == Some(gpui::FontWeight::BOLD)
                        && style.font_style == Some(gpui::FontStyle::Italic)
                }),
                "{text:?} should combine bold and italic styles"
            );
        }

        let highlights = highlighter.match_styles(0..markdown.len());
        let delimiter_start = markdown.find("_with_").unwrap();
        let delimiter_end = delimiter_start + "_".len();

        assert!(
            highlights.iter().any(|item| {
                item.name.as_ref() == "punctuation.delimiter"
                    && item.range.start <= delimiter_start
                    && item.range.end >= delimiter_end
            }),
            "overlap-enabled captures should not hide nested delimiter highlights"
        );
    }

    #[test]
    fn test_unique_styles() {
        let red = color_style(gpui::red());
        let green = color_style(gpui::green());
        let blue = color_style(gpui::blue());
        let clean = HighlightStyle::default();

        assert_unique_styles(
            0..65,
            vec![
                (2..10, clean),
                (2..10, clean),
                (5..11, red),
                (2..6, clean),
                (10..15, green),
                (15..30, clean),
                (29..35, blue),
                (35..40, green),
                (45..60, blue),
            ],
            vec![
                (0..5, clean),
                (5..6, red),
                (6..10, red),
                (10..11, green),
                (11..15, green),
                (15..29, clean),
                (29..30, blue),
                (30..35, blue),
                (35..40, green),
                (40..45, clean),
                (45..60, blue),
                (60..65, clean),
            ],
        );

        assert_unique_styles(
            0..10,
            vec![(2..2, red), (4..6, green)],
            vec![(0..4, clean), (4..6, green), (6..10, clean)],
        );
    }

    #[test]
    fn test_unique_styles_matches_reference_sweep() {
        use std::collections::BTreeSet;

        fn reference_unique_styles(
            total_range: &Range<usize>,
            styles: Vec<(Range<usize>, HighlightStyle)>,
        ) -> Vec<(Range<usize>, HighlightStyle)> {
            let styles: Vec<_> = styles
                .into_iter()
                .filter(|(range, _)| !range.is_empty())
                .collect();
            if styles.is_empty() {
                return styles;
            }
            let mut intervals: Vec<(usize, bool, usize)> = Vec::with_capacity(styles.len() * 2 + 2);
            for (i, (range, _)) in styles.iter().enumerate() {
                intervals.push((range.start, true, i));
                intervals.push((range.end, false, i));
            }
            intervals.push((total_range.start, true, usize::MAX));
            intervals.push((total_range.end, false, usize::MAX));
            intervals.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

            let mut significant_intervals: BTreeSet<usize> = BTreeSet::new();
            for (range, _) in &styles {
                significant_intervals.insert(range.end);
            }

            let mut result: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
            let mut active_styles: Vec<usize> = Vec::new();
            let mut last_pos = total_range.start;

            for (pos, is_start, style_idx) in intervals {
                let is_boundary = style_idx == usize::MAX;
                if pos > last_pos {
                    let combined_style = if active_styles.is_empty() {
                        HighlightStyle::default()
                    } else {
                        let mut combined = HighlightStyle::default();
                        for &idx in &active_styles {
                            merge_highlight_style(&mut combined, &styles[idx].1);
                        }
                        combined
                    };
                    result.push((last_pos..pos, combined_style));
                }
                if !is_boundary {
                    if is_start {
                        active_styles.push(style_idx);
                    } else {
                        active_styles.retain(|&i| i != style_idx);
                    }
                }
                last_pos = pos;
            }

            let mut merged: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(result.len());
            for (range, style) in result {
                if let Some((last_range, last_style)) = merged.last_mut()
                    && last_range.end == range.start
                    && *last_style == style
                    && !significant_intervals.contains(&range.start)
                {
                    last_range.end = range.end;
                    continue;
                }
                merged.push((range, style));
            }
            merged
        }

        let bold = HighlightStyle {
            font_weight: Some(gpui::FontWeight::BOLD),
            ..Default::default()
        };
        let italic = HighlightStyle {
            font_style: Some(gpui::FontStyle::Italic),
            ..Default::default()
        };
        let palette = [
            HighlightStyle::default(),
            color_style(gpui::red()),
            color_style(gpui::green()),
            color_style(gpui::blue()),
            bold,
            italic,
        ];

        // Deterministic xorshift64 fuzz across overlapping, nested, touching,
        // duplicate, empty, and out-of-range inputs.
        let mut seed = 0x5EED_CAFE_BABEu64;
        let mut next_u64 = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..200 {
            let total_start = (next_u64() % 12) as usize;
            let total_end = total_start + (next_u64() % 48) as usize;
            let total_range = total_start..total_end;
            let count = (next_u64() % 24) as usize;
            let mut input = Vec::with_capacity(count);
            for _ in 0..count {
                let a = (next_u64() % 64) as usize;
                let b = a + (next_u64() % 20) as usize;
                let style = palette[(next_u64() as usize) % palette.len()];
                input.push((a..b, style));
            }

            let expected = reference_unique_styles(&total_range, input.clone());
            let actual = unique_styles(&total_range, input);
            assert_eq!(actual, expected, "mismatch on fuzz case {case}");
        }
    }

    #[test]
    fn test_fast_char_boundary_matches_clip_offset() {
        let ascii = Rope::from("fn main() { println!(\"hello\"); }\n".repeat(40).as_str());
        let unicode = Rope::from(
            "// café 中文 🚀 emoji ✨\nlet text = \"你好世界🎉\";\n"
                .repeat(40)
                .as_str(),
        );

        for rope in [&ascii, &unicode] {
            let mut fast = FastCharBoundary::new(rope);
            for offset in 0..=(rope.len() + 8) {
                assert_eq!(
                    fast.clip(offset, Bias::Left),
                    rope.clip_offset(offset, Bias::Left),
                    "Bias::Left mismatch at offset {offset}"
                );
                assert_eq!(
                    fast.clip(offset, Bias::Right),
                    rope.clip_offset(offset, Bias::Right),
                    "Bias::Right mismatch at offset {offset}"
                );
            }
            // Reverse order exercises backward chunk switches.
            for offset in (0..=(rope.len() + 8)).rev() {
                assert_eq!(
                    fast.clip(offset, Bias::Left),
                    rope.clip_offset(offset, Bias::Left)
                );
            }
        }
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_styles_cache_handles_theme_switch_edits_and_injections() {
        struct CustomResolver;
        impl gpui_base::input::HighlightStyleResolver for CustomResolver {
            fn style(&self, name: &str) -> Option<HighlightStyle> {
                match name {
                    "keyword" => Some(color_style(gpui::red())),
                    "function" => Some(color_style(gpui::green())),
                    "string" => Some(color_style(gpui::blue())),
                    _ => None,
                }
            }
        }

        let source = "# Heading *italic*\n\n```rust\nfn alpha() { let s = \"hi\"; }\n```\n\n\
                      ```rust\nfn beta() { let t = \"yo\"; }\n```\n\n\
                      ```json\n{\"k\": \"v\"}\n```\n";
        let rope = Rope::from_str(source);
        let mut highlighter = SyntaxHighlighter::new("markdown");
        assert!(highlighter.update(None, &rope, None));

        let dark = HighlightTheme::default_dark();
        let light = HighlightTheme::default_light();
        let custom = CustomResolver;
        let full = 0..rope.len();

        // Populate cache with dark theme, then verify cache hit with dark,
        // light, and custom resolvers all match a fresh highlighter.
        let mut fresh = SyntaxHighlighter::new("markdown");
        assert!(fresh.update(None, &rope, None));

        let first_dark = highlighter.styles(&full, dark.as_ref());
        assert_eq!(first_dark, fresh.styles(&full, dark.as_ref()));
        assert_eq!(highlighter.styles(&full, dark.as_ref()), first_dark);
        assert_eq!(
            highlighter.styles(&full, light.as_ref()),
            fresh.styles(&full, light.as_ref())
        );
        assert_eq!(
            highlighter.styles(&full, &custom),
            fresh.styles(&full, &custom)
        );

        // Scrolling to a sub-range and back keeps exact results.
        let sub = source.find("```rust").unwrap()..source.find("```json").unwrap();
        assert_eq!(
            highlighter.styles(&sub, dark.as_ref()),
            fresh.styles(&sub, dark.as_ref())
        );
        assert_eq!(highlighter.styles(&full, dark.as_ref()), first_dark);

        // Editing invalidates cached captures immediately.
        let edited = source.replace("fn alpha()", "fn renamed_alpha()");
        let edited_rope = Rope::from_str(&edited);
        assert!(highlighter.update(None, &edited_rope, None));
        let mut fresh_edited = SyntaxHighlighter::new("markdown");
        assert!(fresh_edited.update(None, &edited_rope, None));
        assert_eq!(
            highlighter.styles(&(0..edited_rope.len()), dark.as_ref()),
            fresh_edited.styles(&(0..edited_rope.len()), dark.as_ref())
        );

        // `edit_tree` without reparse also invalidates cached captures.
        let stale_rope = Rope::from_str("# 你好世界\n");
        highlighter.edit_tree(None, &stale_rope);
        let stale_styles = highlighter.styles(&(0..stale_rope.len()), dark.as_ref());
        for (range, _) in &stale_styles {
            assert!(
                stale_rope.is_char_boundary(range.start) && stale_rope.is_char_boundary(range.end)
            );
        }
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_styles_cache_invalidates_after_deferred_injection_parse() {
        const DEFERRED: usize = MAX_DEFERRED_PARSES_PER_CALL + 16;
        const FENCE_COUNT: usize = MAX_NON_COMBINED_INJECTION_PARSES + DEFERRED;
        let markdown = (0..FENCE_COUNT)
            .map(|i| format!("```rust\nfn func_{i}() {{}}\n```\n"))
            .collect::<String>();
        let rope = Rope::from_str(&markdown);
        let mut highlighter = SyntaxHighlighter::new("markdown");
        assert!(highlighter.update(None, &rope, None));

        let theme = HighlightTheme::default_dark();
        let full = 0..markdown.len();

        // First call parses one batch of deferred layers; second call parses
        // the remaining batch and must invalidate the cached captures for `full`.
        let first = highlighter.styles(&full, theme.as_ref());
        let second = highlighter.styles(&full, theme.as_ref());
        assert_ne!(
            first, second,
            "second call parsing remaining deferred layers must not serve stale cached captures"
        );

        let last_fn = markdown
            .find(&format!("fn func_{}", FENCE_COUNT - 1))
            .unwrap();
        let keyword_color = theme.style("keyword").and_then(|s| s.color);
        assert!(second.iter().any(|(range, style)| {
            range.start <= last_fn && range.end >= last_fn + 2 && style.color == keyword_color
        }));
    }
    #[test]
    fn values_dropped_in_the_background_are_freed_on_another_thread() {
        struct ReportsDropThread(std::sync::mpsc::Sender<std::thread::ThreadId>);
        impl Drop for ReportsDropThread {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }

        let (sender, receiver) = std::sync::mpsc::channel();
        super::drop_in_background(ReportsDropThread(sender));
        let dropped_on = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_ne!(dropped_on, std::thread::current().id());
    }

    #[cfg(feature = "tree-sitter-languages")]
    fn apply_replacement_edit(source: &mut String, target: &str, replacement: &str) -> InputEdit {
        fn point_at(text: &str, offset: usize) -> Point {
            let before = &text[..offset];
            let row = before.matches('\n').count();
            let column = offset - before.rfind('\n').map_or(0, |ix| ix + 1);
            Point::new(row, column)
        }

        let start = source.find(target).expect("target should exist in source");
        let end = start + target.len();
        let new_source = format!("{}{}{}", &source[..start], replacement, &source[end..]);
        let new_end = start + replacement.len();
        let edit = InputEdit {
            start_byte: start,
            old_end_byte: end,
            new_end_byte: new_end,
            start_position: point_at(source, start),
            old_end_position: point_at(source, end),
            new_end_position: point_at(&new_source, new_end),
        };
        *source = new_source;
        edit
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_incremental_injection_patching_matches_fresh_parse_across_languages() {
        let theme = HighlightTheme::default_dark();
        let cases: &[(&str, &str, &[(&str, &str)])] = &[
            (
                "rust",
                "fn a() {\n    let x = 1; println!(\"hi {}\", x);\n    outer!(inner!(1 + 2));\n    foo(3);\n}\n",
                &[
                    // Same-line edit before macro (column shift)
                    ("let x = 1;", "let x = 100;"),
                    // Edit inside macro
                    ("\"hi {}\"", "\"hello {}\""),
                    // Edit at exact right boundary of macro token_tree
                    ("x);", "x) ;"),
                    // Create a new macro from a call
                    ("foo(3)", "foo!(3)"),
                    // Edit inside nested macro
                    ("1 + 2", "10 + 20"),
                    // Delete a macro back into a call
                    ("foo!(3)", "foo(3)"),
                ],
            ),
            (
                "markdown",
                "# Title\n\nPlain prose line.\n\n```rust\nfn one() {}\n```\n\nSome *italic* text.\n\n```\nfn untagged() {}\n```\n",
                &[
                    // Change fence language info string without touching body
                    ("```rust", "```python"),
                    // Add language to previously untagged fence
                    ("```\nfn untagged", "```rust\nfn untagged"),
                    // Remove language from fence
                    ("```python", "```"),
                    // Add markdown inline trigger to previously plain paragraph
                    ("Plain prose line.", "Plain `code` line."),
                    // Remove inline trigger from paragraph
                    ("Some *italic* text.", "Some italic text."),
                    // Edit inside fence body
                    ("fn untagged()", "fn tagged_fn()"),
                    // Add thematic_break frontmatter at start of document
                    ("# Title", "---\nkey: val\n---\n\n# Title"),
                    // Remove thematic_break frontmatter
                    ("---\nkey: val\n---\n\n", ""),
                ],
            ),
            (
                "javascript",
                "const a = 1;\n/** @param {number} x */\nfunction f(x) { return foo`body { color: red; }`; }\n",
                &[
                    // Edit outside any injection
                    ("const a = 1;", "const a = 42;"),
                    // Edit inside JSDoc
                    ("{number}", "{string}"),
                    // Break JSDoc into plain block comment
                    ("/**", "/*"),
                    // Restore JSDoc
                    ("/* @param", "/** @param"),
                    // Turn untagged template into CSS injection
                    ("foo`", "css`"),
                    // Switch CSS injection to SQL injection
                    ("css`", "sql`"),
                ],
            ),
            (
                "php",
                "<?php $x = 1; ?>\n<div><?php echo $x; ?></div>\n<?php\n/* note */\n$s = <<<HTML\n<b>hi</b>\nHTML;\n",
                &[
                    // Edit PHP outside HTML
                    ("$x = 1;", "$x = 2;"),
                    // Edit combined HTML
                    ("<div>", "<section>"),
                    ("</div>", "</section>"),
                    // Edit inside heredoc
                    ("<b>hi</b>", "<i>bye</i>"),
                ],
            ),
        ];

        for &(lang, initial, edits) in cases {
            let mut source = initial.to_string();
            let mut hl = SyntaxHighlighter::new(lang);
            assert!(hl.update(None, &Rope::from_str(&source), None));

            for &(target, replacement) in edits {
                let edit = apply_replacement_edit(&mut source, target, replacement);
                let rope = Rope::from_str(&source);
                assert!(hl.update(Some(edit), &rope, None));

                let mut fresh = SyntaxHighlighter::new(lang);
                assert!(fresh.update(None, &rope, None));
                assert_eq!(
                    hl.styles(&(0..rope.len()), theme.as_ref()),
                    fresh.styles(&(0..rope.len()), theme.as_ref()),
                    "{lang}: styles differ after replacing {target:?} with {replacement:?}"
                );
            }
        }
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_dirty_layer_persists_across_edit_tree_and_distant_update() {
        let mut source = String::from(
            "fn first() { println!(\"alpha\"); }\n\
             fn middle() { println!(\"beta\"); }\n\
             fn last() { println!(\"gamma\"); }\n",
        );
        let mut hl = SyntaxHighlighter::new("rust");
        assert!(hl.update(None, &Rope::from_str(&source), None));

        // Edit inside the first macro via `edit_tree` (no reparse yet, as on >256 KB
        // files or after a timed-out parse).
        let edit1 = apply_replacement_edit(&mut source, "\"alpha\"", "12345");
        let rope1 = Rope::from_str(&source);
        hl.edit_tree(Some(edit1), &rope1);

        // Now perform a distant edit inside the last macro and complete the parse.
        // The first macro must still be recognized as dirty and re-parsed.
        let edit2 = apply_replacement_edit(&mut source, "\"gamma\"", "\"omega\"");
        let rope2 = Rope::from_str(&source);
        assert!(hl.update(Some(edit2), &rope2, None));

        let theme = HighlightTheme::default_dark();
        let mut fresh = SyntaxHighlighter::new("rust");
        assert!(fresh.update(None, &rope2, None));
        assert_eq!(
            hl.styles(&(0..rope2.len()), theme.as_ref()),
            fresh.styles(&(0..rope2.len()), theme.as_ref()),
            "dirty layer from earlier `edit_tree` must be re-parsed on subsequent update"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_sync_budget_includes_layer_parse_time() {
        // 512 macros that take tens of milliseconds to parse from scratch.
        let source = (0..512)
            .map(|i| {
                format!(
                    "fn f_{i}(a: usize) {{ call_{i}!(let x = a + {i}; let y = x * 2; x + y); }}\n"
                )
            })
            .collect::<String>();
        let rope = Rope::from_str(&source);
        let mut hl = SyntaxHighlighter::new("rust");
        assert!(hl.update(None, &rope, None));
        let tree = hl.tree().cloned().unwrap();

        // Build fresh parse data with NO reusable old layers so every match must parse.
        let mut data = hl.injection_parse_data().unwrap();
        data.old_layers.clear();
        INJECTION_LAYER_PARSES.with(|parses| parses.set(0));
        let result = SyntaxHighlighter::compute_injection_layers(
            data,
            &tree,
            &rope,
            Some(INJECTION_PARSE_TIMEOUT),
            Some(Duration::from_micros(50)),
        );
        assert!(
            result.is_none(),
            "cold parse of 512 macros must abort once total time exceeds query_budget"
        );
        // Count the layers parsed rather than timing the pass: wall time on
        // shared CI runners varies too much for a millisecond bound.
        let parses = INJECTION_LAYER_PARSES.with(Cell::get);
        assert!(
            parses <= 8,
            "budget abort should stop parsing layers promptly, not parse all 512 (parsed {parses})"
        );
    }

    #[test]
    #[cfg(feature = "tree-sitter-languages")]
    fn test_deferred_prefix_index_serves_tail_cache_and_parses_on_scroll() {
        const DEFERRED: usize = 64;
        const FENCE_COUNT: usize = MAX_NON_COMBINED_INJECTION_PARSES + DEFERRED;
        let mut markdown = (0..FENCE_COUNT)
            .map(|i| format!("```rust\nfn func_{i}() {{}}\n```\n"))
            .collect::<String>();
        let tail_start = markdown.len();
        markdown.push_str("\n# Tail Heading\nPlain tail text.\n");

        let rope = Rope::from_str(&markdown);
        let mut hl = SyntaxHighlighter::new("markdown");
        assert!(hl.update(None, &rope, None));
        assert_eq!(hl.deferred_injections.lock().unwrap().len(), DEFERRED);

        let theme = HighlightTheme::default_dark();
        let tail = tail_start..markdown.len();

        // Styling the tail leaves all deferred entries intact and populates the cache.
        let tail_styles_1 = hl.styles(&tail, theme.as_ref());
        assert_eq!(hl.deferred_injections.lock().unwrap().len(), DEFERRED);
        let gen_after_tail = hl.generation.load(Ordering::Acquire);
        let tail_styles_2 = hl.styles(&tail, theme.as_ref());
        assert_eq!(tail_styles_1, tail_styles_2);
        assert_eq!(hl.generation.load(Ordering::Acquire), gen_after_tail);

        // Scrolling back onto the last deferred fence parses it via the prefix index.
        let last_fn = markdown
            .find(&format!("fn func_{}", FENCE_COUNT - 1))
            .unwrap();
        let fence_range = last_fn..(last_fn + 24).min(markdown.len());
        let fence_styles = hl.styles(&fence_range, theme.as_ref());
        assert_eq!(hl.deferred_injections.lock().unwrap().len(), DEFERRED - 1);
        let keyword_color = theme.style("keyword").and_then(|s| s.color);
        assert!(fence_styles.iter().any(|(range, style)| {
            range.start <= last_fn && range.end >= last_fn + 2 && style.color == keyword_color
        }));
    }
}
