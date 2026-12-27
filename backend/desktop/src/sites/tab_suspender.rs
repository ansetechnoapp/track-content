use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub type PageId = i32;

pub const DEFAULT_TAB_DISCARD_IDLE_SECS: u64 = 300;
pub const DEFAULT_SESSION_SLEEP_SECS: u64 = 180;

const MAX_LIVE_TABS: usize = 6;
/// Panneau latéral, lecture ou export : la mémoire revient d’abord au montage.
const MAX_LIVE_TABS_CONSTRAINED: usize = 2;

#[derive(Clone, Debug)]
pub struct TabSuspender {
    pub last_active_at: HashMap<PageId, Instant>,
    pub discarded: HashSet<PageId>,
    pub idle_timeout_secs: u64,
    pub session_sleep_secs: u64,
    pub max_live_tabs: usize,
}

impl Default for TabSuspender {
    fn default() -> Self {
        Self::new()
    }
}

impl TabSuspender {
    pub fn new() -> Self {
        Self {
            last_active_at: HashMap::new(),
            discarded: HashSet::new(),
            idle_timeout_secs: idle_timeout_policy(),
            session_sleep_secs: session_sleep_policy(),
            max_live_tabs: MAX_LIVE_TABS,
        }
    }

    #[cfg(test)]
    pub fn with_idle_timeout_secs(mut idle_timeout_secs: u64) -> Self {
        idle_timeout_secs = clamp_idle_timeout_secs(idle_timeout_secs);
        Self {
            last_active_at: HashMap::new(),
            discarded: HashSet::new(),
            idle_timeout_secs,
            session_sleep_secs: DEFAULT_SESSION_SLEEP_SECS,
            max_live_tabs: MAX_LIVE_TABS,
        }
    }

    #[cfg(test)]
    pub fn with_session_sleep_secs(mut self, session_sleep_secs: u64) -> Self {
        self.session_sleep_secs = clamp_session_sleep_secs(session_sleep_secs);
        self
    }

    pub fn set_constrained(&mut self, constrained: bool) {
        self.max_live_tabs = if constrained {
            MAX_LIVE_TABS_CONSTRAINED
        } else {
            MAX_LIVE_TABS
        };
    }

    pub fn mark_active(&mut self, page_id: PageId, now: Instant) {
        self.last_active_at.insert(page_id, now);
        self.discarded.remove(&page_id);
    }

    pub fn mark_discarded(&mut self, page_id: PageId) {
        self.discarded.insert(page_id);
    }

    pub fn cancel_discard(&mut self, page_id: PageId) {
        self.discarded.remove(&page_id);
    }

    pub fn select_pages_to_discard(
        &mut self,
        now: Instant,
        active_page_id: Option<PageId>,
        pages: &[PageId],
        protected_ids: impl ProtectedPageIds,
    ) -> Vec<PageId> {
        if let Some(active_page_id) = active_page_id {
            self.last_active_at.insert(active_page_id, now);
        }

        let mut unique_pages = Vec::new();
        let mut seen = HashSet::new();
        for &page_id in pages {
            if seen.insert(page_id) {
                unique_pages.push(page_id);
            }
            self.last_active_at.entry(page_id).or_insert(now);
        }

        let mut selected = Vec::new();
        let mut selected_set = HashSet::new();

        if self.idle_timeout_secs != 0 {
            let idle_threshold = Duration::from_secs(self.idle_timeout_secs);
            let mut idle_pages: Vec<PageId> = unique_pages
                .iter()
                .copied()
                .filter(|page_id| {
                    Some(*page_id) != active_page_id
                        && !self.discarded.contains(page_id)
                        && !protected_ids.is_protected(*page_id)
                        && self
                            .last_active_at
                            .get(page_id)
                            .is_some_and(|last_active| {
                                now.saturating_duration_since(*last_active) >= idle_threshold
                            })
                })
                .collect();

            idle_pages.sort_by(|left, right| {
                let left_elapsed = self
                    .last_active_at
                    .get(left)
                    .map(|last_active| now.saturating_duration_since(*last_active))
                    .unwrap_or(Duration::ZERO);
                let right_elapsed = self
                    .last_active_at
                    .get(right)
                    .map(|last_active| now.saturating_duration_since(*last_active))
                    .unwrap_or(Duration::ZERO);
                right_elapsed.cmp(&left_elapsed)
            });

            for page_id in idle_pages {
                if selected_set.insert(page_id) {
                    selected.push(page_id);
                    self.discarded.insert(page_id);
                }
            }
        }

        let live_count = unique_pages
            .iter()
            .filter(|page_id| !self.discarded.contains(page_id))
            .count();
        let excess = live_count.saturating_sub(self.max_live_tabs);

        if excess > 0 {
            let mut lru_pages: Vec<PageId> = unique_pages
                .iter()
                .copied()
                .filter(|page_id| {
                    Some(*page_id) != active_page_id
                        && !self.discarded.contains(page_id)
                        && !protected_ids.is_protected(*page_id)
                        && !selected_set.contains(page_id)
                })
                .collect();

            lru_pages.sort_by(|left, right| {
                let left_elapsed = self
                    .last_active_at
                    .get(left)
                    .map(|last_active| now.saturating_duration_since(*last_active))
                    .unwrap_or(Duration::MAX);
                let right_elapsed = self
                    .last_active_at
                    .get(right)
                    .map(|last_active| now.saturating_duration_since(*last_active))
                    .unwrap_or(Duration::MAX);
                right_elapsed.cmp(&left_elapsed)
            });

            for page_id in lru_pages.into_iter().take(excess) {
                if selected_set.insert(page_id) {
                    selected.push(page_id);
                    self.discarded.insert(page_id);
                }
            }
        }

        selected
    }

