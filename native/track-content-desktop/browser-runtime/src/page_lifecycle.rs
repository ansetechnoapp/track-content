//! Pure page wake, close, keyboard selection and dormant-restore lifecycle rules.
//!
//! Kept free of CEF/Win32 handles so every Lot P0 and Lot P2 invariant is
//! directly unit-tested without launching Chromium.

use crate::native_commands::{Selection, selected_page};
use std::collections::HashMap;

/// High positive ID range reserved for tabs restored directly in sleeping state.
/// Sequential CEF browser identifiers start at 1 and stay far below `1 << 30`.
pub(crate) const DORMANT_RESTORE_ID_BASE: i32 = 1 << 30;

/// Returns a deterministic, collision-free positive logical `page_id` for a
/// lazily restored sleeping tab at `restore_index`.
pub(crate) fn dormant_restore_page_id(restore_index: usize) -> i32 {
    DORMANT_RESTORE_ID_BASE.saturating_add(i32::try_from(restore_index).unwrap_or(0))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscardedPage {
    pub session_id: String,
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WakeIntent {
    pub session_id: String,
    pub url: String,
    pub title: String,
    pub detached: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WakeDecision {
    /// A Chromium browser creation is already in flight for this logical page.
    AlreadyWaking,
    /// Transitioned from `discarded` to `waking`; caller must spawn one browser.
    StartCreate(WakeIntent),
    /// The page is neither discarded nor waking.
    NotDiscarded,
}

/// Atomically transitions a sleeping page into the in-flight `waking` map.
///
/// A second wake or detach request arriving before `on_after_created` merges
/// `detached |= request_detached` without creating a duplicate Chromium tab.
pub(crate) fn begin_wake(
    discarded: &mut HashMap<i32, DiscardedPage>,
    waking: &mut HashMap<i32, WakeIntent>,
    page_id: i32,
    detached: bool,
) -> WakeDecision {
    if let Some(intent) = waking.get_mut(&page_id) {
        intent.detached |= detached;
        return WakeDecision::AlreadyWaking;
    }
    let Some(page) = discarded.remove(&page_id) else {
        return WakeDecision::NotDiscarded;
    };
    let intent = WakeIntent {
        session_id: page.session_id,
        url: page.url,
        title: page.title,
        detached,
    };
    waking.insert(page_id, intent.clone());
    WakeDecision::StartCreate(intent)
}

/// Finalizes an in-flight wake when Chromium admits the replacement browser.
pub(crate) fn complete_wake(
    waking: &mut HashMap<i32, WakeIntent>,
    page_id: i32,
) -> Option<WakeIntent> {
    waking.remove(&page_id)
}

/// Rolls back a failed wake so the sleeping tab is never lost.
pub(crate) fn fail_wake(
    waking: &mut HashMap<i32, WakeIntent>,
    discarded: &mut HashMap<i32, DiscardedPage>,
    page_id: i32,
) -> Option<DiscardedPage> {
    let intent = waking.remove(&page_id)?;
    let restored = DiscardedPage {
        session_id: intent.session_id,
        url: intent.url,
        title: intent.title,
    };
    discarded.insert(page_id, restored.clone());
    Some(restored)
}

/// Picks the neighbor tab to activate when `closing_page_id` closes, strictly
/// scoped to the same session so closing a tab never jumps to another account.
/// Returns `None` when `closing_page_id` is the last tab of its session.
pub(crate) fn next_page_in_session_on_close(
    page_order: &[i32],
    page_sessions: &HashMap<i32, String>,
    closing_page_id: i32,
) -> Option<i32> {
    let session = page_sessions.get(&closing_page_id)?;
    let session_pages: Vec<i32> = page_order
        .iter()
        .copied()
        .filter(|id| page_sessions.get(id) == Some(session))
        .collect();
    let pos = session_pages.iter().position(|id| *id == closing_page_id)?;
    if session_pages.len() <= 1 {
        return None;
    }
    if pos > 0 {
        session_pages.get(pos - 1).copied()
    } else {
        session_pages.get(pos + 1).copied()
    }
}

/// Resolves `Ctrl+Tab`, `Ctrl+Shift+Tab`, and `Ctrl+1..8` strictly within the
/// active tab's session so keyboard navigation never wakes another session.
pub(crate) fn select_page_in_session(
    page_order: &[i32],
    page_sessions: &HashMap<i32, String>,
    active_page_id: Option<i32>,
    selection: Selection,
) -> Option<i32> {
    let Some(active_session) = active_page_id.and_then(|id| page_sessions.get(&id)) else {
        return selected_page(page_order, active_page_id, selection);
    };
    let session_order: Vec<i32> = page_order
        .iter()
        .copied()
        .filter(|id| page_sessions.get(id) == Some(active_session))
        .collect();
    if session_order.is_empty() {
        return None;
    }
    selected_page(&session_order, active_page_id, selection)
}

/// Keeps a previously known URL when a waking frame temporarily reports `""`
/// or `"about:blank"` before navigation commits.
pub(crate) fn merge_non_empty_url(existing: &str, candidate: &str) -> String {
    let prev = existing.trim();
    let next = candidate.trim();
    if next.is_empty() || (next == "about:blank" && !prev.is_empty() && prev != "about:blank") {
        existing.to_owned()
    } else {
        candidate.to_owned()
    }
}

/// Enforces `MAX_PAGES` across both live and sleeping tabs (`page_order.len()`).
pub(crate) fn has_room_for_new_page(page_order_len: usize, max_pages: usize) -> bool {
    page_order_len < max_pages
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_discarded(session: &str, url: &str) -> DiscardedPage {
        DiscardedPage {
            session_id: session.to_owned(),
            url: url.to_owned(),
            title: "Sample".to_owned(),
        }
    }

    #[test]
    fn double_wake_same_page_creates_only_one_browser_and_merges_detach_intent() {
        let mut discarded = HashMap::from([(42, sample_discarded("work", "https://example.org/a"))]);
        let mut waking = HashMap::new();

        let first = begin_wake(&mut discarded, &mut waking, 42, false);
        assert!(matches!(
            first,
            WakeDecision::StartCreate(ref intent) if !intent.detached && intent.url == "https://example.org/a"
        ));
        assert!(!discarded.contains_key(&42));

        let second = begin_wake(&mut discarded, &mut waking, 42, false);
        assert_eq!(second, WakeDecision::AlreadyWaking);

        // Detach arriving while wake is in flight promotes intent without spawning a second browser.
        let third = begin_wake(&mut discarded, &mut waking, 42, true);
        assert_eq!(third, WakeDecision::AlreadyWaking);

        let completed = complete_wake(&mut waking, 42).expect("in-flight wake");
        assert!(completed.detached);
        assert!(waking.is_empty());
    }

    #[test]
    fn wake_then_detach_promotes_intent_without_duplicate_creation() {
        let mut discarded = HashMap::from([(7, sample_discarded("sess-b", "https://flow.google.com/"))]);
        let mut waking = HashMap::new();

        assert!(matches!(
            begin_wake(&mut discarded, &mut waking, 7, false),
            WakeDecision::StartCreate(_)
        ));
        assert_eq!(
            begin_wake(&mut discarded, &mut waking, 7, true),
            WakeDecision::AlreadyWaking
        );
        let intent = complete_wake(&mut waking, 7).unwrap();
        assert!(intent.detached);
        assert_eq!(intent.session_id, "sess-b");
    }

    #[test]
    fn failed_wake_restores_page_into_discarded_map() {
        let mut discarded = HashMap::from([(9, sample_discarded("default", "https://example.org/x"))]);
        let mut waking = HashMap::new();

        assert!(matches!(
            begin_wake(&mut discarded, &mut waking, 9, false),
            WakeDecision::StartCreate(_)
        ));
        assert!(discarded.is_empty());

        let restored = fail_wake(&mut waking, &mut discarded, 9).expect("restored page");
        assert_eq!(restored.url, "https://example.org/x");
        assert!(waking.is_empty());
        assert_eq!(discarded.get(&9), Some(&restored));
    }

    #[test]
    fn closing_active_tab_next_to_sleeping_neighbor_selects_same_session_neighbor_without_home_fallback() {
        let order = vec![10, 20, 30, 40];
        let sessions = HashMap::from([
            (10, "default".to_owned()),
            (20, "work".to_owned()),
            (30, "default".to_owned()),
            (40, "work".to_owned()),
        ]);

        // Closing 30 in "default" selects 10 (not 20 from "work").
        assert_eq!(next_page_in_session_on_close(&order, &sessions, 30), Some(10));
        // Closing 20 (first in "work") selects 40 (next in "work").
        assert_eq!(next_page_in_session_on_close(&order, &sessions, 20), Some(40));
    }

    #[test]
    fn closing_last_tab_in_session_returns_none_to_reopen_home_in_same_session() {
        let order = vec![10, 20, 30];
        let sessions = HashMap::from([
            (10, "default".to_owned()),
            (20, "solo".to_owned()),
            (30, "default".to_owned()),
        ]);
        assert_eq!(next_page_in_session_on_close(&order, &sessions, 20), None);
    }

    #[test]
    fn ctrl_tab_cycles_only_within_active_session() {
        let order = vec![1, 2, 3, 4, 5];
        let sessions = HashMap::from([
            (1, "default".to_owned()),
            (2, "work".to_owned()),
            (3, "default".to_owned()),
            (4, "work".to_owned()),
            (5, "work".to_owned()),
        ]);

        assert_eq!(
            select_page_in_session(&order, &sessions, Some(1), Selection::Next),
            Some(3)
        );
        assert_eq!(
            select_page_in_session(&order, &sessions, Some(3), Selection::Next),
            Some(1)
        );
        assert_eq!(
            select_page_in_session(&order, &sessions, Some(2), Selection::Last),
            Some(5)
        );
        assert_eq!(
            select_page_in_session(&order, &sessions, Some(4), Selection::Index(0)),
            Some(2)
        );
    }

    #[test]
    fn merge_non_empty_url_preserves_existing_url_on_blank_frame() {
        assert_eq!(
            merge_non_empty_url("https://www.youtube.com/watch?v=1", ""),
            "https://www.youtube.com/watch?v=1"
        );
        assert_eq!(
            merge_non_empty_url("https://www.youtube.com/watch?v=1", "about:blank"),
            "https://www.youtube.com/watch?v=1"
        );
        assert_eq!(
            merge_non_empty_url("https://www.youtube.com/watch?v=1", "https://example.org/new"),
            "https://example.org/new"
        );
        assert_eq!(
            merge_non_empty_url("", "about:blank"),
            "about:blank"
        );
    }

    #[test]
    fn dormant_restore_ids_are_positive_distinct_and_disjoint_from_cef_ids() {
        let mut seen = std::collections::HashSet::new();
        for idx in 0..32 {
            let id = dormant_restore_page_id(idx);
            assert!(id >= DORMANT_RESTORE_ID_BASE);
            assert!(id > 100_000);
            assert!(seen.insert(id));
        }
    }

    #[test]
    fn page_limit_counts_total_pages_including_sleeping_ones() {
        assert!(has_room_for_new_page(31, 32));
        assert!(!has_room_for_new_page(32, 32));
        assert!(!has_room_for_new_page(33, 32));
    }
}
