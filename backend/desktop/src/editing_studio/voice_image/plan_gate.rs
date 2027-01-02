//! Le plan actif décide si des images peuvent déjà entrer dans la timeline.

use std::collections::HashSet;

use crate::editing_studio::Composition;
use crate::storage::Database;

const COVERAGE_STEP: &str = "visual_coverage_check";

/// Statut de l'étape 11 tant qu'elle n'est pas close. `None` : pas de plan, ou étape close.
pub fn pending_coverage_status(database: &Database, project_id: &str) -> Option<String> {
    database
        .connection
        .query_row(
            "SELECT s.status FROM active_plan_steps s
             JOIN active_plans p ON p.plan_id = s.plan_id
             WHERE p.project_id = ?1 AND s.step_key = ?2
               AND p.status NOT IN ('completed', 'cancelled', 'archived')
               AND s.status NOT IN ('done', 'skipped')",
            rusqlite::params![project_id, COVERAGE_STEP],
            |row| row.get(0),
        )
        .ok()
}

fn visual_media(composition: &Composition) -> HashSet<(&str, &str)> {
    let images = composition
        .image_clips
        .iter()
        .map(|clip| (clip.clip_id.as_str(), clip.asset_id.as_str()));
    let videos = composition
        .video_clips
        .iter()
        .map(|clip| (clip.clip_id.as_str(), clip.asset_id.as_str()));
    images.chain(videos).collect()
}

/// Clips image ou vidéo ajoutés, ou dont le média a changé. Couper ou déplacer ne compte pas.
pub fn adds_visual_media(before: &Composition, after: &Composition) -> bool {
    let known: HashSet<&str> = visual_media(before).into_iter().map(|(_, asset)| asset).collect();
    visual_media(after)
        .into_iter()
        .any(|(_, asset)| !known.contains(asset))
}

/// Refuse à un agent de poser des images avant la Porte B. Le Studio (une personne) n'appelle
/// jamais cette garde.
pub fn refuse_early_visuals(
    database: &Database,
    before: &Composition,
    after: &Composition,
    user_authorization: Option<&str>,
) -> Result<(), String> {
    let authorized = user_authorization.is_some_and(|reason| reason.trim().chars().count() >= 10);
    if authorized || !adds_visual_media(before, after) {
        return Ok(());
    }
    let Some(status) = pending_coverage_status(database, &after.project_id) else {
        return Ok(());
    };
    Err(format!(
        "VOICE_IMAGE_GATE_CLOSED: l'étape 11 ({COVERAGE_STEP}) est `{status}`. Les images entrent dans la timeline après le contrat voix-image et la Porte B (`editing-studio voice-image check {}`). Si la personne l'a demandé, renseigne `user_authorization` avec sa raison.",
        after.project_id
    ))
}
