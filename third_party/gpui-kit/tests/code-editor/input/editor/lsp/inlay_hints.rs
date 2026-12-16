#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::{InlayHintLabelPart, Position};

    fn hint(line: u32, character: u32, label: &str, kind: Option<InlayHintKind>) -> InlayHint {
        InlayHint {
            position: Position::new(line, character),
            label: InlayHintLabel::String(label.into()),
            kind,
            text_edits: None,
            tooltip: None,
            padding_left: None,
            padding_right: None,
            data: None,
        }
    }

    fn inlay(offset: usize, label: &str, caret_before: bool) -> Inlay {
        Inlay {
            offset,
            label: label.to_string().into(),
            caret_before,
        }
    }

    #[test]
    fn test_inlays_from_response() {
        let text = Rope::from("let x = 1;\ndraw(10, 20)");
        let mut padded = hint(1, 5, "x:", Some(InlayHintKind::PARAMETER));
        padded.padding_right = Some(true);
        let mut parts = hint(0, 5, "", Some(InlayHintKind::TYPE));
        parts.label = InlayHintLabel::LabelParts(
            [": ", "i32"]
                .into_iter()
                .map(|value| InlayHintLabelPart {
                    value: value.into(),
                    ..Default::default()
                })
                .collect(),
        );

        assert_eq!(
            inlays_from_response(
                &text,
                vec![
                    padded,
                    hint(1, 9, "y:", Some(InlayHintKind::PARAMETER)),
                    parts,
                    hint(0, 5, "line\nbreak", None),
                    hint(0, 5, "p:", Some(InlayHintKind::PARAMETER)),
                ],
            ),
            vec![
                inlay(5, "p:", false),
                inlay(5, ": i32", true),
                inlay(5, "line break", true),
                inlay(16, "x: ", false),
                inlay(20, "y:", false),
            ]
        );
    }

    #[test]
    fn test_adjust_moves_hints_with_their_side() {
        let mut hints = InlayHints::default();
        hints.set(vec![inlay(5, ": i32", true), inlay(16, "x:", false)]);

        // Typing at a hint's offset goes on the side its caret is drawn.
        hints.adjust(&(5..5), 1);
        hints.adjust(&(17..17), 1);
        assert_eq!(
            hints.inlays,
            vec![inlay(6, ": i32", true), inlay(17, "x:", false)]
        );

        // Replacing text that ends at a hint moves it to the end of the new text,
        // and replacing text that starts at a hint leaves it in place.
        hints.adjust(&(2..6), 2);
        hints.adjust(&(17..19), 0);
        assert_eq!(
            hints.inlays,
            vec![inlay(4, ": i32", true), inlay(15, "x:", false)]
        );

        // A hint inside the replaced text goes away with it.
        hints.adjust(&(3..5), 0);
        assert_eq!(hints.inlays, vec![inlay(13, "x:", false)]);
    }

    #[test]
    fn test_adjust_keeps_hints_sorted() {
        let mut hints = InlayHints::default();
        hints.set(vec![inlay(3, ": i32", true), inlay(5, "x:", false)]);
        hints.adjust(&(3..5), 0);
        assert_eq!(
            hints.inlays,
            vec![inlay(3, "x:", false), inlay(3, ": i32", true)]
        );
    }
}
