#[cfg(test)]
mod tests {
    use super::super::*;
    use gpui::{Axis, Pixels, px};

    fn panel(n: u64) -> PanelId {
        PanelId::from_u64(n)
    }

    #[test]
    fn empty_tab_groups_are_dropped() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        tree.push_tabs_for_test(root, vec![]);
        tree.push_tabs_for_test(root, vec![panel(1)]);

        tree.normalize();

        // The empty tab group is dropped by rule 1, leaving the root split
        // holding the one surviving child.
        assert!(
            matches!(tree.root().kind(), PaneRef::Split { children, .. } if children.len() == 1)
        );
        assert_eq!(tree.panels().collect::<Vec<_>>(), vec![panel(1)]);
    }

    #[test]
    fn a_single_child_split_is_replaced_by_its_child_keeping_the_child_id() {
        let mut tree = PaneTree::new(RootKind::Any);
        let outer = tree.set_root_split_for_test(Axis::Horizontal);
        let inner = tree.push_split_for_test(outer, Axis::Vertical, Some(px(120.)));
        let tabs = tree.push_tabs_for_test(inner, vec![panel(1)]);

        tree.normalize();

        assert_eq!(tree.root().id(), tabs, "child keeps its own NodeId");
        assert!(tree.find_node(inner).is_none());
    }

    #[test]
    fn a_collapsing_split_hands_its_slot_size_to_the_child() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        let inner = tree.push_split_for_test(root, Axis::Vertical, Some(px(300.)));
        tree.push_tabs_for_test(inner, vec![panel(1)]);
        tree.push_tabs_for_test(root, vec![panel(2)]);

        tree.normalize();

        let PaneRef::Split { sizes, .. } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(
            sizes[0],
            Some(px(300.)),
            "the child inherits the collapsed split's slot"
        );
    }

    #[test]
    fn same_axis_nesting_is_spliced_into_the_parent() {
        let mut tree = PaneTree::new(RootKind::Split);
        tree.set_root_axis_for_test(Axis::Horizontal);
        let root = tree.root().id();
        tree.push_tabs_for_test(root, vec![panel(1)]);
        let inner = tree.push_split_for_test(root, Axis::Horizontal, None);
        tree.push_tabs_for_test(inner, vec![panel(2)]);
        tree.push_tabs_for_test(inner, vec![panel(3)]);

        tree.normalize();

        let PaneRef::Split { children, axis, .. } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(axis, Axis::Horizontal);
        assert_eq!(
            children.len(),
            3,
            "the inner split's children are spliced in"
        );
        assert_eq!(
            tree.panels().collect::<Vec<_>>(),
            vec![panel(1), panel(2), panel(3)],
            "order is preserved"
        );
    }

    #[test]
    fn active_index_is_clamped_to_the_panel_count() {
        let mut tree = PaneTree::new(RootKind::Any);
        let tabs = tree.set_root_tabs_for_test(vec![panel(1), panel(2)], 9);

        tree.normalize();

        let PaneRef::Tabs { active_ix, .. } = tree.find_node(tabs).unwrap().kind() else {
            panic!()
        };
        assert_eq!(active_ix, 1);
    }

    #[test]
    fn a_split_root_survives_being_emptied() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        tree.push_tabs_for_test(root, vec![]);

        tree.normalize();

        assert!(
            matches!(tree.root().kind(), PaneRef::Split { children, .. } if children.is_empty()),
            "the center must still serialize as a StackPanel when empty"
        );
    }

    /// Rule 3 splices a same-axis child's slots into the parent, scaling them
    /// to the slot they replace. When one inner slot is unconstrained there is
    /// no total to scale against, so they pass through — and then the known
    /// ones are absolute values that no longer relate to the space they landed
    /// in. This pins what actually happens, so a future change to
    /// `distribute_slot` has to decide about this case deliberately.
    #[test]
    fn a_same_axis_splice_with_one_unknown_inner_size_passes_them_through() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        let inner = tree.push_split_for_test(root, Axis::Horizontal, Some(px(400.)));
        tree.push_sized_tabs_for_test(inner, vec![panel(1)], Some(px(100.)));
        tree.push_sized_tabs_for_test(inner, vec![panel(2)], None);

        tree.normalize();

        let PaneRef::Split { sizes, .. } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(
            sizes,
            &[Some(px(100.)), None],
            "an unknown inner size leaves every sibling unscaled; the 400px \
             slot they replaced constrains nothing"
        );
    }

    /// Dropping a container mid-row hands its space to nobody in the tree —
    /// the surviving slots keep their absolute sizes and no longer sum to
    /// anything in particular. The renderer's own resizable state is what
    /// redistributes on the next layout pass.
    #[test]
    fn removing_a_middle_container_leaves_its_siblings_untouched() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        tree.push_sized_tabs_for_test(root, vec![panel(1)], Some(px(400.)));
        tree.push_sized_tabs_for_test(root, vec![], Some(px(800.)));
        tree.push_sized_tabs_for_test(root, vec![panel(3)], Some(px(400.)));

        tree.normalize();

        let PaneRef::Split {
            sizes, children, ..
        } = tree.root().kind()
        else {
            panic!()
        };
        assert_eq!(children.len(), 2);
        assert_eq!(
            sizes,
            &[Some(px(400.)), Some(px(400.))],
            "the survivors keep their own sizes; the 800px the empty group \
             held is not handed to either of them here"
        );
    }

    #[test]
    fn normalize_is_idempotent() {
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        let inner = tree.push_split_for_test(root, Axis::Horizontal, None);
        tree.push_tabs_for_test(inner, vec![panel(1)]);
        tree.push_tabs_for_test(inner, vec![]);
        tree.push_tabs_for_test(root, vec![panel(2)]);

        tree.normalize();
        let once = tree.clone();
        tree.normalize();

        assert_eq!(once, tree);
    }

    #[test]
    fn same_axis_splice_scales_inner_sizes_to_fill_the_outer_slot() {
        // Every other test that reaches a same-axis splice pushes children
        // with an unknown (`None`) size, so it only ever exercises
        // `distribute_slot`'s pass-through branches. This is the one test
        // that gives every sibling a known size, forcing the scaling arm.
        let mut tree = PaneTree::new(RootKind::Split);
        let root = tree.root().id();
        let inner = tree.push_split_for_test(root, Axis::Horizontal, Some(px(400.)));
        tree.push_sized_tabs_for_test(inner, vec![panel(1)], Some(px(50.)));
        tree.push_sized_tabs_for_test(inner, vec![panel(2)], Some(px(150.)));

        tree.normalize();

        let PaneRef::Split { sizes, .. } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(
            sizes,
            &[Some(px(100.)), Some(px(300.))],
            "sizes scale by the outer/inner ratio (400/200 = 2x), not by its reverse"
        );
        let total: Pixels = sizes.iter().flatten().copied().sum();
        assert_eq!(
            total,
            px(400.),
            "the scaled sizes sum back to the outer slot"
        );
    }

    #[test]
    fn normalize_converges_within_two_passes_on_an_adversarial_tree() {
        // root(H) -> D(V) -> A(H) -> { empty, B(V) -> C(V) -> [leaf1, leaf2] }
        //
        // `RootKind::Any` lets rule 5 collapse the root itself, so this tree
        // combines every rule at once: single-child splits nested five
        // levels deep (root, D, A, B all start single-child), an empty
        // container dropped mid-chain (under A), and same-axis nesting
        // spliced twice (C into B, then the surviving B into D). Everything
        // still has to bottom out at a fixpoint within 2 passes: one pass
        // that resolves every rule bottom-up plus the root collapse, one
        // pass that confirms nothing is left to change.
        let mut tree = PaneTree::new(RootKind::Any);
        let root = tree.root().id();
        let d = tree.push_split_for_test(root, Axis::Vertical, None);
        let a = tree.push_split_for_test(d, Axis::Horizontal, None);
        tree.push_tabs_for_test(a, vec![]);
        let b = tree.push_split_for_test(a, Axis::Vertical, None);
        let c = tree.push_split_for_test(b, Axis::Vertical, None);
        tree.push_tabs_for_test(c, vec![panel(1)]);
        tree.push_tabs_for_test(c, vec![panel(2)]);

        let passes = tree.normalize_pass_count_for_test();

        assert!(
            passes <= 2,
            "expected the fixpoint within 2 passes, took {passes}"
        );
        assert!(tree.is_normalized());
        assert_eq!(
            tree.panels().collect::<Vec<_>>(),
            vec![panel(1), panel(2)],
            "every panel survives the collapse, in order"
        );
    }

    #[test]
    fn a_tree_holding_a_panel_twice_is_not_normalized() {
        let mut tree = PaneTree::new(RootKind::Any);
        tree.set_root_tabs_for_test(vec![panel(1), panel(2), panel(1)], 0);

        assert!(!tree.is_normalized());
    }
}
