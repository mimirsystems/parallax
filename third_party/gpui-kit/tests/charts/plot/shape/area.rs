#[cfg(test)]
mod tests {
    use super::*;

    use gpui::point;

    #[test]
    fn baseline_span_follows_the_drawn_points() {
        // The first and last datum have no y: the path skips them, so the
        // baseline closes under the middle points instead of the raw data.
        let data = [(0., None), (10., Some(50.)), (20., Some(30.)), (30., None)];
        let (points, span) = project_area(
            &data,
            &|datum| Some(datum.0),
            &|datum| datum.1,
            point(px(0.), px(0.)),
        );

        assert_eq!(
            points,
            vec![point(px(10.), px(50.)), point(px(20.), px(30.))]
        );
        assert_eq!(span, Some((px(10.), px(20.))));

        // Nothing drawn: there is no baseline to close.
        let (points, span) =
            project_area(&data, &|_| None, &|datum| datum.1, point(px(0.), px(0.)));
        assert!(points.is_empty());
        assert_eq!(span, None);
    }
}
