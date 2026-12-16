#[cfg(test)]
mod tests {
    use super::*;

    fn xs(segments: &[(Point<Pixels>, Point<Pixels>)]) -> Vec<(f32, f32)> {
        segments
            .iter()
            .map(|(start, end)| (start.x.as_f32(), end.x.as_f32()))
            .collect()
    }

    #[test]
    fn solid_line_is_one_segment() {
        let segments = dash_segments(point(px(0.), px(5.)), point(px(10.), px(5.)), None);
        assert_eq!(xs(&segments), vec![(0., 10.)]);
        let segments = dash_segments(point(px(0.), px(5.)), point(px(10.), px(5.)), Some(&[]));
        assert_eq!(xs(&segments), vec![(0., 10.)]);
    }

    #[test]
    fn dashes_alternate_and_clip_at_the_end() {
        let segments = dash_segments(
            point(px(0.), px(5.)),
            point(px(11.), px(5.)),
            Some(&[px(4.), px(2.)]),
        );
        assert_eq!(xs(&segments), vec![(0., 4.), (6., 10.)]);
    }

    #[test]
    fn odd_dash_array_repeats_like_svg() {
        // 5,3,2 is 5 on, 3 off, 2 on, 5 off, 3 on, 2 off.
        let segments = dash_segments(
            point(px(0.), px(0.)),
            point(px(0.), px(20.)),
            Some(&[px(5.), px(3.), px(2.)]),
        );
        let ys: Vec<_> = segments
            .iter()
            .map(|(start, end)| (start.y.as_f32(), end.y.as_f32()))
            .collect();
        assert_eq!(ys, vec![(0., 5.), (8., 10.), (15., 18.)]);
    }

    #[test]
    fn line_box_is_one_pixel_centred_on_the_coordinate() {
        let vertical = line_bounds(point(px(10.), px(0.)), point(px(10.), px(40.)));
        assert_eq!(vertical.origin, point(px(9.5), px(0.)));
        assert_eq!(vertical.size, size(px(1.), px(40.)));
        let horizontal = line_bounds(point(px(40.), px(7.)), point(px(0.), px(7.)));
        assert_eq!(horizontal.origin, point(px(0.), px(6.5)));
        assert_eq!(horizontal.size, size(px(40.), px(1.)));
    }
}