    /// Met en veille les onglets des autres sessions après le délai de grâce
    /// (`session_sleep_secs`) lorsque l’utilisateur travaille dans une session dédiée.
    /// Sans effet en vue globale (`active_session_id == None`) ou lorsque le délai vaut 0.
    pub fn select_other_session_pages_to_discard(
        &mut self,
        now: Instant,
        active_page_id: Option<PageId>,
        active_session_id: Option<&str>,
        pages: &[(PageId, &str)],
        protected_ids: impl ProtectedPageIds,
    ) -> Vec<PageId> {
        if let Some(active_page_id) = active_page_id {
            self.last_active_at.insert(active_page_id, now);
        }
        let mut unique_pages = Vec::new();
        let mut seen = HashSet::new();
        for &(page_id, session_id) in pages {
            if seen.insert(page_id) {
                unique_pages.push((page_id, session_id));
            }
            self.last_active_at.entry(page_id).or_insert(now);
        }

        let Some(active_sid) = active_session_id.filter(|sid| !sid.is_empty()) else {
            return Vec::new();
        };
        if self.session_sleep_secs == 0 {
            return Vec::new();
        }

        let grace = Duration::from_secs(self.session_sleep_secs);
        let mut candidates: Vec<PageId> = unique_pages
            .iter()
            .filter_map(|&(page_id, session_id)| {
                let inactive_other_session = session_id != active_sid
                    && Some(page_id) != active_page_id
                    && !self.discarded.contains(&page_id)
                    && !protected_ids.is_protected(page_id)
                    && self
                        .last_active_at
                        .get(&page_id)
                        .is_some_and(|last_active| now.saturating_duration_since(*last_active) >= grace);
                inactive_other_session.then_some(page_id)
            })
            .collect();

        candidates.sort_by(|left, right| {
            let left_elapsed = self
                .last_active_at
                .get(left)
                .map(|last_active| now.saturating_duration_since(*last_active))
                .unwrap_or(Duration::ZERO);
            let right_elapsed = self
                .last_active_at
                .get(right)
                .map(|last_active| now.saturating_duration_since(*last_active))
                .unwrap_or(Duration::ZERO);
            right_elapsed.cmp(&left_elapsed)
        });

        for &page_id in &candidates {
            self.discarded.insert(page_id);
        }
        candidates
    }
}

pub trait ProtectedPageIds {
    fn is_protected(&self, page_id: PageId) -> bool;
}

impl ProtectedPageIds for HashSet<PageId> {
    fn is_protected(&self, page_id: PageId) -> bool {
        self.contains(&page_id)
    }
}

impl ProtectedPageIds for &HashSet<PageId> {
    fn is_protected(&self, page_id: PageId) -> bool {
        (*self).contains(&page_id)
    }
}

impl ProtectedPageIds for [PageId] {
    fn is_protected(&self, page_id: PageId) -> bool {
        self.contains(&page_id)
    }
}

impl ProtectedPageIds for &[PageId] {
    fn is_protected(&self, page_id: PageId) -> bool {
        (*self).contains(&page_id)
    }
}

impl ProtectedPageIds for Vec<PageId> {
    fn is_protected(&self, page_id: PageId) -> bool {
        self.contains(&page_id)
    }
}

fn idle_timeout_policy() -> u64 {
    match std::env::var("TRACK_CONTENT_TAB_DISCARD_IDLE_SEC") {
        Ok(raw) => match raw.trim().parse::<i64>() {
            Ok(0) => 0,
            Ok(value) if value > 0 => clamp_idle_timeout_secs(value as u64),
            _ => DEFAULT_TAB_DISCARD_IDLE_SECS,
        },
        Err(_) => DEFAULT_TAB_DISCARD_IDLE_SECS,
    }
}

fn clamp_idle_timeout_secs(value: u64) -> u64 {
    if value == 0 {
        0
    } else {
        value.clamp(30, 3600)
    }
}

fn session_sleep_policy() -> u64 {
    match std::env::var("TRACK_CONTENT_SESSION_SLEEP_SECS") {
        Ok(raw) => match raw.trim().parse::<i64>() {
            Ok(0) => 0,
            Ok(value) if value > 0 => clamp_session_sleep_secs(value as u64),
            _ => DEFAULT_SESSION_SLEEP_SECS,
        },
        Err(_) => DEFAULT_SESSION_SLEEP_SECS,
    }
}

