//! Garde d'écriture partagée des agents : zone `TimelineAll` réservée, point de retour avant
//! modification, puis annonce des clips touchés à l'application ouverte.

use super::composition::Composition;
use super::store::StudioStore;
use super::timeline_diff::compute_composition_diff;
use crate::events::cli_notify::{ChangeFocus, notify_composition_changed_with_focus};
use crate::workspace_leases::scoped::{ScopedZoneLease, resolve_cli_owner};
use crate::workspace_leases::snapshots::{
    finalize_checkpoint_after_revision, record_composition_checkpoint,
};
use crate::workspace_leases::{
    LeaseAcquireRequest, LeaseOwnerKind, LeaseScopeKind, active_account_id,
};

const DEFAULT_OWNER_ID: &str = "cli_timeline";
const DEFAULT_OWNER_LABEL: &str = "Agent Timeline";
/// Au-delà, l'interface n'a pas besoin de la liste complète pour se repérer.
const MAX_AFFECTED_CLIP_IDS: usize = 50;

/// Zone réservée le temps d'une écriture agent ; libérée à la sortie de portée.
pub struct TimelineWriteGuard {
    lease: Option<ScopedZoneLease>,
    checkpoint: String,
}

impl TimelineWriteGuard {
    /// Rattache le point de retour à la révision enregistrée.
    pub fn finish(&self, saved: &Composition) {
        if self.checkpoint.is_empty() {
            return;
        }
        if let Some(lease_id) = self.lease.as_ref().and_then(ScopedZoneLease::lease_id) {
            let _ = finalize_checkpoint_after_revision(
                None,
                lease_id,
                &saved.composition_id,
                saved.revision,
            );
        }
    }
}

/// Réserve la chronologie sans créer de point de retour (annulation d'un point existant).
pub fn lease_timeline(
    project_id: &str,
    composition_id: &str,
    summary: &str,
) -> Result<TimelineWriteGuard, String> {
    // Les tests n'ouvrent jamais la base de réservations du profil.
    if cfg!(test) {
        return Ok(TimelineWriteGuard {
            lease: None,
            checkpoint: String::new(),
        });
    }
    let (owner_id, owner_label) = resolve_cli_owner(DEFAULT_OWNER_ID, DEFAULT_OWNER_LABEL);
    let lease = ScopedZoneLease::acquire(
        LeaseAcquireRequest {
            account_id: None,
            project_id: project_id.to_owned(),
            scope_kind: Some(LeaseScopeKind::TimelineAll),
            resource_id: Some(composition_id.to_owned()),
            owner_kind: Some(LeaseOwnerKind::Agent),
            owner_id,
            owner_label,
            owner_pid: Some(std::process::id()),
            mode: None,
            task_summary: summary.to_owned(),
            ttl_ms: None,
            progress_current: None,
            progress_total: None,
        },
        None,
        true,
    )
    .map_err(|error| error.message)?;
    Ok(TimelineWriteGuard {
        lease: Some(lease),
        checkpoint: String::new(),
    })
}

/// Réserve la chronologie et mémorise `composition`, son état avant modification.
pub fn begin_timeline_write(
    project_id: &str,
    composition: &Composition,
    summary: &str,
) -> Result<TimelineWriteGuard, String> {
    let mut guard = lease_timeline(project_id, &composition.composition_id, summary)?;
    let (owner_id, owner_label) = resolve_cli_owner(DEFAULT_OWNER_ID, DEFAULT_OWNER_LABEL);
    if let Some(lease_id) = guard.lease.as_ref().and_then(ScopedZoneLease::lease_id) {
        guard.checkpoint = record_composition_checkpoint(
            None,
            lease_id,
            &active_account_id(),
            project_id,
            composition,
            &owner_id,
            &owner_label,
            summary,
        )
        .unwrap_or_default();
    }
    Ok(guard)
}

