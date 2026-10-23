//! Recovery of a hidden native acknowledgement while the viewport is requested.
use std::time::Duration;

pub(super) fn should_reassert(
    requested_visible: bool,
    reported_hidden: bool,
    parent_visible: bool,
    parent_minimized: bool,
    has_error: bool,
    elapsed: Duration,
) -> bool {
    requested_visible
        && reported_hidden
        && parent_visible
        && !parent_minimized
        && !has_error
        && elapsed >= Duration::from_millis(750)
}

#[cfg(test)]
mod tests {
    use super::*;
    const READY: Duration = Duration::from_secs(1);

    #[test]
    fn hidden_acknowledgement_of_a_visible_viewport_is_reasserted() {
        assert!(should_reassert(true, true, true, false, false, READY));
    }

    #[test]
    fn intentional_masks_and_hidden_or_minimized_parents_stay_hidden() {
        assert!(!should_reassert(false, true, true, false, false, READY));
        assert!(!should_reassert(true, true, false, false, false, READY));
        assert!(!should_reassert(true, true, true, true, false, READY));
    }

    #[test]
    fn native_errors_are_not_cleared_by_retries() {
        assert!(!should_reassert(true, true, true, false, true, READY));
    }

    #[test]
    fn preparing_or_visible_acknowledgements_do_not_retry() {
        assert!(!should_reassert(true, false, true, false, false, READY));
    }

    #[test]
    fn requests_are_rate_limited() {
        assert!(!should_reassert(
            true,
            true,
            true,
            false,
            false,
            Duration::from_millis(749)
        ));
        assert!(should_reassert(
            true,
            true,
            true,
            false,
            false,
            Duration::from_millis(750)
        ));
    }
}
