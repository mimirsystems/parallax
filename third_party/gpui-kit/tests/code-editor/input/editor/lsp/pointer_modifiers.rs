#[cfg(test)]
mod tests {
    use super::*;

    fn command() -> Modifiers {
        Modifiers {
            platform: true,
            ..Default::default()
        }
    }

    #[test]
    fn active_window_uses_the_event_without_asking_the_platform() {
        let resolved = resolve_pointer_modifiers(command(), true, || {
            panic!("the platform must not be asked for an active window")
        });
        assert_eq!(resolved, command());

        let resolved = resolve_pointer_modifiers(Modifiers::default(), true, || Some(command()));
        assert_eq!(resolved, Modifiers::default());
    }

    #[test]
    fn inactive_window_uses_the_platform_state() {
        // Cmd held after the click, the stale event has no modifiers.
        let resolved = resolve_pointer_modifiers(Modifiers::default(), false, || Some(command()));
        assert_eq!(resolved, command());

        // Cmd released while another app is active.
        let resolved = resolve_pointer_modifiers(command(), false, || Some(Modifiers::default()));
        assert_eq!(resolved, Modifiers::default());
    }

    #[test]
    fn inactive_window_keeps_the_event_when_the_platform_state_is_unknown() {
        let resolved = resolve_pointer_modifiers(command(), false, || None);
        assert_eq!(resolved, command());
    }
}
