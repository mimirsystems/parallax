#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{PathBuilder, point, px};

    fn diagonal() -> Option<Path> {
        let mut builder = PathBuilder::stroke(px(2.));
        builder.move_to(point(px(0.), px(0.)));
        builder.line_to(point(px(10.), px(10.)));
        builder.build().ok()
    }

    #[test]
    fn builds_once_per_key_and_origin() {
        let mut cache = PathCache::default();
        let mut builds = 0;
        let origin = point(px(100.), px(50.));
        cache.get(1, origin, || {
            builds += 1;
            diagonal()
        });
        assert!(
            cache
                .get(1, origin, || {
                    builds += 1;
                    diagonal()
                })
                .is_some()
        );
        assert_eq!(builds, 1);

        cache.get(1, point(px(200.), px(50.)), || {
            builds += 1;
            diagonal()
        });
        assert_eq!(builds, 2);

        cache.get(2, point(px(200.), px(50.)), || {
            builds += 1;
            diagonal()
        });
        assert_eq!(builds, 3);
    }

    #[test]
    fn keys_follow_points_and_extras() {
        let a = ShapeKey::new(("linear", 1.0f32.to_bits()))
            .point(point(px(1.), px(2.)))
            .finish();
        let same = ShapeKey::new(("linear", 1.0f32.to_bits()))
            .point(point(px(1.), px(2.)))
            .finish();
        let moved = ShapeKey::new(("linear", 1.0f32.to_bits()))
            .point(point(px(1.), px(3.)))
            .finish();
        let thicker = ShapeKey::new(("linear", 2.0f32.to_bits()))
            .point(point(px(1.), px(2.)))
            .finish();
        assert_eq!(a, same);
        assert_ne!(a, moved);
        assert_ne!(a, thicker);
    }
}
