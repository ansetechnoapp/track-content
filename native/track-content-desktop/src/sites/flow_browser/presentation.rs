//! Presentation recovery and the visible preparation deadline for the CEF viewport.
use std::time::{Duration, Instant};

pub(super) const PREPARING_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn preparing_time_remaining(
    started_at: Option<Instant>,
    now: Instant,
) -> Option<Duration> {
    started_at.map(|started_at| {
        PREPARING_TIMEOUT.saturating_sub(now.saturating_duration_since(started_at))
    })
}

pub(super) fn next_error_notification<'a>(
    error: Option<&'a str>,
    reported: &mut bool,
) -> Option<&'a str> {
    if error.is_some() && !*reported {
        *reported = true;
        error
    } else {
        None
    }
}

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
    fn preparing_indicator_has_a_five_second_deadline() {
        let started_at = Instant::now();

        assert_eq!(
            preparing_time_remaining(Some(started_at), started_at + Duration::from_secs(4)),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            preparing_time_remaining(Some(started_at), started_at + PREPARING_TIMEOUT),
            Some(Duration::ZERO)
        );
        assert_eq!(preparing_time_remaining(None, started_at), None);
    }

    #[test]
    fn presentation_error_notification_is_one_shot_and_leaves_the_error_available() {
        let error = Some("native presentation failed".to_owned());
        let mut reported = false;

        assert_eq!(
            next_error_notification(error.as_deref(), &mut reported),
            Some("native presentation failed")
        );
        assert!(reported);
        assert_eq!(next_error_notification(error.as_deref(), &mut reported), None);
        assert_eq!(error.as_deref(), Some("native presentation failed"));

        reported = false;
        assert_eq!(next_error_notification(None, &mut reported), None);
        assert!(!reported);
    }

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
