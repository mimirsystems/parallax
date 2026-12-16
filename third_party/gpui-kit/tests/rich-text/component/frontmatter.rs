#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_mapping_as_metadata() {
        let frontmatter = parse_frontmatter(
            "name: gpui-component-dev\ndescription: Contributing to `crates/ui`.",
        )
        .expect("frontmatter mapping");

        assert_eq!(frontmatter.entries.len(), 2);
        assert_eq!(frontmatter.entries[0].key.as_ref(), "name");
        assert_eq!(frontmatter.entries[0].value.as_ref(), "gpui-component-dev");
        assert_eq!(
            frontmatter.entries[1].value.as_ref(),
            "Contributing to `crates/ui`."
        );
    }

    #[test]
    fn parses_block_scalars() {
        let frontmatter = parse_frontmatter(
            "description: >-\n  First line\n  second line.\nnotes: |-\n  # literal content\n\n  second line",
        )
        .expect("frontmatter mapping");

        assert_eq!(
            frontmatter.entries[0].value.as_ref(),
            "First line second line."
        );
        assert_eq!(
            frontmatter.entries[1].value.as_ref(),
            "# literal content\n\nsecond line"
        );
    }

    #[test]
    fn preserves_blank_lines_in_folded_scalars() {
        let frontmatter =
            parse_frontmatter("description: >-\n  First paragraph.\n\n  Second paragraph.")
                .expect("frontmatter mapping");

        assert_eq!(
            frontmatter.entries[0].value.as_ref(),
            "First paragraph.\nSecond paragraph."
        );
    }

    #[test]
    fn preserves_indented_hashes_in_folded_scalars() {
        let frontmatter =
            parse_frontmatter("description: >-\n  First line\n  # not a comment\n  last line")
                .expect("frontmatter mapping");

        assert_eq!(
            frontmatter.entries[0].value.as_ref(),
            "First line # not a comment last line"
        );
    }

    #[test]
    fn rejects_nested_mappings() {
        assert!(parse_frontmatter("config:\n  theme: dark").is_none());
    }

    #[test]
    fn rejects_non_mapping_yaml() {
        assert!(parse_frontmatter("- name: example").is_none());
    }

    #[test]
    fn preserves_literal_scalar_whitespace() {
        let parsed = parse_frontmatter("notes: |-\n\n  first  \n    indented\n    \n  last\n\n")
            .expect("literal scalar");
        assert_eq!(
            parsed.entries[0].value.as_ref(),
            "\nfirst  \n  indented\n  \nlast"
        );
    }

    #[test]
    fn rejects_unsupported_scalar_syntax() {
        for source in [
            "title: Hello # comment",
            "title: \"Hello\\nworld\"",
            "title: 'Hello'",
            "tags: [one, two]",
            "config: {theme: dark}",
            "value: &anchor hello",
            "value: *anchor",
            "value: !!str hello",
            "value: a: b",
            "notes: >-\n  first\n    indented\n  last",
            "notes: |-\n    first\n  invalid indentation",
            "notes: |2-\n  text",
            "notes: |\n  text",
            "notes: >+\n  text",
        ] {
            assert!(parse_frontmatter(source).is_none(), "{source:?}");
        }
    }

    #[test]
    fn preserves_plain_scalar_punctuation() {
        let parsed = parse_frontmatter("url: https://example.com/#section\nvalue: -42")
            .expect("plain values");
        assert_eq!(
            parsed.entries[0].value.as_ref(),
            "https://example.com/#section"
        );
        assert_eq!(parsed.entries[1].value.as_ref(), "-42");
    }
}
