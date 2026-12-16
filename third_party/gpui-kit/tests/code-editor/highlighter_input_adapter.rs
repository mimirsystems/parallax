#[cfg(test)]
mod tests {
    use super::*;

    /// The fold ranges of `source` parsed as `language`, as `(start_line, end_line)`.
    fn fold_spans(language: &str, source: &str) -> Vec<(usize, usize)> {
        let text = Rope::from(source);
        let mut highlighter = SyntaxHighlighter::new(language);
        highlighter.update(None, &text, None);
        let tree = highlighter
            .tree()
            .expect("the highlighter parsed the source");
        extract_fold_ranges(tree, &text)
            .iter()
            .map(|range| (range.start_line, range.end_line))
            .collect()
    }

    #[test]
    fn statement_without_brackets_hides_its_last_line() {
        // `WHERE id = 1;` is the last row of the statement and of the WHERE clause,
        // so both folds hide it.
        assert_eq!(
            fold_spans("sql", "SELECT id\nFROM users\nWHERE id = 1;\n"),
            [(0, 3), (1, 3)]
        );
    }

    #[test]
    fn statement_ending_on_the_last_text_line_still_folds() {
        assert_eq!(
            fold_spans("sql", "SELECT 1\nFROM t\nWHERE a = 1"),
            [(0, 3), (1, 3)]
        );
    }

    #[test]
    fn closing_bracket_line_stays_visible() {
        assert_eq!(
            fold_spans("json", "{\n  \"a\": 1,\n  \"b\": 2\n}"),
            [(0, 3)]
        );
        assert_eq!(
            fold_spans("rust", "fn main() {\n    let x = 1;\n}\n"),
            [(0, 2)]
        );
    }

    #[test]
    fn code_after_the_node_on_its_last_line_stays_visible() {
        // The statement ends with `;` on row 2, and `SELECT 3` follows it there.
        assert_eq!(
            fold_spans("sql", "SELECT 1\nFROM t\nWHERE a = 1; SELECT 3\n"),
            [(0, 2)]
        );
    }

    #[test]
    fn separators_and_comments_after_the_node_do_not_count_as_code() {
        assert_eq!(
            fold_spans("sql", "SELECT id\nFROM users\nWHERE id = 1; -- done\n"),
            [(0, 3), (1, 3)]
        );
    }

    #[test]
    fn two_line_node_folds_its_last_line() {
        assert_eq!(fold_spans("sql", "SELECT id\nFROM users;\n"), [(0, 2)]);
    }

    #[test]
    fn one_line_node_is_not_a_fold() {
        assert!(fold_spans("sql", "SELECT 1;\n").is_empty());
    }

    #[cfg(feature = "tree-sitter-markdown")]
    #[test]
    fn section_fold_keeps_the_next_heading_visible() {
        // The `## Test` section ends at column 0 of `## Next Week` (row 4).
        assert_eq!(
            fold_spans(
                "markdown",
                "## Test\n\n### Level 3\n\n## Next Week\n\n### Thursday\n"
            ),
            [(0, 4), (2, 4), (4, 7)]
        );
    }

    // The first-parse timings, through the real editor: a harness rendering
    // the component `Editor` (which installs this adapter) on a test window,
    // with fold candidates as the observable — they are read from the syntax
    // tree, so they exist exactly when a parse has landed, synchronously or
    // from the background.
    #[cfg(feature = "tree-sitter-c")]
    mod first_parse {
        use gpui::{
            AppContext as _, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext,
            VisualTestContext, Window, div,
        };

        use crate::input::{Editor, EditorState};

        struct Harness {
            state: Entity<EditorState>,
        }

        impl Render for Harness {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div().size_full().child(Editor::new(&self.state))
            }
        }

