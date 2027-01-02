//! Gardes Storyboard appliqués lors du transfert Visuels -> Timeline (`script_visuals_transfer.rs`).
//!
//! Autonome dans `tc-studio` (aucune dépendance sur `active_planner` ou `ui_bridge`) :
//! lit l'état Storyboard persisté dans `StoryboardStore` et la politique de pause
//! synchronisée dans `Database::setting_value`.

use std::collections::HashSet;
use std::path::Path;

use super::store::StoryboardStore;
use super::{
    HOOK_WINDOW_US, StoryboardCommentRecord, StoryboardPlanView, derive_plans_from_document,
    normalize_storyboard_pause_mode, storyboard_pause_mode_from_bool,
};
use crate::editing_studio::{Composition, ScriptVisualDocument, ScriptVisualPlacement};
use crate::editing_studio::voice_image::plan_gate::pending_coverage_status;
use crate::storage::Database;

fn pause_mode_setting_key(project_id: &str) -> String {
    format!("storyboard.pause_mode.{project_id}")
}

fn pause_bool_setting_key(project_id: &str) -> String {
    format!("storyboard.pause_after.{project_id}")
}

pub fn read_persisted_pause_mode(db: &Database, project_id: &str) -> String {
    // Source canonique prioritaire : `active_plans.review_policy_json` (repli gracieux si la table est absente).
    let plan_policy_raw: Option<String> = db
        .connection
        .query_row(
            "SELECT review_policy_json FROM active_plans WHERE project_id=?1 ORDER BY updated_at_ms DESC LIMIT 1",
            rusqlite::params![project_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten();
    if let Some(raw_json) = plan_policy_raw
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_json)
    {
        if let Some(raw) = val.get("storyboardPauseMode").and_then(|v| v.as_str())
            && let Some(norm) = normalize_storyboard_pause_mode(raw)
        {
            return norm.to_owned();
        }
        if let Some(flag) = val.get("pauseAfterStoryboard").and_then(|v| v.as_bool()) {
            return storyboard_pause_mode_from_bool(flag).to_owned();
        }
    }
    if let Ok(Some(val)) = db.setting_value(&pause_mode_setting_key(project_id))
        && let Some(raw) = val.as_str()
        && let Some(norm) = normalize_storyboard_pause_mode(raw)
    {
        return norm.to_owned();
    }
    let legacy_bool = db
        .setting_value(&pause_bool_setting_key(project_id))
        .ok()
        .flatten()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    storyboard_pause_mode_from_bool(legacy_bool).to_owned()
}

fn is_blocking_comment_open(comment: &StoryboardCommentRecord) -> bool {
    matches!(comment.kind.as_str(), "correct" | "redo")
        && matches!(
            comment.status.as_str(),
            "pending" | "in_progress" | "to_verify"
        )
}

fn comment_targets_plan(comment: &StoryboardCommentRecord, plan: &StoryboardPlanView) -> bool {
    match comment.scope_kind.as_str() {
        "film" => true,
        "act" => comment.act_id.as_deref().is_some_and(|a| a == "all" || a == plan.act_id),
        _ => {
            comment.plan_id.as_deref() == Some(plan.plan_id.as_str())
                || comment.target_ids.iter().any(|id| id == &plan.plan_id)
        }
    }
}

/// Vérifie les 3 garde-fous Storyboard avant transfert d'un placement vers la timeline :
/// 1. `PAUSE_AFTER_STORYBOARD_BLOCKED` selon `off | hook_only | full_board`
/// 2. `STORYBOARD_COMMENT_OPEN` si une remarque `correct`/`redo` ouverte touche le plan, son acte ou le film
/// 3. `STORYBOARD_AUDIT_REQUIRED` en mode `off` (Auto continu) si un storyboard existe déjà pour cette
///    chronologie et que le plan couvert n'a ni `agent_audited` (empreinte fraîche) ni `human_approved`.
///
/// Préserve 100 % des tests legacy sans `StoryboardStore` : si aucune donnée storyboard n'est stockée
/// et la pause est `off`, retourne `Ok(())`.
pub fn enforce_storyboard_transfer_guards_with_store(
    sb: &StoryboardStore,
    pause_mode: &str,
    project_id: &str,
    composition_id: &str,
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    composition: Option<&Composition>,
) -> Result<(), String> {
    let mode = normalize_storyboard_pause_mode(pause_mode).unwrap_or("off");
    let has_storyboard = sb.has_stored_storyboard_data(project_id, composition_id)?;
    if !has_storyboard && mode == "off" {
        return Ok(());
    }

    let meta = sb.list_plan_meta(project_id, composition_id)?;
    let verdicts = sb.list_verdicts(project_id, composition_id)?;
    let comments = sb.list_comments(project_id, composition_id)?;
    let opened = sb
        .list_opened_plan_ids(project_id, composition_id)
        .unwrap_or_else(|_| HashSet::new());

    let plans = derive_plans_from_document(document, composition, &meta, &verdicts, &comments, &opened);
    let covered_plans: Vec<&StoryboardPlanView> = plans
        .iter()
        .filter(|plan| {
            let matches_passage = !placement.passage_ids.is_empty()
                && plan
                    .passage_ids
                    .iter()
                    .any(|pid| placement.passage_ids.iter().any(|pp| pp == pid));
            let overlaps_time =
                plan.start_us < placement.end_us && plan.end_us > placement.start_us;
            matches_passage || overlaps_time
        })
        .collect();

    // 1. Remarques humaines bloquantes ouvertes (toujours bloquantes, même en mode Auto continu).
    let blocking_comments: Vec<&StoryboardCommentRecord> = comments
        .iter()
        .filter(|c| is_blocking_comment_open(c))
        .collect();
    if !blocking_comments.is_empty() {
        let film_blocked = blocking_comments.iter().any(|c| c.scope_kind == "film");
        let plan_blocked = covered_plans.iter().any(|plan| {
            blocking_comments
                .iter()
                .any(|c| comment_targets_plan(c, plan))
        });
        if film_blocked || plan_blocked {
            return Err(
                "STORYBOARD_COMMENT_OPEN: une remarque humaine de correction/refonte est encore ouverte sur ce plan ou cet acte. Traite-la avant le transfert."
                    .to_owned(),
            );
        }
    }

    // 2. Politique de pause humaine (`hook_only` ou `full_board`).
    if mode != "off" {
        let missing_approval = covered_plans.iter().any(|plan| {
            let required = mode == "full_board" || plan.start_us < HOOK_WINDOW_US;
            required && !plan.human_approved
        });
        let empty_hook_pause =
            covered_plans.is_empty() && (mode == "full_board" || placement.start_us < HOOK_WINDOW_US);
        if missing_approval || empty_hook_pause {
            let label = if mode == "hook_only" {
                "Hook 0–30 s"
            } else {
                "storyboard complet"
            };
            return Err(format!(
                "PAUSE_AFTER_STORYBOARD_BLOCKED: validation humaine requise ({label}) avant transfert sur la timeline."
            ));
        }
    }

    // 3. Mode Auto continu (`off`) avec storyboard actif : exige `agent_audited` frais ou `human_approved`.
    if mode == "off" && has_storyboard {
        let unaudited: Vec<u32> = covered_plans
            .iter()
            .filter(|plan| !plan.human_approved && plan.approval_status != "agent_audited")
            .map(|plan| plan.sequence)
            .collect();
        if !unaudited.is_empty() {
            return Err(format!(
                "STORYBOARD_AUDIT_REQUIRED: plan(s) {:?} non audités ou modifiés depuis le dernier audit. Lance `editing-studio storyboard render-sheet` puis `audit-mark` avant le transfert.",
                unaudited
            ));
        }
    }

    Ok(())
}

/// Point d'entrée isolable par chemin SQLite (repli `Database::open()` si `None`).
/// Propage toute erreur d'ouverture SQLite (zéro fail-open).
pub fn enforce_storyboard_transfer_guards_at(
    db_path: Option<&Path>,
    project_id: &str,
    composition_id: &str,
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    composition: Option<&Composition>,
) -> Result<(), String> {
    let db = match db_path {
        Some(path) => {
            let connection = rusqlite::Connection::open(path).map_err(|e| {
                format!(
                    "Ouverture SQLite des gardes storyboard impossible ({}) : {e}",
                    path.display()
                )
            })?;
            Database { connection }
        }
        None => Database::open()?,
    };
    let pause_mode = read_persisted_pause_mode(&db, project_id);
    let pending_coverage = pending_coverage_status(&db, project_id);
    let sb = StoryboardStore::from_database(db)?;
    // Sans storyboard enregistré, la garde ci-dessous laisse passer les projets sans plan.
    // Avec un plan en cours, l'absence de storyboard est justement ce qu'il faut refuser.
    if let Some(status) = pending_coverage
        && pause_mode == "off"
        && !sb.has_stored_storyboard_data(project_id, composition_id)?
    {
        return Err(format!(
            "STORYBOARD_AUDIT_REQUIRED: aucun storyboard audité alors que l'étape 11 (visual_coverage_check) est `{status}`. Renseigne le contrat voix-image, puis `render-sheet` et `audit-mark`."
        ));
    }
    enforce_storyboard_transfer_guards_with_store(
        &sb,
        &pause_mode,
        project_id,
        composition_id,
        document,
        placement,
        composition,
    )
}

/// Point d'entrée par défaut ouvrant les stores standards de l'application.
pub fn enforce_storyboard_transfer_guards(
    project_id: &str,
    composition_id: &str,
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    composition: Option<&Composition>,
) -> Result<(), String> {
    enforce_storyboard_transfer_guards_at(
        None,
        project_id,
        composition_id,
        document,
        placement,
        composition,
    )
}
