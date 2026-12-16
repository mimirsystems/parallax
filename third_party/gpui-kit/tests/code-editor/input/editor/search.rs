#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_navigates_and_preserves_replacement_position() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo FOO foo"));
        matcher.update_query("foo", true);
        assert_eq!(&*matcher.matched_ranges(), &[0..3, 4..7, 8..11]);
        assert_eq!(matcher.next(), Some(4..7));
        assert_eq!(matcher.next_back(), Some(0..3));

        matcher.set_current_match_index(2);
        matcher.begin_replacement();
        matcher.update(&Rope::from("foo FOO bar"));
        assert_eq!(matcher.current_match_index(), 1);
    }

    #[test]
    fn next_wraps_to_start() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from(".....aaaaa.....aaaaa.....aaaaa"));
        matcher.update_query("aaaaa", false);
        matcher.set_current_match_index(2);
        assert_eq!(matcher.next(), Some(5..10));
    }

    #[test]
    fn a_query_set_without_the_panel_keeps_the_session_active_until_closed() {
        let mut session = SearchSession::default();
        assert!(!session.is_active());

        session.open(false, true);
        assert!(session.is_active());
        session.close();
        assert!(!session.is_active());

        // A custom search UI never opens the panel; setting a query is what
        // turns the match highlights on, and closing turns them off again.
        session.activate();
        assert!(session.is_active());
        assert!(!session.open);
        session.close();
        assert!(!session.is_active());
    }

    #[test]
    fn identical_query_keeps_the_current_match() {
        let mut session = SearchSession::default();
        session.update_query("foo", true);
        session.matcher.update(&Rope::from("foo bar foo baz foo"));
        session.matcher.update_cursor_by_offset(12);
        assert_eq!(session.matcher.current_match_index(), 2);

        // Reopening Find and the styled search panel's initial query echo both
        // update the session with the same query. Neither should reset the
        // previously active occurrence.
        session.update_query("foo", true);

        assert_eq!(session.matcher.current_match_index(), 2);
        assert_eq!(session.matcher.label(), "3/3");
    }

    #[test]
    fn replacement_keeps_current_match_index_on_next_match() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo foo foo"));
        matcher.update_query("foo", true);
        assert_eq!(matcher.label(), "1/3");

        assert!(matcher.has_next_without_wrap());
        matcher.begin_replacement();
        matcher.update(&Rope::from("bar foo foo"));
        assert_eq!(matcher.current_match_index(), 0);
        assert_eq!(matcher.matched_ranges()[0], 4..7);
        assert_eq!(matcher.label(), "1/2");

        matcher.set_current_match_index(1);
        assert!(!matcher.has_next_without_wrap());
        matcher.set_current_match_index(0);
        matcher.begin_replacement();
        matcher.update(&Rope::from("bar foo bar"));
        assert_eq!(matcher.current_match_index(), 0);
        assert_eq!(matcher.matched_ranges()[0], 4..7);
        assert_eq!(matcher.label(), "1/1");
    }

    #[test]
    fn update_matches_clamps_current_match_index_while_replacing() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo foo foo"));
        matcher.update_query("foo", true);
        matcher.set_current_match_index(2);
        matcher.begin_replacement();

        matcher.update(&Rope::from("foo xoo foo"));

        assert_eq!(matcher.len(), 2);
        assert_eq!(matcher.current_match_index(), 1);
        assert_eq!(matcher.label(), "2/2");
    }

    fn whole_word_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from(text));
        matcher.update_query(query, false);
        matcher.set_whole_word(true);
        matcher.matched_ranges().as_ref().clone()
    }

    #[test]
    fn whole_word_filters_ascii_separators_digits_and_underscores() {
        assert_eq!(whole_word_ranges("cat catalog", "cat"), vec![0..3]);
        assert_eq!(whole_word_ranges("catalog cat", "cat"), vec![8..11]);
        assert_eq!(whole_word_ranges("cat, cat.", "cat"), vec![0..3, 5..8]);
        assert_eq!(whole_word_ranges("cat_2 cat2 cat", "cat"), vec![11..14]);
        assert_eq!(whole_word_ranges("2cat cat3 cat", "cat"), vec![10..13]);
    }

    #[test]
    fn whole_word_checks_whole_unicode_characters_on_both_sides() {
        let text = "caté écat cat 猫cat cat猫 cat";
        assert_eq!(whole_word_ranges(text, "cat"), vec![12..15, 30..33]);

        // The same boundaries hold when the query itself is non-ASCII.
        assert_eq!(whole_word_ranges("猫 猫猫 猫", "猫"), vec![0..3, 11..14]);
    }

    #[test]
    fn whole_word_keeps_later_valid_overlapping_match() {
        // "a-a-" overlaps itself. The first occurrence ends before a word
        // character, but the second is a whole word; filtering only the
        // non-overlapping scan would miss it.
        assert_eq!(whole_word_ranges("a-a-a-", "a-a-"), vec![2..6]);
    }

    #[test]
    fn whole_word_persists_across_query_edits_and_combines_with_case_mode() {
        let text = "Cat cat CAT catalog";
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from(text));
        matcher.update_query("cat", true);
        assert_eq!(matcher.len(), 4);
        matcher.set_whole_word(true);
        assert!(matcher.is_whole_word());
        assert_eq!(matcher.matched_ranges().as_ref(), &[0..3, 4..7, 8..11]);

        matcher.update_query("Cat", false);
        assert!(matcher.is_whole_word());
        assert_eq!(matcher.matched_ranges().as_ref(), &[0..3]);

        matcher.update_query("cat", true);
        assert_eq!(matcher.matched_ranges().as_ref(), &[0..3, 4..7, 8..11]);

        matcher.set_whole_word(false);
        assert_eq!(
            matcher.matched_ranges().as_ref(),
            &[0..3, 4..7, 8..11, 12..15]
        );
    }
}
