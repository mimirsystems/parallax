#[cfg(test)]
mod tests {
    use gpui::point;

    use super::*;

    #[test]
    fn drop_placeholder_bounds_cover_each_target_placement() {
        let bounds = gpui::Bounds {
            origin: point(px(120.), px(80.)),
            size: gpui::size(px(400.), px(300.)),
        };

        assert_eq!(
            DropPlaceholderBounds::for_placement(bounds, Some(Placement::Left)),
            DropPlaceholderBounds {
                origin: point(px(0.), px(0.)),
                size: gpui::size(px(200.), px(300.)),
            }
        );
        assert_eq!(
            DropPlaceholderBounds::for_placement(bounds, Some(Placement::Right)),
            DropPlaceholderBounds {
                origin: point(px(200.), px(0.)),
                size: gpui::size(px(200.), px(300.)),
            }
        );
        assert_eq!(
            DropPlaceholderBounds::for_placement(bounds, Some(Placement::Top)),
            DropPlaceholderBounds {
                origin: point(px(0.), px(0.)),
                size: gpui::size(px(400.), px(150.)),
            }
        );
        assert_eq!(
            DropPlaceholderBounds::for_placement(bounds, Some(Placement::Bottom)),
            DropPlaceholderBounds {
                origin: point(px(0.), px(150.)),
                size: gpui::size(px(400.), px(150.)),
            }
        );
        assert_eq!(
            DropPlaceholderBounds::for_placement(bounds, None),
            DropPlaceholderBounds {
                origin: point(px(0.), px(0.)),
                size: gpui::size(px(400.), px(300.)),
            }
        );
    }

    #[test]
    fn split_placement_follows_the_cursor_zone() {
        let bounds = gpui::Bounds {
            origin: point(px(120.), px(80.)),
            size: gpui::size(px(400.), px(300.)),
        };
        // 35% / 65% of 400x300 from origin (120, 80).
        let at = |x: f32, y: f32| split_placement_at(bounds, point(px(x), px(y)));

        assert_eq!(at(130., 230.), Some(Placement::Left));
        assert_eq!(at(510., 230.), Some(Placement::Right));
        assert_eq!(at(320., 90.), Some(Placement::Top));
        assert_eq!(at(320., 370.), Some(Placement::Bottom));
        assert_eq!(at(320., 230.), None, "centre merges into the tab group");
    }

    #[test]
    fn split_placement_prefers_horizontal_in_the_corners() {
        let bounds = gpui::Bounds {
            origin: Point::default(),
            size: gpui::size(px(400.), px(300.)),
        };

        // Top-left corner satisfies both Left and Top; x is tested first.
        assert_eq!(
            split_placement_at(bounds, point(px(10.), px(10.))),
            Some(Placement::Left)
        );
        assert_eq!(
            split_placement_at(bounds, point(px(390.), px(290.))),
            Some(Placement::Right)
        );
    }

    #[test]
    fn split_placement_boundaries_fall_into_the_centre() {
        let bounds = gpui::Bounds {
            origin: Point::default(),
            size: gpui::size(px(400.), px(300.)),
        };

        // Comparisons are strict, so the threshold itself is the centre zone.
        assert_eq!(split_placement_at(bounds, point(px(140.), px(150.))), None);
        assert_eq!(split_placement_at(bounds, point(px(260.), px(150.))), None);
        assert_eq!(split_placement_at(bounds, point(px(200.), px(105.))), None);
        assert_eq!(split_placement_at(bounds, point(px(200.), px(195.))), None);
    }
}
