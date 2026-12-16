#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arc_default() {
        let arc = Arc::default();
        assert_eq!(arc.inner_radius, 0.);
        assert_eq!(arc.outer_radius, 0.);
    }

    #[test]
    fn test_arc_builder() {
        let arc = Arc::new().inner_radius(10.).outer_radius(20.);

        assert_eq!(arc.inner_radius, 10.);
        assert_eq!(arc.outer_radius, 20.);
    }

    #[test]
    fn test_arc_centroid() {
        let arc = Arc::new().inner_radius(10.).outer_radius(20.);

        let arc_data = ArcData {
            data: &(),
            index: 0,
            value: 1.,
            start_angle: 0.,
            end_angle: PI,
            pad_angle: 0.,
        };

        let centroid = arc.centroid(&arc_data);
        let expected_radius = (10. + 20.) / 2.;
        let expected_angle = (0. + PI - 2. * HALF_PI) / 2.;

        assert_eq!(centroid.x, expected_radius * expected_angle.cos());
        assert_eq!(centroid.y, expected_radius * expected_angle.sin());
    }

    #[test]
    fn test_arc_contains() {
        use gpui::{point, px, size};

        // A 100x100 plot: center (50, 50). The right half, 12 to 6 o'clock.
        let arc = Arc::new().inner_radius(10.).outer_radius(40.);
        let right_half = ArcData {
            data: &(),
            index: 0,
            value: 1.,
            start_angle: 0.,
            end_angle: PI,
            pad_angle: 0.,
        };
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)));

        // 3 o'clock, between the radii.
        assert!(arc.contains(&right_half, point(80., 50.), &bounds));
        // 9 o'clock is the other half.
        assert!(!arc.contains(&right_half, point(20., 50.), &bounds));
        // Inside the hole and past the rim.
        assert!(!arc.contains(&right_half, point(55., 50.), &bounds));
        assert!(!arc.contains(&right_half, point(95., 50.), &bounds));
        // A wider arc reaches the same point.
        let wider = Arc::new().inner_radius(10.).outer_radius(50.);
        assert!(wider.contains(&right_half, point(95., 50.), &bounds));
        // 12 o'clock is the start of this arc, 6 o'clock the start of the next.
        assert!(arc.contains(&right_half, point(50., 20.), &bounds));
        assert!(!arc.contains(&right_half, point(50., 80.), &bounds));
    }
}
