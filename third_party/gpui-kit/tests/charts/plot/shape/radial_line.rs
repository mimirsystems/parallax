#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    use gpui::{Bounds, point, px};

    #[test]
    fn test_radial_line_points() {
        let data = vec![1., 1., 1., 1.];
        let line = RadialLine::new()
            .data(data)
            .angle(|_, i| Some(i as f32 * TAU / 4.))
            .radius(|v, _| Some(*v * 10.));

        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));
        let points = line.points(&bounds);

        // 4 points around the center (50, 50), at 12, 3, 6 and 9 o'clock.
        assert_eq!(points.len(), 4);
        let expected = [(50., 40.), (60., 50.), (50., 60.), (40., 50.)];
        for (p, (x, y)) in points.iter().zip(expected) {
            assert!((p.x.as_f32() - x).abs() < 1e-4);
            assert!((p.y.as_f32() - y).abs() < 1e-4);
        }
    }

    #[test]
    fn test_radial_line_path() {
        let data = vec![1., 2., 3.];
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));

        let line = RadialLine::new()
            .data(data.clone())
            .angle(|_, i| Some(i as f32 * TAU / 3.))
            .radius(|v, _| Some(*v * 10.));

        let (fill_path, stroke_path, dots) = line.path(&bounds);
        assert!(fill_path.is_none());
        assert!(stroke_path.is_some());
        assert!(dots.is_empty());

        let line = RadialLine::new()
            .data(data)
            .angle(|_, i| Some(i as f32 * TAU / 3.))
            .radius(|v, _| Some(*v * 10.))
            .closed()
            .fill(gpui::black())
            .dot();

        let (fill_path, stroke_path, dots) = line.path(&bounds);
        assert!(fill_path.is_some());
        assert!(stroke_path.is_some());
        assert_eq!(dots.len(), 3);
    }
}
