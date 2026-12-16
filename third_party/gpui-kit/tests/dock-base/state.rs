#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn side_docks_mirror_in_rtl() {
        use crate::LayoutDirection::{Ltr, Rtl};
        assert_eq!(DockPlacement::Left.physical(Rtl), DockPlacement::Right);
        assert_eq!(DockPlacement::Right.physical(Rtl), DockPlacement::Left);
        assert_eq!(DockPlacement::Bottom.physical(Rtl), DockPlacement::Bottom);
        assert_eq!(DockPlacement::Left.physical(Ltr), DockPlacement::Left);
    }

    /// The whole of a real user's file, not just its outline: every dock and
    /// the nesting under each one. Ported from the old
    /// `test_deserialize_item_state`, which checked all three docks and their
    /// children — a fixture test that only reads the center and one dock
    /// would keep passing if a dock's shape stopped deserializing at all.
    #[test]
    fn the_shipped_fixture_still_deserializes() {
        let json = include_str!("fixtures/layout.json");
        let state: DockAreaState = serde_json::from_str(json).unwrap();

        assert_eq!(state.version, None);
        assert_eq!(state.center.panel_name, "StackPanel");
        assert_eq!(state.center.children.len(), 2);
        assert_eq!(state.center.children[0].panel_name, "TabPanel");
        assert_eq!(state.center.children[1].panel_name, "TabPanel");
        assert_eq!(state.center.children[1].children.len(), 1);
        assert_eq!(
            state.center.children[1].children[0].panel_name,
            "StoryContainer"
        );

        let left = state.left_dock.unwrap();
        assert_eq!(left.open(), true);
        assert_eq!(left.size(), px(350.0));
        assert_eq!(left.placement(), DockPlacement::Left);
        assert_eq!(left.panel().panel_name, "TabPanel");
        assert_eq!(left.panel().children.len(), 1);
        assert_eq!(left.panel().children[0].panel_name, "StoryContainer");

        let bottom = state.bottom_dock.unwrap();
        assert_eq!(bottom.open(), true);
        assert_eq!(bottom.size(), px(200.0));
        assert_eq!(bottom.placement(), DockPlacement::Bottom);
        assert_eq!(bottom.panel().panel_name, "TabPanel");
        assert_eq!(bottom.panel().children.len(), 2);
        assert_eq!(bottom.panel().children[0].panel_name, "StoryContainer");

        let right = state.right_dock.unwrap();
        assert_eq!(right.open(), true);
        assert_eq!(right.size(), px(320.0));
        assert_eq!(right.placement(), DockPlacement::Right);
        assert_eq!(right.panel().panel_name, "TabPanel");
        assert_eq!(right.panel().children.len(), 1);
        assert_eq!(right.panel().children[0].panel_name, "StoryContainer");
    }

    #[test]
    fn the_serde_tags_are_frozen() {
        let stack = serde_json::to_value(PanelInfo::stack(vec![px(1.)], Axis::Vertical)).unwrap();
        assert_eq!(
            stack,
            serde_json::json!({"stack": {"sizes": [1.0], "axis": 1}})
        );

        let tabs = serde_json::to_value(PanelInfo::tabs(2)).unwrap();
        assert_eq!(tabs, serde_json::json!({"tabs": {"active_index": 2}}));

        let placement = serde_json::to_value(DockPlacement::Bottom).unwrap();
        assert_eq!(placement, serde_json::json!("bottom"));
    }

    #[test]
    fn optional_docks_are_omitted_not_nulled() {
        let state = DockAreaState::default();
        let json = serde_json::to_value(&state).unwrap();
        assert!(json.get("left_dock").is_none());
        assert!(json.get("right_dock").is_none());
        assert!(json.get("bottom_dock").is_none());
    }
}