fn clamp_session_sleep_secs(value: u64) -> u64 {
    if value == 0 {
        0
    } else {
        value.clamp(5, 3600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_threshold() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(300);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);

        let selected = suspender.select_pages_to_discard(
            base + Duration::from_secs(299),
            Some(1),
            &[1, 2],
            HashSet::new(),
        );
        assert!(selected.is_empty());

        let selected = suspender.select_pages_to_discard(
            base + Duration::from_secs(301),
            Some(1),
            &[1, 2],
            HashSet::new(),
        );
        assert_eq!(selected, vec![2]);
    }

    #[test]
    fn never_active() {
        let base = Instant::now();
        let now = base + Duration::from_secs(600);
        let mut suspender = TabSuspender::with_idle_timeout_secs(300);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        let selected = suspender.select_pages_to_discard(
            now,
            Some(1),
            &[1, 2],
            HashSet::new(),
        );
        assert_eq!(selected, vec![2]);
    }

    #[test]
    fn never_protected() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(30);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        let protected = HashSet::from([2]);

        let selected = suspender.select_pages_to_discard(
            base + Duration::from_secs(31),
            Some(1),
            &[1, 2],
            &protected,
        );
        assert!(selected.is_empty());
    }

    #[test]
    fn lru_cap() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(3600);
        for page_id in 0..=7 {
            suspender.mark_active(page_id, base + Duration::from_secs(page_id as u64));
        }

        let selected = suspender.select_pages_to_discard(
            base + Duration::from_secs(10),
            Some(7),
            &[0, 1, 2, 3, 4, 5, 6, 7],
            HashSet::new(),
        );
        assert_eq!(selected.len(), 2);
        assert!(selected.contains(&0));
        assert!(selected.contains(&1));
    }

    #[test]
    fn constrained_budget_keeps_the_active_and_most_recent_tabs() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(3600);
        let pages = [0, 1, 2, 3];
        for page_id in pages {
            suspender.mark_active(page_id, base + Duration::from_secs(page_id as u64));
        }
        let now = base + Duration::from_secs(10);
        assert!(
            suspender
                .select_pages_to_discard(now, Some(0), &pages, HashSet::new())
                .is_empty(),
            "quatre onglets tiennent en plein écran"
        );

        suspender.set_constrained(true);
        assert_eq!(
            suspender.select_pages_to_discard(now, Some(0), &pages, HashSet::new()),
            [1, 2],
            "l’onglet affiché et le plus récent restent chargés"
        );
    }

    #[test]
    fn other_session_pages_sleep_after_grace_delay() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(300).with_session_sleep_secs(30);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        suspender.mark_active(3, base);
        let pages = [(1, "default"), (2, "default"), (3, "sess-b")];

        let before = suspender.select_other_session_pages_to_discard(
            base + Duration::from_secs(29),
            Some(1),
            Some("default"),
            &pages,
            HashSet::new(),
        );
        assert!(before.is_empty());

        let after = suspender.select_other_session_pages_to_discard(
            base + Duration::from_secs(30),
            Some(1),
            Some("default"),
            &pages,
            HashSet::new(),
        );
        assert_eq!(after, vec![3]);
        assert!(!suspender.discarded.contains(&2));
    }

    #[test]
    fn other_session_sleep_protects_detached_and_protected_pages() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(300).with_session_sleep_secs(30);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        suspender.mark_active(3, base);
        let pages = [(1, "default"), (2, "sess-b"), (3, "sess-b")];
        let protected = HashSet::from([2]);

        let selected = suspender.select_other_session_pages_to_discard(
            base + Duration::from_secs(45),
            Some(1),
            Some("default"),
            &pages,
            &protected,
        );
        assert_eq!(selected, vec![3]);
    }

    #[test]
    fn other_session_sleep_is_neutral_in_principal_view() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(300).with_session_sleep_secs(30);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        let pages = [(1, "default"), (2, "sess-b")];

        let selected = suspender.select_other_session_pages_to_discard(
            base + Duration::from_secs(120),
            Some(1),
            None,
            &pages,
            HashSet::new(),
        );
        assert!(selected.is_empty());
    }

    #[test]
    fn other_session_sleep_disabled_when_zero() {
        let base = Instant::now();
        let mut suspender = TabSuspender::with_idle_timeout_secs(300).with_session_sleep_secs(0);
        suspender.mark_active(1, base);
        suspender.mark_active(2, base);
        let pages = [(1, "default"), (2, "sess-b")];

        let selected = suspender.select_other_session_pages_to_discard(
            base + Duration::from_secs(120),
            Some(1),
            Some("default"),
            &pages,
            HashSet::new(),
        );
        assert!(selected.is_empty());
    }

    #[test]
    fn default_session_sleep_is_180_seconds() {
        assert_eq!(DEFAULT_SESSION_SLEEP_SECS, 180);
    }
}
