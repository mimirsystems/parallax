#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::super::PaneRef;
    use super::*;
    use crate::dock::test_support::TestPanel;

    #[gpui::test]
    fn a_described_split_lowers_to_a_split_of_tab_groups(cx: &mut TestAppContext) {
        let (tree, panels) = cx.update(|cx| {
            let alpha = TestPanel::new("Alpha", cx);
            let beta = TestPanel::new("Beta", cx);
            PaneTree::from_layout(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), Some(px(300.)))
                    .child(DockLayout::tabs().panel(beta), None),
                RootKind::Split,
            )
        });

        assert_eq!(panels.len(), 2);
        let PaneRef::Split {
            axis,
            children,
            sizes,
        } = tree.root().kind()
        else {
            panic!("expected a split root");
        };
        assert_eq!(axis, gpui::Axis::Horizontal);
        assert_eq!(children.len(), 2);
        assert_eq!(sizes, &[Some(px(300.)), None]);
        assert!(matches!(children[0].kind(), PaneRef::Tabs { panels, .. } if panels.len() == 1));
    }

    /// Ported from `DockItem::split_with_sizes_adds_each_child_once`, which
    /// guarded a `StackPanel` that once added every child twice.
    #[gpui::test]
    fn split_with_sizes_adds_each_child_once(cx: &mut TestAppContext) {
        let (tree, _) = cx.update(|cx| {
            let alpha = TestPanel::new("Alpha", cx);
            let beta = TestPanel::new("Beta", cx);
            PaneTree::from_layout(
                DockLayout::h_split()
                    .child(DockLayout::tabs().panel(alpha), None)
                    .child(DockLayout::tabs().panel(beta), None),
                RootKind::Split,
            )
        });

        let PaneRef::Split {
            children, sizes, ..
        } = tree.root().kind()
        else {
            panic!("expected a split root");
        };
        assert_eq!(
            children.len(),
            2,
            "each described child appears exactly once"
        );
        assert_eq!(sizes.len(), children.len());
        assert_ne!(children[0].id(), children[1].id());
    }

    #[gpui::test]
    fn a_bare_tab_group_is_wrapped_for_a_split_root(cx: &mut TestAppContext) {
        let (tree, _) = cx.update(|cx| {
            let alpha = TestPanel::new("Alpha", cx);
            PaneTree::from_layout(DockLayout::tabs().panel(alpha), RootKind::Split)
        });

        assert!(matches!(tree.root().kind(), PaneRef::Split { .. }));
    }

    #[gpui::test]
    fn an_active_index_selects_the_displayed_tab(cx: &mut TestAppContext) {
        let (tree, _) = cx.update(|cx| {
            let alpha = TestPanel::new("Alpha", cx);
            let beta = TestPanel::new("Beta", cx);
            PaneTree::from_layout(
                DockLayout::tabs().panel(alpha).panel(beta).active_index(1),
                RootKind::Any,
            )
        });

        let PaneRef::Tabs { active_ix, .. } = tree.root().kind() else {
            panic!("expected a tab group root");
        };
        assert_eq!(active_ix, 1);
    }

    #[gpui::test]
    fn a_panel_described_twice_is_placed_once(cx: &mut TestAppContext) {
        let (tree, panels, alpha, beta) = cx.update(|cx| {
            let alpha = TestPanel::new("Alpha", cx);
            let beta = TestPanel::new("Beta", cx);
            let (alpha_id, beta_id) = (
                PanelId::from(alpha.entity_id()),
                PanelId::from(beta.entity_id()),
            );
            let (tree, panels) = PaneTree::from_layout(
                DockLayout::h_split()
                    .child(
                        DockLayout::tabs()
                            .panel(alpha.clone())
                            .panel(alpha.clone())
                            .panel(beta)
                            .active_index(2),
                        None,
                    )
                    .child(DockLayout::tabs().panel(alpha), None),
                RootKind::Split,
            );
            (tree, panels, alpha_id, beta_id)
        });

        assert_eq!(tree.panels().collect::<Vec<_>>(), vec![alpha, beta]);
        assert_eq!(
            panels.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![alpha, beta]
        );
        let group = tree.find_panel_node(beta).unwrap();
        let PaneRef::Tabs { active_ix, .. } = tree.find_node(group).unwrap().kind() else {
            panic!("a panel lives in a tab group");
        };
        assert_eq!(active_ix, 1, "the described active panel stays displayed");
    }
}
