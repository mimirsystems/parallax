#[cfg(test)]
mod tests {
    use super::OtpInput;

    #[test]
    fn invalid_group_counts_are_safely_clamped() {
        assert_eq!(OtpInput::resolved_groups(6, 0), 1);
        assert_eq!(OtpInput::resolved_groups(6, 20), 6);
        assert_eq!(OtpInput::resolved_groups(0, 0), 1);
        assert_eq!(OtpInput::resolved_groups(5, 2), 2);
    }

    #[test]
    fn groups_split_the_digits_evenly() {
        assert_eq!(OtpInput::group_sizes(6, 2), [3, 3]);
        assert_eq!(OtpInput::group_sizes(6, 3), [2, 2, 2]);
        assert_eq!(OtpInput::group_sizes(5, 2), [3, 2]);
        // Fixed-size chunks left the trailing groups empty: 4 = 2 + 2 + 0.
        assert_eq!(OtpInput::group_sizes(4, 3), [2, 1, 1]);
        assert_eq!(OtpInput::group_sizes(6, 4), [2, 2, 1, 1]);

        for length in 1..=12 {
            for groups in 1..=length {
                let sizes = OtpInput::group_sizes(length, groups);
                assert_eq!(sizes.len(), groups);
                assert_eq!(sizes.iter().sum::<usize>(), length);
                let smallest = sizes.iter().min().copied().unwrap();
                let largest = sizes.iter().max().copied().unwrap();
                assert!(
                    smallest > 0 && largest - smallest <= 1,
                    "{length} digits in {groups} groups: {sizes:?}"
                );
            }
        }
    }
}
