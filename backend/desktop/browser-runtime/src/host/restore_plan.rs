//! Machine à états pure de restauration des onglets au démarrage CEF (Protocole 14).
//!
//! Distingue explicitement les créations explicites/popups survenant pendant une
//! restauration en cours (`RejectDuringRestore`, fermeture silencieuse sans
//! `Event::Error` parasite) des véritables violations d'index de restauration (`Reject`).

use crate::protocol::MAX_PAGES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BeginRestoreOutcome {
    Started,
    Duplicate,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BrowserAdmission {
    RestoreSlot(usize),
    NewPage,
    PageReplacement(i32),
    IgnoreUnrequested,
    /// Popup ou onglet explicite survenu pendant une restauration initiale en cours :
    /// rejeté silencieusement sans émettre de faux `Event::Error` ni altérer les slots.
    RejectDuringRestore,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RestoreProgress {
    Pending,
    Complete,
}

pub(super) fn begin_restore(
    restore_plan: &mut Option<(usize, usize)>,
    restore_target: &mut Option<(usize, usize)>,
    restore_slots: &mut Option<Vec<Option<i32>>>,
    page_order: &[i32],
    browser_count: usize,
    plan: (usize, usize),
) -> BeginRestoreOutcome {
    let (active_index, page_count) = plan;
    if !(2..=MAX_PAGES).contains(&page_count) || active_index >= page_count {
        return BeginRestoreOutcome::Rejected;
    }
    if *restore_plan == Some(plan) {
        return BeginRestoreOutcome::Duplicate;
    }
    if restore_plan.is_some() || restore_target.is_some() || browser_count != 1 {
        return BeginRestoreOutcome::Rejected;
    }
    *restore_plan = Some(plan);
    *restore_target = Some(plan);
    let mut slots = vec![None; page_count];
    if let Some(first) = page_order.first().copied() {
        slots[active_index] = Some(first);
    }
    *restore_slots = Some(slots);
    BeginRestoreOutcome::Started
}

pub(super) fn assign_restore_slot(
    restore_target: &mut Option<(usize, usize)>,
    restore_slots: &mut Option<Vec<Option<i32>>>,
    page_order: &mut Vec<i32>,
    active_page_id: &mut Option<i32>,
    index: usize,
    page_id: i32,
) -> Option<RestoreProgress> {
    let (active_index, expected) = (*restore_target)?;
    let slots = restore_slots.as_mut()?;
    if index >= expected || index >= slots.len() || slots[index].is_some() {
        return None;
    }
    slots[index] = Some(page_id);
    if index == active_index && active_page_id.is_none() {
        *active_page_id = Some(page_id);
    }
    if !slots.iter().all(Option::is_some) {
        return Some(RestoreProgress::Pending);
    }
    *page_order = slots
        .iter()
        .map(|id| id.expect("checked filled restore slot"))
        .collect();
    *active_page_id = page_order.get(active_index).copied();
    *restore_target = None;
    Some(RestoreProgress::Complete)
}

pub(super) fn classify_browser_creation(
    explicit_creation: bool,
    restore_index: Option<usize>,
    restore_target: Option<(usize, usize)>,
    restore_slot_available: bool,
) -> BrowserAdmission {
    if !explicit_creation && restore_index.is_none() {
        return BrowserAdmission::IgnoreUnrequested;
    }
    match (restore_target, restore_index) {
        (Some((_, expected)), Some(index)) if index < expected && restore_slot_available => {
            BrowserAdmission::RestoreSlot(index)
        }
        (Some(_), None) => BrowserAdmission::RejectDuringRestore,
        (Some(_), Some(_)) | (None, Some(_)) => BrowserAdmission::Reject,
        (None, None) => BrowserAdmission::NewPage,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BeginRestoreOutcome, BrowserAdmission, RestoreProgress, assign_restore_slot,
        begin_restore, classify_browser_creation,
    };
    use crate::page_lifecycle::dormant_restore_page_id;
    use std::collections::HashSet;

    #[test]
    fn prearmed_restore_ignores_cef_profile_pages_before_the_shell_snapshot() {
        assert_eq!(
            classify_browser_creation(false, None, Some((1, 3)), false),
            BrowserAdmission::IgnoreUnrequested,
        );
    }

    #[test]
    fn restore_accepts_only_explicit_pages_with_open_slots() {
        assert_eq!(
            classify_browser_creation(true, Some(0), Some((1, 3)), true),
            BrowserAdmission::RestoreSlot(0),
        );
        assert_eq!(
            classify_browser_creation(true, None, Some((1, 3)), false),
            BrowserAdmission::RejectDuringRestore,
        );
        assert_eq!(
            classify_browser_creation(true, Some(3), Some((1, 3)), true),
            BrowserAdmission::Reject,
        );
        assert_eq!(
            classify_browser_creation(true, Some(0), Some((1, 3)), false),
            BrowserAdmission::Reject,
        );
    }

    #[test]
    fn normal_explicit_tabs_remain_available_after_restore() {
        assert_eq!(
            classify_browser_creation(true, None, None, false),
            BrowserAdmission::NewPage,
        );
        assert_eq!(
            classify_browser_creation(false, None, None, false),
            BrowserAdmission::IgnoreUnrequested,
        );
    }

    #[test]
    fn prearmed_restore_rejects_an_unindexed_popup_silently_then_finishes_in_snapshot_order() {
        let plan = (1, 2);
        let mut restore_plan = Some(plan);
        let mut restore_target = Some(plan);
        let mut restore_slots = Some(vec![None, None]);
        let mut page_order = Vec::new();
        let mut active_page_id = None;

        // Protocol 14: initial browser fills `active_index` (slot 1).
        assert_eq!(
            classify_browser_creation(true, Some(1), restore_target, true),
            BrowserAdmission::RestoreSlot(1),
        );
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                1,
                202,
            ),
            Some(RestoreProgress::Pending),
        );
        assert_eq!(active_page_id, Some(202));

        let before_unindexed = (
            restore_plan,
            restore_target,
            restore_slots.clone(),
            page_order.clone(),
            active_page_id,
        );
        assert_eq!(
            classify_browser_creation(true, None, restore_target, false),
            BrowserAdmission::RejectDuringRestore,
        );
        assert_eq!(
            (
                restore_plan,
                restore_target,
                restore_slots.clone(),
                page_order.clone(),
                active_page_id,
            ),
            before_unindexed,
        );

        assert_eq!(
            begin_restore(
                &mut restore_plan,
                &mut restore_target,
                &mut restore_slots,
                &page_order,
                2,
                plan,
            ),
            BeginRestoreOutcome::Duplicate,
        );
        assert_eq!(restore_slots, Some(vec![None, Some(202)]));

        assert_eq!(
            classify_browser_creation(true, Some(0), restore_target, true),
            BrowserAdmission::RestoreSlot(0),
        );
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                0,
                101,
            ),
            Some(RestoreProgress::Complete),
        );
        assert_eq!(page_order, vec![101, 202]);
        assert_eq!(active_page_id, Some(202));
        assert_eq!(restore_target, None);
    }

    #[test]
    fn lazy_restore_with_active_index_3_of_7_loads_only_slot_3_and_keeps_exact_order() {
        let plan = (3, 7);
        let mut restore_plan = None;
        let mut restore_target = None;
        let mut restore_slots = None;
        let mut page_order = vec![1];
        let mut active_page_id = None;

        assert_eq!(
            begin_restore(
                &mut restore_plan,
                &mut restore_target,
                &mut restore_slots,
                &page_order,
                1,
                plan,
            ),
            BeginRestoreOutcome::Started,
        );
        assert_eq!(
            restore_slots,
            Some(vec![None, None, None, Some(1), None, None, None])
        );

        for idx in [0, 1, 2, 4, 5] {
            let dormant_id = dormant_restore_page_id(idx);
            assert_eq!(
                assign_restore_slot(
                    &mut restore_target,
                    &mut restore_slots,
                    &mut page_order,
                    &mut active_page_id,
                    idx,
                    dormant_id,
                ),
                Some(RestoreProgress::Pending),
            );
        }
        let last_dormant_id = dormant_restore_page_id(6);
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                6,
                last_dormant_id,
            ),
            Some(RestoreProgress::Complete),
        );

        let expected_order = vec![
            dormant_restore_page_id(0),
            dormant_restore_page_id(1),
            dormant_restore_page_id(2),
            1,
            dormant_restore_page_id(4),
            dormant_restore_page_id(5),
            dormant_restore_page_id(6),
        ];
        assert_eq!(page_order, expected_order);
        assert_eq!(active_page_id, Some(1));
        assert_eq!(restore_target, None);
        let unique: HashSet<i32> = page_order.iter().copied().collect();
        assert_eq!(unique.len(), 7);
    }
}
