#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_name() {
        assert_eq!(Language::Plain.name(), "text");
        assert_eq!(Language::Json.name(), "json");

        #[cfg(feature = "tree-sitter-markdown")]
        {
            assert_eq!(Language::MarkdownInline.name(), "markdown_inline");
            assert_eq!(Language::Markdown.name(), "markdown");
        }

        #[cfg(feature = "tree-sitter-yaml")]
        assert_eq!(Language::Yaml.name(), "yaml");
        #[cfg(feature = "tree-sitter-rust")]
        assert_eq!(Language::Rust.name(), "rust");
        #[cfg(feature = "tree-sitter-go")]
        assert_eq!(Language::Go.name(), "go");
        #[cfg(all(feature = "tree-sitter-c", not(target_family = "wasm")))]
        assert_eq!(Language::C.name(), "c");
        #[cfg(all(feature = "tree-sitter-cpp", not(target_family = "wasm")))]
        assert_eq!(Language::Cpp.name(), "cpp");
        #[cfg(all(feature = "tree-sitter-sql", not(target_family = "wasm")))]
        assert_eq!(Language::Sql.name(), "sql");
        #[cfg(feature = "tree-sitter-javascript")]
        assert_eq!(Language::JavaScript.name(), "javascript");
        #[cfg(feature = "tree-sitter-zig")]
        assert_eq!(Language::Zig.name(), "zig");
        #[cfg(all(feature = "tree-sitter-csharp", not(target_family = "wasm")))]
        assert_eq!(Language::CSharp.name(), "csharp");
        #[cfg(feature = "tree-sitter-typescript")]
        assert_eq!(Language::TypeScript.name(), "typescript");
        #[cfg(feature = "tree-sitter-tsx")]
        assert_eq!(Language::Tsx.name(), "tsx");
        #[cfg(feature = "tree-sitter-diff")]
        assert_eq!(Language::Diff.name(), "diff");
        #[cfg(feature = "tree-sitter-elixir")]
        assert_eq!(Language::Elixir.name(), "elixir");
        #[cfg(feature = "tree-sitter-erb")]
        assert_eq!(Language::Erb.name(), "erb");
        #[cfg(feature = "tree-sitter-ejs")]
        assert_eq!(Language::Ejs.name(), "ejs");
    }

    /// The C++ highlight query chains tree-sitter-c's under the
    /// C++-specific rules: C first, so the C++-specific rules win where
    /// they overlap. Without the chain, every C-shaped construct
    /// (comments, strings, numbers, preprocessor lines, primitive types)
    /// opens unhighlighted, because tree-sitter-cpp's own query covers
    /// only the C++-specific nodes.
    #[test]
    #[cfg(all(feature = "tree-sitter-cpp", not(target_family = "wasm")))]
    fn test_cpp_highlights_query_chains_the_c_query() {
        let highlights = Language::Cpp.config().highlights;
        let c_query = tree_sitter_c::HIGHLIGHT_QUERY;
        let cpp_query = tree_sitter_cpp::HIGHLIGHT_QUERY;
        assert!(
            highlights.starts_with(c_query),
            "the C query comes first, so the C++-specific rules win where they overlap"
        );
        assert!(
            highlights.ends_with(cpp_query),
            "the C++-specific query is appended after the C one"
        );
    }

    /// TSX colours what TypeScript colours, and its JSX: its query used to be
    /// tree-sitter-typescript's alone, which names only TypeScript-specific
    /// nodes, so a component's keywords, strings and tags went uncoloured.
    #[test]
    #[cfg(feature = "tree-sitter-tsx")]
    fn test_tsx_highlights_its_code_and_jsx() {
        let config = Language::Tsx.config();
        let grammar = config.language.expect("a grammar");
        let query = tree_sitter::Query::new(&grammar, &config.highlights)
            .unwrap_or_else(|err| panic!("tsx highlights don't compile: {err}"));
        let code = "export function Card({ title }: { title: string }) {\n    return <div className=\"card\">{title}</div>;\n}\n";
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar).unwrap();
        let tree = parser.parse(code, None).unwrap();
        let mut cursor = tree_sitter::QueryCursor::new();
        let names = query.capture_names();
        let mut captured = std::collections::BTreeSet::new();
        let mut matches = cursor.matches(&query, tree.root_node(), code.as_bytes());
        use tree_sitter::StreamingIterator as _;
        while let Some(m) = matches.next() {
            for capture in m.captures() {
                captured.insert(names[capture.index as usize].to_string());
            }
        }
        for name in [
            "keyword",
            "string",
            "function",
            "type.builtin",
            "tag",
            "attribute",
        ] {
            assert!(captured.contains(name), "no {name} in {captured:?}");
        }
    }

    /// Swift, C#, Protocol Buffers and CMake used to be registered with
    /// empty highlights, so their files parsed but were never coloured.
    #[test]
    fn test_highlights_compile_for_grammars_that_had_none() {
        let languages = [
            #[cfg(all(feature = "tree-sitter-swift", not(target_family = "wasm")))]
            Language::Swift,
            #[cfg(all(feature = "tree-sitter-csharp", not(target_family = "wasm")))]
            Language::CSharp,
            #[cfg(feature = "tree-sitter-proto")]
            Language::Proto,
            #[cfg(all(feature = "tree-sitter-cmake", not(target_family = "wasm")))]
            Language::CMake,
        ];
        for language in languages {
            let config = language.config();
            let grammar = config.language.expect("a grammar");
            let query =
                tree_sitter::Query::new(&grammar, &config.highlights).unwrap_or_else(|err| {
                    panic!("{} highlights don't compile: {err}", language.name())
                });
            assert!(
                query.pattern_count() > 0,
                "{} has no highlights",
                language.name()
            );
        }
    }

    #[test]
    fn test_language_aliases_only_resolve_enabled_features() {
        assert_eq!(Language::from_name("text"), Some(Language::Plain));
        assert_eq!(Language::from_name("jsonc"), Some(Language::Json));
        assert_eq!(Language::from_name("unknown"), None);

        #[cfg(feature = "tree-sitter-rust")]
        assert_eq!(Language::from_name("rs"), Some(Language::Rust));
        #[cfg(not(feature = "tree-sitter-rust"))]
        assert_eq!(Language::from_name("rs"), None);

        #[cfg(feature = "tree-sitter-markdown")]
        assert_eq!(Language::from_name("md"), Some(Language::Markdown));
        #[cfg(not(feature = "tree-sitter-markdown"))]
        assert_eq!(Language::from_name("md"), None);

        #[cfg(feature = "tree-sitter-typescript")]
        assert_eq!(Language::from_name("ts"), Some(Language::TypeScript));
        #[cfg(not(feature = "tree-sitter-typescript"))]
        assert_eq!(Language::from_name("ts"), None);

        assert_eq!(Language::from_str("unknown"), Language::Plain);
    }

    #[test]
    fn test_every_language_query_compiles() {
        let failures: Vec<String> = Language::all()
            .filter_map(|language| {
                let config = language.config();
                let grammar = config.language?;
                let source = format!(
                    "{}{}{}",
                    config.injections, config.locals, config.highlights
                );
                let err = tree_sitter::Query::new(&grammar, &source).err()?;
                Some(format!("{}: {err}", language.name()))
            })
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
