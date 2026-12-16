#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::DiffSide;

    const MERGE: &str = "fn retry() {\n<<<<<<< HEAD\n    3\n=======\n    5\n>>>>>>> feature\n}\n";

    #[test]
    fn unchanged_files_show_every_line_once() {
        let file = DiffFile::unchanged("src/lib.rs", "one\r\ntwo\nlast");
        assert_eq!(file.status(), DiffFileStatus::Unchanged);
        assert!(!file.has_changes());
        assert_eq!(file.lines_count(DiffSide::Modified), 3);
        assert_eq!(file.lines_count(DiffSide::Original), 0);
        assert_eq!(
            file.text_for_lines(DiffSide::Modified, 1, 3),
            "one\r\ntwo\nlast"
        );
        assert!(DiffFile::unchanged("empty", "").pairs().is_empty());
    }

    #[test]
    fn excerpts_keep_each_parts_line_numbers() {
        let file = DiffFile::excerpts(
            "src/lib.rs",
            [
                (40, "fn a() {\n}\n"),
                (90, "fn b() {}"),
                (120, "fn c() {}\n"),
            ],
        );
        assert_eq!(file.status(), DiffFileStatus::Unchanged);
        let numbers: Vec<usize> = (0..file.lines_count(DiffSide::Modified))
            .map(|ix| file.line_number(DiffSide::Modified, ix))
            .collect();
        assert_eq!(numbers, [40, 41, 90, 120]);
        assert_eq!(file.line_index(DiffSide::Modified, 90), Some(2));
        assert_eq!(file.line_index(DiffSide::Modified, 60), None);
        // A part without a final newline does not swallow the next one.
        assert_eq!(
            file.text_for_lines(DiffSide::Modified, 90, 120),
            "fn b() {}\nfn c() {}\n"
        );
    }

    #[test]
    fn conflicts_keep_working_file_line_numbers() {
        let file = DiffFile::parse_conflicts("src/retry.rs", MERGE).unwrap();
        assert_eq!(file.status(), DiffFileStatus::Conflicted);
        let numbers = file
            .lines(DiffSide::Modified)
            .iter()
            .map(|line| line.line_number())
            .collect::<Vec<_>>();
        assert_eq!(numbers, [1, 3, 5, 7]);
        let conflict = &file.conflicts()[0];
        assert_eq!(conflict.lines(), 2..7);
        assert_eq!(conflict.current_lines(), 3..4);
        assert_eq!(conflict.incoming_lines(), 5..6);
        assert_eq!(conflict.base_lines(), None);
        assert_eq!(conflict.base_label(), None);
        assert_eq!(conflict.current_label().as_str(), "HEAD");
        assert_eq!(conflict.incoming_label().as_str(), "feature");
        assert_eq!(conflict.part(ConflictPart::Current), Some(1..2));
        assert_eq!(conflict.part(ConflictPart::Incoming), Some(2..3));
        assert_eq!(conflict.label(ConflictPart::Current).as_str(), "HEAD");
        assert_eq!(conflict.label(ConflictPart::Incoming).as_str(), "feature");
        assert_eq!(conflict.part_of(2), Some(ConflictPart::Incoming));
        assert!(file.pairs()[1].is_changed() && !file.pairs()[0].is_changed());
    }

    #[test]
    fn diff3_bases_and_malformed_markers() {
        let file = DiffFile::parse_conflicts(
            "a.txt",
            "<<<<<<< ours\na\n||||||| base\nb\n=======\nc\n>>>>>>> theirs\n",
        )
        .unwrap();
        let conflict = &file.conflicts()[0];
        assert_eq!(conflict.lines(), 1..8);
        assert_eq!(conflict.current_lines(), 2..3);
        assert_eq!(conflict.base_lines(), Some(4..5));
        assert_eq!(conflict.incoming_lines(), 6..7);
        assert_eq!(conflict.base_label().unwrap().as_str(), "base");
        assert_eq!(conflict.part(ConflictPart::Base), Some(1..2));
        assert_eq!(conflict.label(ConflictPart::Base).as_str(), "base");
        assert_eq!(conflict.kept(DiffConflictResolution::Both), [0..1, 2..3]);
        for text in [
            "<<<<<<< a\nx\n",
            "<<<<<<< a\n<<<<<<< b\n",
            ">>>>>>> stray\n",
        ] {
            let error = DiffFile::parse_conflicts("a.txt", text).err().unwrap();
            assert!(error.line() > 0);
        }
        let empty = DiffFile::parse_conflicts(
            "empty.txt",
            "<<<<<<< ours\n||||||| base\n=======\n>>>>>>> theirs\n",
        )
        .unwrap();
        let conflict = &empty.conflicts()[0];
        assert_eq!(conflict.lines(), 1..5);
        assert_eq!(conflict.current_lines(), 2..2);
        assert_eq!(conflict.base_lines(), Some(3..3));
        assert_eq!(conflict.incoming_lines(), 4..4);
        // A separator outside a conflict is ordinary text.
        assert!(DiffFile::parse_conflicts("a.md", "title\n=======\n").is_ok());
    }
}
