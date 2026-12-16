#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scale_band() {
        let scale = ScaleBand::new(vec![1, 2, 3], [0., 90.]);
        assert_eq!(scale.tick(&1), Some(0.));
        assert_eq!(scale.tick(&2), Some(30.));
        assert_eq!(scale.tick(&3), Some(60.));
        assert_eq!(scale.band_width(), 30.);
    }

    #[test]
    fn max_band_width_caps_the_width_but_not_the_ticks() {
        let wide = ScaleBand::new(vec![1, 2], [0., 200.]);
        let capped = ScaleBand::new(vec![1, 2], [0., 200.]).max_band_width(30.);
        assert_eq!(wide.band_width(), 100.);
        assert_eq!(capped.band_width(), 30.);
        assert_eq!(capped.tick(&2), wide.tick(&2));
    }

    #[test]
    fn test_scale_band_dedup() {
        // Simulates grouped bar chart: 2 series × 3 categories = 6 entries, 3 unique.
        let scale = ScaleBand::new(vec![1, 2, 3, 1, 2, 3], [0., 90.]);
        assert_eq!(scale.len(), 3);
        assert_eq!(scale.tick(&1), Some(0.));
        assert_eq!(scale.tick(&2), Some(30.));
        assert_eq!(scale.tick(&3), Some(60.));
        assert_eq!(scale.band_width(), 30.);
    }

    #[test]
    fn test_scale_band_step() {
        // Adjacent bands start one step apart, whatever the padding.
        let scale = ScaleBand::new(vec![1, 2, 3], [0., 90.]);
        assert_eq!(
            scale.step(),
            scale.tick(&2).unwrap() - scale.tick(&1).unwrap()
        );

        let padded = ScaleBand::new(vec![1, 2, 3], [0., 90.])
            .padding_inner(0.4)
            .padding_outer(0.2);
        assert!(
            (padded.step() - (padded.tick(&2).unwrap() - padded.tick(&1).unwrap())).abs() < 1e-4
        );

        // A single band spans the range.
        assert_eq!(ScaleBand::new(vec![1], [0., 90.]).step(), 90.);
    }

    #[test]
    fn test_scale_band_count() {
        let scale = |domain: Vec<i32>| {
            ScaleBand::new(domain, [0., 100.])
                .band_count(4)
                .padding_inner(0.4)
                .padding_outer(0.2)
        };

        // The domain takes the leading bands, each placed as if all were full.
        let short = scale(vec![1, 2]);
        let full = scale(vec![1, 2, 3, 4]);
        assert_eq!(short.tick(&2), full.tick(&2));
        assert_eq!(short.band_width(), full.band_width());
        assert_eq!(short.step(), full.step());

        // An empty band resolves past the domain rather than to its last value.
        assert_eq!(short.nearest_index(full.tick(&4).unwrap()), 3);

        // A single value sits in the first band instead of the center.
        assert_eq!(scale(vec![1]).tick(&1), full.tick(&1));

        // A count below the domain's length has no effect.
        let domain = ScaleBand::new(vec![1, 2, 3], [0., 90.]);
        assert_eq!(domain.band_count(2).tick(&3), Some(60.));
    }

    #[test]
    fn test_scale_band_zero() {
        let scale = ScaleBand::new(vec![], [0., 90.]);
        assert_eq!(scale.tick(&1), None);
        assert_eq!(scale.tick(&2), None);
        assert_eq!(scale.tick(&3), None);
        assert_eq!(scale.band_width(), 0.);

        let scale = ScaleBand::new(vec![1, 2, 3], [0., 0.]);
        assert_eq!(scale.tick(&1), Some(0.));
        assert_eq!(scale.tick(&2), Some(0.));
        assert_eq!(scale.tick(&3), Some(0.));
        assert_eq!(scale.band_width(), 0.);
    }

    #[test]
    fn test_scale_band_range_start() {
        let scale = ScaleBand::new([1, 2, 3], [10., 100.]);
        assert_eq!(scale.tick(&1), Some(10.));
        assert_eq!(scale.tick(&2), Some(40.));
        assert_eq!(scale.nearest_index(41.), 1);
        // The lower end leads whichever way the range is written.
        assert_eq!(ScaleBand::new([1, 2, 3], [100., 10.]).tick(&1), Some(10.));
    }
}
