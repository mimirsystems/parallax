#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: PresentationOptions = PresentationOptions {
        inline_unit: Some(DiffInlineUnit::Word),
        inline_max_line_length: 1000,
        syntax_max_line_length: 1000,
    };

    #[test]
    fn language_detection_uses_filename() {
        for (name, language) in [
            ("src/main.RS", "rust"),
            ("src/components/App.jsx", "javascript"),
            ("C:\\src\\lib.hpp", "cpp"),
            ("build/CMakeLists.txt", "cmake"),
            ("build/Makefile", "make"),
            ("directory.rs/README", "text"),
            ("ts", "text"),
            ("notes.unknown", "text"),
        ] {
            assert_eq!(detected_language(name).as_str(), language);
        }
        let file = DiffFile::parse("--- a/notes\n+++ b/notes\n@@ -1 +1 @@\n-a\n+b\n")
            .unwrap()
            .remove(0);
        assert_eq!(file.language().as_str(), "text");
        assert_eq!(file.with_language("rust").language().as_str(), "rust");
    }

    #[test]
    fn inline_changes_merge_words_across_whitespace_and_skip_unrelated_lines() {
        let (old, new) = changed_runs(
            "let total = price * count;",
            "let total = cost * quantity;",
            DiffInlineUnit::Word,
        );
        assert_eq!(old, [12..17, 20..25]);
        assert_eq!(new, [12..16, 19..27]);
        let (old, new) = changed_runs("old value here", "new value here", DiffInlineUnit::Word);
        assert_eq!((old, new), (vec![0..3], vec![0..3]));
        let (old, new) = changed_runs("a b c", "a x y c", DiffInlineUnit::Word);
        assert_eq!(new, [2..5]);
        assert!(old.is_empty() || old == [2..3]);
        let (old, new) = changed_runs("colour", "color", DiffInlineUnit::Character);
        assert_eq!((old, new), (vec![4..5], vec![]));
        let (old, new) = changed_runs("alpha", "zzzzzzzzz", DiffInlineUnit::Word);
        assert!(old.is_empty() && new.is_empty());
    }

    #[test]
    fn inline_changes_cover_paired_lines_only() {
        let file = DiffFile::parse(
            "--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,3 @@\n-let total = price * count;\n same\n+let total = cost * count;\n+added\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let ranges = |side, ix| {
            let line = &file.lines(side)[ix];
            presentation
                .inline_changes(line, side, ix)
                .collect::<Vec<_>>()
        };
        // The deletion and the first addition are in different change runs,
        // so they are not paired.
        assert!(ranges(DiffSide::Original, 0).is_empty());
        let file = DiffFile::parse(
            "--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n-let total = price * count;\n+let total = cost * count;\n+added\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let ranges = |side, ix| {
            let line = &file.lines(side)[ix];
            presentation
                .inline_changes(line, side, ix)
                .collect::<Vec<_>>()
        };
        assert_eq!(ranges(DiffSide::Original, 0), [12..17]);
        assert_eq!(ranges(DiffSide::Modified, 0), [12..16]);
        assert!(ranges(DiffSide::Modified, 1).is_empty());
        let off = PresentationOptions {
            inline_unit: None,
            ..OPTIONS
        };
        let presentation =
            FilePresentation::prepare(&file, off, &mut SyntaxHighlighters::default(), None);
        assert_eq!(
            presentation
                .inline_changes(&file.lines(DiffSide::Original)[0], DiffSide::Original, 0)
                .count(),
            0
        );
    }

    #[test]
    fn an_application_highlighter_styles_each_hunk_side_on_its_own() {
        use std::sync::Mutex;

        struct NoTheme;
        impl HighlightStyleResolver for NoTheme {
            fn style(&self, _: &str) -> Option<HighlightStyle> {
                None
            }
        }

        let file = DiffFile::parse(
            "--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-let a = 1;\n+let a = 2;\n /* open\n@@ -10,2 +10,2 @@\n close */\n-let old = 0;\n+let new = 0;\n",
        )
        .unwrap()
        .remove(0);
        let bold = HighlightStyle {
            font_weight: Some(gpui::FontWeight::BOLD),
            ..Default::default()
        };
        let calls = Arc::new(Mutex::new(Vec::new()));
        let highlighter: DiffSyntaxHighlighter = Arc::new({
            let calls = calls.clone();
            move |language, text| {
                calls
                    .lock()
                    .unwrap()
                    .push((language.to_owned(), text.to_owned()));
                text.match_indices("let")
                    .map(|(ix, keyword)| (ix..ix + keyword.len(), bold))
                    .collect()
            }
        });
        let presentation = FilePresentation::prepare(
            &file,
            OPTIONS,
            &mut SyntaxHighlighters::default(),
            Some(&highlighter),
        );

        // Each side of each hunk alone, named by the file's language.
        let calls = std::mem::take(&mut *calls.lock().unwrap());
        assert_eq!(calls.len(), 4);
        assert!(calls.iter().all(|(language, _)| language == "rust"));
        assert!(
            calls
                .iter()
                .all(|(_, text)| !(text.contains("open") && text.contains("close")))
        );
        let styles = |presentation: &FilePresentation, side, ix| {
            presentation.syntax_highlights(&file.lines(side)[ix], side, ix, &NoTheme)
        };
        assert_eq!(styles(&presentation, DiffSide::Modified, 0), [(0..3, bold)]);
        assert_eq!(styles(&presentation, DiffSide::Original, 3), [(0..3, bold)]);
        assert!(styles(&presentation, DiffSide::Modified, 1).is_empty());

        let short = PresentationOptions {
            syntax_max_line_length: 5,
            ..OPTIONS
        };
        let presentation = FilePresentation::prepare(
            &file,
            short,
            &mut SyntaxHighlighters::default(),
            Some(&highlighter),
        );
        assert!(styles(&presentation, DiffSide::Modified, 0).is_empty());

        // `é` is two bytes, so 5..6 splits it: counted in characters, not bytes.
        let file =
            DiffFile::parse("--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-let é = 1;\n+let é = 2;\n")
                .unwrap()
                .remove(0);
        let split: DiffSyntaxHighlighter =
            Arc::new(move |_, _| vec![(0..3, bold), (5..6, bold), (4..6, bold)]);
        let presentation = FilePresentation::prepare(
            &file,
            OPTIONS,
            &mut SyntaxHighlighters::default(),
            Some(&split),
        );
        assert_eq!(
            presentation.syntax_highlights(
                &file.lines(DiffSide::Modified)[0],
                DiffSide::Modified,
                0,
                &NoTheme
            ),
            [(0..3, bold), (4..6, bold)]
        );
    }

    #[cfg(feature = "tree-sitter-rust")]
    #[test]
    fn syntax_is_parsed_per_hunk_and_respects_language_and_line_limit() {
        // Hunks are separated by unavailable source. Parsing their fragments
        // together would join `/* open` and `close */` into one comment.
        let file = DiffFile::parse(
            "--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-let a = 1;\n+let a = 2;\n /* open\n@@ -10,2 +10,2 @@\n close */\n-fn old() {}\n+fn new() {}\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let names = |presentation: &FilePresentation, ix: usize| {
            presentation.syntax[DiffSide::Modified as usize]
                .line(ix)
                .iter()
                .filter_map(|(_, paint)| match paint {
                    SyntaxPaint::Name(name) => Some(presentation.names[*name as usize].to_string()),
                    SyntaxPaint::Style(_) => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(names(&presentation, 0).iter().any(|name| name == "keyword"));
        assert!(
            !names(&presentation, 2)
                .iter()
                .any(|name| name.starts_with("comment"))
        );
        assert!(
            names(&presentation, 3)
                .iter()
                .any(|name| name == "function")
        );

        let short = PresentationOptions {
            syntax_max_line_length: 5,
            ..OPTIONS
        };
        let presentation =
            FilePresentation::prepare(&file, short, &mut SyntaxHighlighters::default(), None);
        assert!(names(&presentation, 0).is_empty());

        let as_text = file.with_language("text");
        let presentation =
            FilePresentation::prepare(&as_text, OPTIONS, &mut SyntaxHighlighters::default(), None);
        assert!(names(&presentation, 0).is_empty());
    }
}
