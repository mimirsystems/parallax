#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::LineChart;
    use crate::plot::scale::Scale;

    #[test]
    fn test_f32_values_scale_like_f64() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(50.)));
        let chart: LineChart<(usize, f32), String, f32> =
            LineChart::new([2f32, 4.].into_iter().enumerate())
                .x(|(i, _)| i.to_string())
                .y(|(_, v)| *v)
                .x_axis(false);
        let (_, y, _) = chart.scales(bounds).unwrap();
        let y64 = LineChart::new([2f64, 4.].into_iter().enumerate())
            .x(|(i, _): &(usize, f64)| i.to_string())
            .y(|(_, v)| *v)
            .x_axis(false)
            .scales(bounds)
            .unwrap()
            .1;
        assert_eq!(y.tick(&4.), y64.tick(&4.));
        assert_eq!(y.tick(&0.), y64.tick(&0.));
    }

    /// A NaN or infinite value has no finite position on the scale: it is
    /// skipped instead of breaking the line's path.
    #[test]
    fn a_non_finite_value_has_no_position() {
        use crate::plot::scale::ScaleLinear;

        use super::finite_tick;

        let y = ScaleLinear::new([0., 20.], [100., 0.]);
        assert_eq!(finite_tick(&y, 10.), Some(50.));
        assert_eq!(finite_tick(&y, f64::NAN), None);
        assert_eq!(finite_tick(&y, f64::INFINITY), None);
        assert_eq!(finite_tick(&y, f64::NEG_INFINITY), None);
    }
}