/// Clips ajoutés, retirés ou modifiés, et l'instant du premier encore présent.
pub fn affected_clips(before: &Composition, saved: &Composition) -> (Vec<String>, Option<i64>) {
    let entries = compute_composition_diff(before, saved).entries;
    let focus = entries
        .iter()
        .filter(|entry| entry.change_kind != "removed")
        .map(|entry| entry.start_us)
        .min();
    let mut clip_ids: Vec<String> = Vec::new();
    for entry in entries {
        if clip_ids.len() == MAX_AFFECTED_CLIP_IDS {
            break;
        }
        if !clip_ids.contains(&entry.clip_id) {
            clip_ids.push(entry.clip_id);
        }
    }
    (clip_ids, focus)
}

/// Annonce une écriture agent, avec les clips touchés et l'instant à montrer.
/// `target_clip_id` passe en tête : une recette de scène modifiée ne se voit pas toujours au diff.
pub fn notify_agent_write(
    before: Option<&Composition>,
    saved: &Composition,
    summary: &str,
    target_clip_id: Option<&str>,
) {
    let (mut affected_clip_ids, mut focus_timecode_us) = before
        .map(|before| affected_clips(before, saved))
        .unwrap_or_default();
    if let Some(target) = target_clip_id {
        affected_clip_ids.retain(|clip_id| clip_id != target);
        affected_clip_ids.insert(0, target.to_owned());
        focus_timecode_us = saved
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == target)
            .map(|clip| clip.start_us)
            .or(focus_timecode_us);
    }
    let (_, agent_label) = resolve_cli_owner(DEFAULT_OWNER_ID, "Agent Studio");
    notify_composition_changed_with_focus(
        &saved.project_id,
        &saved.composition_id,
        saved.revision,
        false,
        &ChangeFocus {
            timecode_us: focus_timecode_us,
            summary: Some(summary),
            agent_label: Some(&agent_label),
            affected_clip_ids: &affected_clip_ids,
        },
    );
}

/// Enregistre une composition modifiée par un agent : zone réservée, point de retour, annonce.
/// `composition` porte la révision lue ; `save_composition` refuse si elle est périmée.
pub fn commit_agent_write(
    store: &mut StudioStore,
    composition: &Composition,
    summary: &str,
) -> Result<Composition, String> {
    let before = store.get_composition(&composition.project_id, &composition.composition_id)?;
    let guard = match &before {
        Some(before) => Some(begin_timeline_write(
            &composition.project_id,
            before,
            summary,
        )?),
        None => None,
    };
    let saved = store.save_composition(composition)?;
    if let Some(guard) = &guard {
        guard.finish(&saved);
    }
    notify_agent_write(before.as_ref(), &saved, summary, None);
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::VideoClip;

    fn clip(clip_id: &str, start_us: i64) -> VideoClip {
        VideoClip {
            clip_id: clip_id.to_owned(),
            asset_id: "a1".to_owned(),
            track_id: "Video".to_owned(),
            start_us,
            duration_us: 1_000_000,
            source_in_us: 0,
        }
    }

    #[test]
    fn affected_clips_lists_changes_and_focuses_the_first_remaining_clip() {
        let mut before = Composition::blank("p1", "Demo");
        before.video_clips = vec![clip("removed", 0), clip("moved", 2_000_000)];
        let mut after = before.clone();
        after.video_clips = vec![clip("moved", 5_000_000), clip("added", 8_000_000)];

        let (mut clip_ids, focus) = affected_clips(&before, &after);
        clip_ids.sort();
        assert_eq!(clip_ids, ["added", "moved", "removed"]);
        assert_eq!(focus, Some(5_000_000));
    }

    #[test]
    fn guard_is_inert_under_test() {
        let composition = Composition::blank("p1", "Demo");
        let guard = begin_timeline_write("p1", &composition, "Essai").expect("garde");
        assert!(guard.lease.is_none() && guard.checkpoint.is_empty());
        guard.finish(&composition);
    }
}