        /// An editor for `text` with the C grammar and folding on, in a test
        /// window that renders it.
        fn editor<'a>(
            cx: &'a mut TestAppContext,
            text: String,
        ) -> (Entity<EditorState>, &'a mut VisualTestContext) {
            cx.update(crate::init);
            let (harness, cx) = cx.add_window_view(move |window, cx| {
                let state = cx.new(|cx| {
                    EditorState::new(window, cx)
                        .language("c")
                        .folding(true)
                        .default_value(text)
                });
                Harness { state }
            });
            let state = cx.update(|_, cx| harness.read(cx).state.clone());
            (state, cx)
        }

        /// `count` three-line C functions, each one foldable node.  1,100 of
        /// them (~42 KB) parse in ~5 ms, inside the first-parse budget but
        /// past the 2 ms edit budget; 6,300 (~240 KB, under the 256 KB
        /// sync-parse size cap) parse for well past the first-parse budget
        /// even on a fast machine.
        fn functions(count: usize) -> String {
            (0..count)
                .map(|i| format!("int f_{i}(int x) {{\n    return x + {i};\n}}\n"))
                .collect()
        }

        #[gpui::test]
        fn initial_folds_apply_to_small_and_background_parsed_files(cx: &mut TestAppContext) {
            // The larger file exceeds the synchronous parse size cap.
            for count in [3, 10_000] {
                let (editor, cx) = editor(cx, String::new());
                cx.update(|window, cx| {
                    editor.update(cx, |state, cx| {
                        state.set_value(functions(count), window, cx);
                        state.set_initial_folded_lines([3], cx);
                    });
                    window.draw(cx).clear(cx);
                });
                cx.cx.run_until_parked();
                cx.update(|_, cx| {
                    let map = editor.read(cx).display_map();
                    assert!(map.is_folded_at(3));
                    assert!(!map.is_folded_at(0));
                });
            }
        }

        /// A file within the first-parse budget is parsed in the first drawn
        /// frame: its folds are known without any background work, so the
        /// first frame is highlighted and shows no flash of plain text.
        #[gpui::test]
        fn a_file_within_the_first_parse_budget_parses_in_the_first_frame(cx: &mut TestAppContext) {
            let (editor, cx) = editor(cx, functions(1100));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let folds = cx.update(|_, cx| editor.read(cx).fold_candidates().to_vec());
            assert!(
                !folds.is_empty(),
                "the sync parse completed in the first frame"
            );
        }

        /// A file past the budget starts its background parse immediately:
        /// the tree (and the folds) land as soon as the background executor
        /// runs, without waiting out the 150 ms edit debounce.  The clock is
        /// never advanced, so a parse parked on the debounce timer cannot
        /// land and the test fails.
        #[gpui::test]
        fn a_first_background_parse_does_not_wait_for_the_edit_debounce(cx: &mut TestAppContext) {
            let (editor, cx) = editor(cx, functions(6300));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.cx.run_until_parked();

            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.cx.run_until_parked();
            let folds = cx.update(|_, cx| editor.read(cx).fold_candidates().to_vec());
            assert!(
                !folds.is_empty(),
                "the background parse landed without the debounce"
            );
        }
    }

    #[cfg(feature = "tree-sitter-rust")]
    #[gpui::test]
    fn large_file_rapid_edits_coalesce_and_match_fresh_parse_after_debounce(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, IntoElement, ParentElement, Render, Styled, Window, div};
        use gpui_base::input::Point as BasePoint;

        use crate::highlighter::HighlightTheme;
        use crate::input::Editor;

        struct Harness {
            state: gpui::Entity<EditorState>,
        }
        impl Render for Harness {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div().size_full().child(Editor::new(&self.state))
            }
        }

        cx.update(crate::init);
        let (harness, cx) = cx.add_window_view(|window, cx| {
            let state = cx.new(|cx| EditorState::new(window, cx));
            Harness { state }
        });
        let state = cx.update(|_, cx| harness.read(cx).state.clone());

        // > 256 KB Rust file with 600+ macros so edits go through `edit_tree` +
        // debounced `finish_update`.
        let mut source = String::from("fn head() { println!(\"before\"); }\n");
        for i in 0..5000 {
            source.push_str(&format!(
                "fn f_{i}(v: usize) {{ println!(\"item {{}} -> {{}}\", {i}, v + {i}); }}\n"
            ));
        }
        assert!(source.len() > SYNC_PARSE_MAX_BYTES);

        let mut adapter = TreeSitterInputHighlighter::new("rust");
        let initial_rope = Rope::from_str(&source);
        cx.update(|window, cx| {
            state.update(cx, |_, cx| {
                adapter.update(None, &initial_rope, false, window, cx);
            });
        });
        cx.cx.run_until_parked();

        // Rapid edits inside the first macro before the debounce window fires.
        for (target, replacement) in [("\"before\"", "\"mid\""), ("\"mid\"", "987654")] {
            let start = source.find(target).unwrap();
            let old_end = start + target.len();
            let new_end = start + replacement.len();
            source.replace_range(start..old_end, replacement);
            let edit = BaseInputEdit {
                start_byte: start,
                old_end_byte: old_end,
                new_end_byte: new_end,
                start_position: BasePoint::new(0, start),
                old_end_position: BasePoint::new(0, old_end),
                new_end_position: BasePoint::new(0, new_end),
            };
            let rope = Rope::from_str(&source);
            cx.update(|window, cx| {
                state.update(cx, |_, cx| {
                    adapter.update(Some(edit), &rope, false, window, cx);
                });
            });
        }

        // Advance past the debounce timer and let the background parse settle.
        cx.background_executor.advance_clock(PARSE_DEBOUNCE);
        cx.cx.run_until_parked();

        let final_rope = Rope::from_str(&source);
        let mut fresh = SyntaxHighlighter::new("rust");
        assert!(fresh.update(None, &final_rope, None));
        let theme = HighlightTheme::default_dark();
        let head_end = source.find('\n').unwrap() + 1;
        assert_eq!(
            adapter.styles(&(0..head_end), theme.as_ref()),
            fresh.styles(&(0..head_end), theme.as_ref()),
            "debounced background parse must highlight the edited macro identically to a fresh parse"
        );
    }
}
