#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, size};

    use super::*;

    #[test]
    fn delta_uses_dead_zone_and_symmetric_edge_ramps() {
        let bounds = Bounds::new(point(px(0.), px(100.)), size(px(200.), px(100.)));

        assert_eq!(AutoScroll::compute_delta(px(150.), bounds), None);

        let top = AutoScroll::compute_delta(px(80.), bounds).unwrap();
        let bottom = AutoScroll::compute_delta(px(220.), bounds).unwrap();
        assert_eq!(top, -bottom);
        assert!(top < px(-12.));
    }

    #[test]
    fn stop_clears_delta_and_drag_position() {
        let mut scroll = AutoScroll::default();
        *scroll.shared.lock().unwrap() = Some(px(20.));
        scroll.last_drag_position = Some(point(px(1.), px(2.)));

        scroll.stop();

        assert!(!scroll.is_active());
        assert_eq!(scroll.last_drag_position, None);
    }
}
