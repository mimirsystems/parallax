#[cfg(test)]
mod tests {
    use super::step_after_vertices;
    use gpui::{point, px};

    /// A step-after curve ends on its last point: the final turn is part of
    /// the curve, not skipped. Without it the last datum's value is never
    /// drawn, and a two-point curve is flat at the first value.
    #[test]
    fn step_after_vertices_reach_the_last_point() {
        assert!(step_after_vertices(&[]).is_empty());
        assert_eq!(
            step_after_vertices(&[point(px(0.), px(0.))]),
            vec![point(px(0.), px(0.))]
        );
        assert_eq!(
            step_after_vertices(&[point(px(0.), px(0.)), point(px(10.), px(5.))]),
            vec![
                point(px(0.), px(0.)),
                point(px(10.), px(0.)),
                point(px(10.), px(5.)),
            ]
        );
        assert_eq!(
            step_after_vertices(&[
                point(px(0.), px(0.)),
                point(px(10.), px(5.)),
                point(px(20.), px(1.)),
            ]),
            vec![
                point(px(0.), px(0.)),
                point(px(10.), px(0.)),
                point(px(10.), px(5.)),
                point(px(20.), px(5.)),
                point(px(20.), px(1.)),
            ]
        );
    }
}
