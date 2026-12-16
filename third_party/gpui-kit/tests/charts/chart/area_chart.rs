#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::AreaChart;
    use crate::plot::scale::Scale;

    fn bounds() -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(100.), px(50.)))
    }

    fn chart(data: Vec<f64>) -> AreaChart<(usize, f64), String, f64> {
        AreaChart::new(data.into_iter().enumerate())
            .x(|(i, _)| i.to_string())
            .y(|(_, v)| *v)
            .x_axis(false)
    }

    #[test]
    fn test_point_count_fills_the_leading_part() {
        let (x, _, _) = chart(vec![1., 2., 3.])
            .point_count(5)
            .scales(bounds())
            .unwrap();
        assert_eq!(x.tick(&"0".to_string()), Some(0.));
        assert_eq!(x.tick(&"2".to_string()), Some(50.));

        let (x, _, _) = chart(vec![1., 2., 3.])
            .point_count(2)
            .scales(bounds())
            .unwrap();
        assert_eq!(x.tick(&"2".to_string()), Some(100.));
    }

    #[test]
    fn test_y_domain_replaces_the_fit_from_zero() {
        let (_, y, _) = chart(vec![10., 20.])
            .y_domain(10., 20.)
            .scales(bounds())
            .unwrap();
        assert_eq!(y.tick(&10.), Some(50.));
        assert_eq!(y.tick(&20.), Some(10.));

        let (_, y, _) = chart(vec![10., 20.]).scales(bounds()).unwrap();
        assert_eq!(y.tick(&0.), Some(50.));
        assert_eq!(y.tick(&20.), Some(10.));
    }
}
