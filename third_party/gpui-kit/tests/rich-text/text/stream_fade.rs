#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_prefix_spans_chunk_boundaries() {
        assert_eq!(
            common_prefix_len(["ab", "cd"].into_iter(), ["abc", "d"].into_iter()),
            4
        );
        assert_eq!(
            common_prefix_len(["ab", "cd"].into_iter(), ["abc", "x"].into_iter()),
            3
        );
        assert_eq!(
            common_prefix_len(["", "ab"].into_iter(), ["a", "", "b", "c"].into_iter()),
            2
        );
        assert_eq!(common_prefix_len(["ab"].into_iter(), [].into_iter()), 0);
    }

    #[test]
    fn fade_units_are_words_with_their_trailing_space() {
        let text = ["hello", " one two", "  three"];
        assert_eq!(
            fade_units(text.into_iter(), 5, 20),
            vec![5..10, 10..15, 15..20]
        );
        // A unit that is only whitespace joins the word after it.
        assert_eq!(fade_units(["a  b"].into_iter(), 1, 4), vec![1..4]);
        assert_eq!(
            fade_units(["abc"].into_iter(), 3, 3),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn fade_units_split_cjk_by_character() {
        assert_eq!(
            fade_units(["你好，世界 ok"].into_iter(), 0, 18),
            vec![0..3, 3..6, 6..9, 9..12, 12..16, 16..18]
        );
        // Latin before CJK starts a unit at the script change.
        assert_eq!(fade_units(["ab中"].into_iter(), 0, 5), vec![0..2, 2..5]);
    }

    #[test]
    fn stagger_holds_while_the_update_lights_up_within_one_fade() {
        let motion = TextViewMotion::default()
            .with_stream_fade(Duration::from_millis(600))
            .with_stream_fade_stagger(Duration::from_millis(100));
        assert_eq!(motion.stagger_step(0), Duration::ZERO);
        assert_eq!(motion.stagger_step(1), Duration::ZERO);
        assert_eq!(motion.stagger_step(3), Duration::from_millis(100));
        // The 7th word starts at 600 ms, exactly one fade in -- still the stagger as asked.
        assert_eq!(motion.stagger_step(7), Duration::from_millis(100));
    }

    #[test]
    fn stagger_compresses_so_the_last_word_starts_within_one_fade() {
        let motion = TextViewMotion::default()
            .with_stream_fade(Duration::from_millis(600))
            .with_stream_fade_stagger(Duration::from_millis(100));
        // Past the threshold, the step shrinks to stream_fade / (words - 1) so the last word
        // still starts within one fade instead of collapsing to a single chunk.
        let step_8 = motion.stagger_step(8);
        assert_eq!(step_8, Duration::from_millis(600) / 7);
        assert!(step_8 * 7 <= Duration::from_millis(600));
        assert_eq!(motion.stagger_step(31), Duration::from_millis(20));
        assert_eq!(motion.stagger_step(201), Duration::from_millis(3));

        // Even a 2-word update clamps if the requested stagger exceeds stream_fade.
        let wide = TextViewMotion::default()
            .with_stream_fade(Duration::from_millis(500))
            .with_stream_fade_stagger(Duration::from_millis(600));
        assert_eq!(wide.stagger_step(2), Duration::from_millis(500));

        // Without a stagger or without a fade nothing changes.
        let plain = TextViewMotion::default().with_stream_fade(Duration::from_millis(600));
        assert_eq!(plain.stagger_step(200), Duration::ZERO);
        let zero_fade =
            TextViewMotion::default().with_stream_fade_stagger(Duration::from_millis(100));
        assert_eq!(zero_fade.stagger_step(10), Duration::ZERO);
    }

    #[test]
    fn prefix_never_splits_a_character() {
        // "中" and "串" share their first UTF-8 byte.
        let new = "a中";
        let old = "a串";
        let prefix = common_prefix_len([new].into_iter(), [old].into_iter());
        assert!(prefix > 1 && !new.is_char_boundary(prefix));
        assert_eq!(floor_char_boundary([new].into_iter(), prefix), 1);
        assert_eq!(floor_char_boundary(["a", "中"].into_iter(), 4), 4);
    }
}
