//! Stop a Chrome-internal creation loop before it can accumulate browsers.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(5);
const MAX_UNREQUESTED: usize = 8;

#[derive(Default)]
pub(crate) struct UnexpectedBrowserBurst {
    recent: VecDeque<Instant>,
}

impl UnexpectedBrowserBurst {
    /// False means repeated unsolicited browsers require stopping this runtime.
    pub fn accept(&mut self, now: Instant) -> bool {
        while self
            .recent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= WINDOW)
        {
            self.recent.pop_front();
        }
        if self.recent.len() >= MAX_UNREQUESTED {
            return false;
        }
        self.recent.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_unrequested_creations_trip_a_bounded_circuit() {
        let mut guard = UnexpectedBrowserBurst::default();
        let now = Instant::now();
        for _ in 0..MAX_UNREQUESTED {
            assert!(guard.accept(now));
        }
        for _ in 0..1000 {
            assert!(!guard.accept(now));
        }
        assert_eq!(guard.recent.len(), MAX_UNREQUESTED);
    }

    #[test]
    fn spaced_unrequested_pages_do_not_accumulate_forever() {
        let mut guard = UnexpectedBrowserBurst::default();
        let now = Instant::now();
        for index in 0..100 {
            assert!(guard.accept(now + WINDOW * index));
        }
        assert_eq!(guard.recent.len(), 1);
    }
}
