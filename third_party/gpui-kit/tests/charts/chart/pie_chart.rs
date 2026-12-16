#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    /// A cluster above the top bound is clamped before the gaps are enforced.
    /// Clamping the top-most label afterwards leaves it overlapping the next.
    #[test]
    fn labels_keep_their_gap_when_the_cluster_starts_above_the_top() {
        let layout = |y: f32| LabelLayout {
            arc_x: 0.,
            arc_y: y,
            label_x: 0.,
            y,
            text: "label".into(),
            line_color: gpui::hsla(0., 0., 0., 1.),
        };
        let (top, bottom) = (-45., 45.);
        let mut items = vec![layout(-50.), layout(-44.)];

        spread_labels(&mut items, top, bottom);

        assert_eq!(items[0].y, top);
        assert!(
            items[1].y - items[0].y >= TEXT_HEIGHT,
            "gap {} is smaller than {}",
            items[1].y - items[0].y,
            TEXT_HEIGHT
        );
        assert!(items[1].y <= bottom);
    }

    /// A chart left without an `outer_radius` lays its ring out at 40% of the
    /// height. Slices and hit-testing have to use that radius: reading the
    /// unset `outer_radius` field instead leaves every slice at zero, which
    /// paints nothing and matches no cursor.
    #[test]
    fn test_pie_chart_slice_radius_falls_back_to_the_ring() {
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(200.), px(200.)),
        };

        let chart = PieChart::new(vec![1f32, 3.]).value(|d| *d);
        let ring = chart.resolve_outer_radius(&bounds);
        assert_eq!(ring, 80.);
        assert_eq!(chart.get_outer_radius(&chart.arcs()[0], ring), ring);

        // An explicit radius, and a per-slice one, still win.
        let chart = PieChart::new(vec![1f32, 3.])
            .value(|d| *d)
            .outer_radius(50.);
        let ring = chart.resolve_outer_radius(&bounds);
        assert_eq!(ring, 50.);
        assert_eq!(chart.get_outer_radius(&chart.arcs()[0], ring), 50.);

        let chart = PieChart::new(vec![1f32, 3.])
            .value(|d| *d)
            .outer_radius_fn(|a| 10. + a.index as f32);
        let ring = chart.resolve_outer_radius(&bounds);
        let arcs = chart.arcs();
        assert_eq!(chart.get_outer_radius(&arcs[0], ring), 10.);
        assert_eq!(chart.get_outer_radius(&arcs[1], ring), 11.);
    }

    /// A ratio cuts the hole from the ring the chart actually lays out, so a
    /// donut keeps its proportions at any size.
    #[test]
    fn test_pie_chart_inner_radius_ratio_follows_the_ring() {
        let bounds = |height: f32| Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(300.), px(height)),
        };

        let chart = PieChart::new(vec![1f32, 3.])
            .value(|d| *d)
            .inner_radius_ratio(0.5);
        let arcs = chart.arcs();
        for height in [100., 250.] {
            let ring = chart.resolve_outer_radius(&bounds(height));
            assert_eq!(chart.get_inner_radius(&arcs[0], ring), ring * 0.5);
        }

        // Against an explicit outer radius, and clamped to the ring.
        let inner = |ratio: f32| {
            let chart = PieChart::new(vec![1f32])
                .value(|d| *d)
                .outer_radius(80.)
                .inner_radius_ratio(ratio);
            let ring = chart.resolve_outer_radius(&bounds(100.));
            let arcs = chart.arcs();
            chart.get_inner_radius(&arcs[0], ring)
        };
        assert_eq!(inner(0.25), 20.);
        assert_eq!(inner(1.5), 80.);
        assert_eq!(inner(-1.), 0.);
        assert_eq!(inner(f32::NAN), 0.);
    }

    /// `inner_radius` and `inner_radius_ratio` replace each other, and a
    /// per-slice function overrides both.
    #[test]
    fn test_pie_chart_inner_radius_last_setting_applies() {
        let ring = 100.;
        let fixed_after_ratio = PieChart::new(vec![1f32])
            .value(|d| *d)
            .inner_radius_ratio(0.5)
            .inner_radius(30.);
        let arc = &fixed_after_ratio.arcs()[0];
        assert_eq!(fixed_after_ratio.get_inner_radius(arc, ring), 30.);

        let ratio_after_fixed = PieChart::new(vec![1f32])
            .value(|d| *d)
            .inner_radius(30.)
            .inner_radius_ratio(0.5);
        let arc = &ratio_after_fixed.arcs()[0];
        assert_eq!(ratio_after_fixed.get_inner_radius(arc, ring), 50.);

        let per_slice = PieChart::new(vec![1f32])
            .value(|d| *d)
            .inner_radius_ratio(0.5)
            .inner_radius_fn(|_| 12.);
        let arc = &per_slice.arcs()[0];
        assert_eq!(per_slice.get_inner_radius(arc, ring), 12.);
    }

    /// The row's name is the slice's own, and reaching it must not put labels
    /// on the ring: `label` is the only other per-slice text a pie has, and it
    /// draws the leader lines.
    #[test]
    fn test_tooltip_name_does_not_turn_on_leader_lines() {
        let titled = PieChart::new(vec![1f32]).tooltip_name(|_| "Tech".into());
        assert!(titled.tooltip_name.is_some());
        assert!(titled.label.is_none());

        // `label` still titles the tooltip when no title is set.
        let labelled = PieChart::new(vec![1f32]).label(|_| "Tech".into());
        assert!(labelled.tooltip_name.is_none());
        assert!(labelled.label.is_some());
    }
}
