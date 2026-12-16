#[cfg(test)]
mod tests {
    use gpui::{Hsla, px};

    use super::*;

    fn labels() -> Vec<AxisText> {
        vec![
            AxisText::new("a", px(10.), Hsla::default()),
            AxisText::new("b", px(20.), Hsla::default()).align(TextAlign::Right),
        ]
    }

    fn origins(texts: Vec<Text>) -> Vec<(SharedString, Point<Pixels>)> {
        texts.into_iter().map(|t| (t.text, t.origin)).collect()
    }

    #[test]
    fn builder_order_does_not_move_labels() {
        let labels_first = PlotAxis::new()
            .x_label(labels())
            .x(px(50.))
            .x_label_side(AxisLabelSide::Start)
            .y_label(labels())
            .y(px(30.))
            .y_label_side(AxisLabelSide::Start);
        let labels_last = PlotAxis::new()
            .x_label_side(AxisLabelSide::Start)
            .x(px(50.))
            .x_label(labels())
            .y_label_side(AxisLabelSide::Start)
            .y(px(30.))
            .y_label(labels());

        assert_eq!(
            origins(labels_first.x_texts(px(50.))),
            origins(labels_last.x_texts(px(50.)))
        );
        assert_eq!(
            origins(labels_first.y_texts(px(30.))),
            origins(labels_last.y_texts(px(30.)))
        );
        // The side set after the labels still applies to them.
        assert_eq!(
            labels_first.x_texts(px(50.))[0].origin.y,
            px(50. - TEXT_GAP - TEXT_HEIGHT)
        );
    }

    #[test]
    fn axis_gutter_fits_default_labels() {
        assert_eq!(axis_gutter(px(TEXT_SIZE)), 18.);
    }
}
