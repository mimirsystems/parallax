#[cfg(test)]
mod tests {
    use super::*;

    fn panel(n: u64) -> PanelId {
        PanelId::from_u64(n)
    }

    #[test]
    fn the_first_reconcile_announces_the_displayed_panel_only() {
        let mut tracker = ActiveTracker::default();
        let changes = tracker.reconcile(&[panel(1), panel(2)], Some(panel(1)));

        assert_eq!(changes, vec![(panel(1), true)]);
    }

    #[test]
    fn switching_reports_the_old_panel_false_then_the_new_panel_true() {
        let mut tracker = ActiveTracker::default();
        tracker.reconcile(&[panel(1), panel(2)], Some(panel(1)));

        let changes = tracker.reconcile(&[panel(1), panel(2)], Some(panel(2)));

        assert_eq!(changes, vec![(panel(1), false), (panel(2), true)]);
    }

    #[test]
    fn reselecting_the_displayed_panel_is_silent() {
        let mut tracker = ActiveTracker::default();
        tracker.reconcile(&[panel(1)], Some(panel(1)));

        assert!(tracker.reconcile(&[panel(1)], Some(panel(1))).is_empty());
    }

    #[test]
    fn a_removed_panel_is_forgotten_rather_than_told_false() {
        let mut tracker = ActiveTracker::default();
        tracker.reconcile(&[panel(1), panel(2)], Some(panel(1)));

        let changes = tracker.reconcile(&[panel(2)], Some(panel(2)));

        assert_eq!(
            changes,
            vec![(panel(2), true)],
            "panel 1 left the group; on_removed is its deactivation signal"
        );
        assert!(!tracker.tracks(panel(1)));
    }

    #[test]
    fn seeding_a_moved_panel_prevents_a_spurious_reactivation() {
        let mut tracker = ActiveTracker::default();
        tracker.seed(panel(1), true);

        assert!(
            tracker.reconcile(&[panel(1)], Some(panel(1))).is_empty(),
            "a panel dragged in while displayed must not be told true twice"
        );
    }

    #[test]
    fn no_panel_displayed_deactivates_the_previous_one() {
        let mut tracker = ActiveTracker::default();
        tracker.reconcile(&[panel(1)], Some(panel(1)));

        let changes = tracker.reconcile(&[panel(1)], None);

        assert_eq!(changes, vec![(panel(1), false)]);
    }

    #[test]
    fn last_notified_reads_a_panels_state_for_handoff_to_another_tracker() {
        // Mirrors `TabPanel::detach_panel` reading the outgoing panel's
        // notified state, and `on_drop` handing it to the destination
        // group's tracker via `seed`, when a panel is dragged between tab
        // groups while displayed.
        let mut source = ActiveTracker::default();
        source.reconcile(&[panel(1), panel(2)], Some(panel(1)));

        assert_eq!(source.last_notified(panel(1)), Some(true));
        assert_eq!(source.last_notified(panel(2)), Some(false));
        assert_eq!(
            source.last_notified(panel(3)),
            None,
            "a panel never reconciled has no recorded state"
        );

        let mut destination = ActiveTracker::default();
        destination.seed(panel(1), source.last_notified(panel(1)).unwrap());

        assert!(
            destination
                .reconcile(&[panel(1)], Some(panel(1)))
                .is_empty(),
            "seeded from the source's last_notified value, the move must not look like a fresh edge"
        );
    }
}
