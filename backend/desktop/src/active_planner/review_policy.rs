use serde_json::{Value, json};

use super::store::ActivePlannerStore;
use super::{ActivePlanStepRecord, PlannerError, PlannerResult, database_error, now_ms};
use crate::niche_forge::{AutoCheckSpec, GLOBAL_REVIEW_POLICY_SETTING_KEY, ReviewPolicy};
use crate::storage::Database;
use rusqlite::{OptionalExtension, params};

pub fn load_global_default_review_policy(database: &Database) -> ReviewPolicy {
    database
        .setting_value(GLOBAL_REVIEW_POLICY_SETTING_KEY)
        .ok()
        .flatten()
        .and_then(|val| serde_json::from_value::<ReviewPolicy>(val).ok())
        .and_then(|p| p.normalize().ok())
        .unwrap_or_default()
}

pub fn save_global_default_review_policy(
    database: &mut Database,
    policy: &ReviewPolicy,
) -> PlannerResult<ReviewPolicy> {
    let normalized = policy
        .clone()
        .normalize()
        .map_err(|e| PlannerError::invalid(e.to_string()))?;
    let val = serde_json::to_value(&normalized).map_err(|e| PlannerError::invalid(e.to_string()))?;
    database
        .set_setting_value(GLOBAL_REVIEW_POLICY_SETTING_KEY, &val)
        .map_err(|e| PlannerError::new("database_error", e))?;
    Ok(normalized)
}

pub fn resolve_effective_policy(
    store: &ActivePlannerStore,
    account_id: &str,
    channel_id: &str,
    explicit_override: Option<ReviewPolicy>,
) -> ReviewPolicy {
    if let Some(policy) = explicit_override.and_then(|p| p.normalize().ok()) {
        return policy;
    }
    let channel_raw: Option<String> = store
        .database
        .connection
        .query_row(
            "SELECT review_policy_json FROM niche_style_profiles WHERE account_id=?1 AND channel_id=?2 LIMIT 1",
            params![account_id, channel_id],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten();
    if let Some(raw) = channel_raw {
        let trimmed = raw.trim();
        if !trimmed.is_empty()
            && trimmed != "{}"
            && let Ok(parsed) = serde_json::from_str::<ReviewPolicy>(trimmed)
            && let Ok(norm) = parsed.normalize()
        {
            return norm;
        }
    }
    load_global_default_review_policy(&store.database)
}

fn set_human_gate_check(step: &mut ActivePlanStepRecord, enabled: bool) {
    step.requires_human_gate = enabled;
    if enabled {
        if !step
            .auto_checks
            .iter()
            .any(|c| c.kind == "human_decision_resolved")
        {
            step.auto_checks.push(AutoCheckSpec {
                kind: "human_decision_resolved".to_owned(),
                operator: "exists".to_owned(),
                value: json!(true),
                label: "Décision humaine validée".to_owned(),
            });
        }
    } else {
        step.auto_checks
            .retain(|c| c.kind != "human_decision_resolved");
    }
}

pub fn apply_review_policy_to_steps(steps: &mut [ActivePlanStepRecord], policy: &ReviewPolicy) {
    let storyboard_pause = policy.has_storyboard_pause();
    for step in steps.iter_mut() {
        if step.step_key == "visual_shot_list" {
            // Porte A (intention) reste sans pause humaine bloquante ; la pause illustrée vit en Porte B (étape 11).
            set_human_gate_check(step, false);
            step.decision_kind = None;
            continue;
        }
        if step.step_key == "visual_coverage_check" {
            set_human_gate_check(step, storyboard_pause);
            step.decision_kind = if storyboard_pause {
                Some("review_segment".to_owned())
            } else {
                None
            };
            continue;
        }
        if step.decision_kind.is_none() {
            continue;
        }
        match step.step_key.as_str() {
            "idea_angle_selection" => {
                if policy.mode == "full_auto_end_review" {
                    set_human_gate_check(step, policy.full_auto_keep_initial_angle_gate);
                } else {
                    set_human_gate_check(step, true);
                }
            }
            "thumbnail_variants_creation" => {
                if policy.mode == "full_auto_end_review" {
                    set_human_gate_check(step, false);
                } else {
                    set_human_gate_check(step, true);
                }
            }
            "human_segment_review" => {
                set_human_gate_check(step, true);
                if step.decision_kind.is_none() {
                    step.decision_kind = Some("review_segment".to_owned());
                }
                if policy.mode == "full_auto_end_review" {
                    step.objective = "Revue globale de fin de vidéo (mode Tout auto, zéro pause intermédiaire).".to_owned();
                } else {
                    step.objective = format!(
                        "Revue humaine segmentée (cadence {} s).",
                        policy.interval_sec
                    );
                }
            }
            "final_export_and_archive" => {
                set_human_gate_check(step, policy.keep_final_export_gate);
            }
            _ => {}
        }
    }
}

impl ActivePlannerStore {
    pub fn get_review_policy(
        &self,
        scope: &str,
        project_id: Option<&str>,
        channel_id: Option<&str>,
    ) -> PlannerResult<Value> {
        let context = self.active_context()?;
        let global = load_global_default_review_policy(&self.database);
        match scope {
            "global" => Ok(json!({
                "ok": true,
                "scope": "global",
                "policy": global,
                "effectivePolicy": global,
            })),
            "channel" => {
                let cid = channel_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| PlannerError::invalid("channelId requis pour scope=channel."))?;
                let effective = resolve_effective_policy(self, &context.account_id, cid, None);
                Ok(json!({
                    "ok": true,
                    "scope": "channel",
                    "channelId": cid,
                    "policy": effective,
                    "effectivePolicy": effective,
                }))
            }
            "project" => {
                let pid = project_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| PlannerError::invalid("projectId requis pour scope=project."))?;
                let plan = self.plan_in_scope(pid, &context)?;
                Ok(json!({
                    "ok": true,
                    "scope": "project",
                    "projectId": pid,
                    "channelId": plan.channel_id,
                    "policy": plan.review_policy,
                    "effectivePolicy": plan.review_policy,
                }))
            }
            other => Err(PlannerError::invalid(format!(
                "Scope review-policy inconnu : {other}."
            ))),
        }
    }

    pub fn set_review_policy(
        &mut self,
        scope: &str,
        project_id: Option<&str>,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> PlannerResult<Value> {
        self.ensure_unlocked()?;
        let context = self.active_context()?;
        let raw_policy = payload.get("policy").unwrap_or(payload);
        let parsed: ReviewPolicy = serde_json::from_value(raw_policy.clone())
            .map_err(|e| PlannerError::invalid(format!("Politique de revue invalide : {e}")))?;
        let normalized = parsed
            .normalize()
            .map_err(|e| PlannerError::invalid(e.to_string()))?;

        match scope {
            "global" => {
                let saved = save_global_default_review_policy(&mut self.database, &normalized)?;
                Ok(json!({
                    "ok": true,
                    "scope": "global",
                    "policy": saved,
                    "effectivePolicy": saved,
                }))
            }
            "channel" => {
                let cid = channel_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| PlannerError::invalid("channelId requis pour scope=channel."))?;
                let json_str = serde_json::to_string(&normalized)
                    .map_err(|e| PlannerError::invalid(e.to_string()))?;
                let now = now_ms();
                self.database
                    .connection
                    .execute(
                        "UPDATE niche_style_profiles SET review_policy_json=?1, updated_at_ms=?2 WHERE account_id=?3 AND channel_id=?4",
                        params![json_str, now, context.account_id, cid],
                    )
                    .map_err(database_error)?;
                Ok(json!({
                    "ok": true,
                    "scope": "channel",
                    "channelId": cid,
                    "policy": normalized,
                    "effectivePolicy": normalized,
                }))
            }
            "project" => {
                let pid = project_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| PlannerError::invalid("projectId requis pour scope=project."))?;
                let mut plan = self.plan_in_scope(pid, &context)?;
                let steps = self.steps_for(&plan.plan_id)?;
                let mut editable: Vec<ActivePlanStepRecord> = steps
                    .iter()
                    .filter(|s| matches!(s.status.as_str(), "pending" | "active" | "waiting_human"))
                    .cloned()
                    .collect();
                let was_waiting_gates: std::collections::HashSet<String> = editable
                    .iter()
                    .filter(|s| s.status == "waiting_human" && s.requires_human_gate)
                    .map(|s| s.step_id.clone())
                    .collect();
                apply_review_policy_to_steps(&mut editable, &normalized);

                let json_str = serde_json::to_string(&normalized)
                    .map_err(|e| PlannerError::invalid(e.to_string()))?;
                let now = now_ms();
                let mut pending_to_dismiss = Vec::new();
                let mut unlocked_phase: Option<String> = None;
                for step in &mut editable {
                    if was_waiting_gates.contains(&step.step_id) && !step.requires_human_gate {
                        if let Some(dec_id) = step.linked_decision_id.take() {
                            pending_to_dismiss.push(dec_id);
                        }
                        step.status = "active".to_owned();
                        step.updated_at_ms = now;
                        if unlocked_phase.is_none() {
                            unlocked_phase = Some(step.phase.clone());
                        }
                    }
                }
                self.database
                    .connection
                    .execute(
                        "UPDATE active_plans SET review_policy_json=?1, updated_at_ms=?2 WHERE plan_id=?3",
                        params![json_str, now, plan.plan_id],
                    )
                    .map_err(database_error)?;
                plan.review_policy = normalized.clone();
                plan.updated_at_ms = now;
                let pause_enabled = normalized.has_storyboard_pause();
                self.database
                    .set_setting_value(
                        &format!("storyboard.pause_mode.{pid}"),
                        &json!(normalized.storyboard_pause_mode),
                    )
                    .map_err(|e| PlannerError::new("database_error", e))?;
                self.database
                    .set_setting_value(
                        &format!("storyboard.pause_after.{pid}"),
                        &json!(pause_enabled),
                    )
                    .map_err(|e| PlannerError::new("database_error", e))?;
                for step in &editable {
                    let checks_json = serde_json::to_string(&step.auto_checks)
                        .map_err(|e| PlannerError::invalid(e.to_string()))?;
                    self.database
                        .connection
                        .execute(
                            "UPDATE active_plan_steps
                             SET requires_human_gate=?1, decision_kind=?2, objective=?3, auto_checks_json=?4,
                                 status=?5, linked_decision_id=?6, updated_at_ms=?7
                             WHERE step_id=?8",
                            params![
                                if step.requires_human_gate { 1 } else { 0 },
                                step.decision_kind,
                                step.objective,
                                checks_json,
                                step.status,
                                step.linked_decision_id,
                                now,
                                step.step_id,
                            ],
                        )
                        .map_err(database_error)?;
                }
                for dec_id in &pending_to_dismiss {
                    if let Err(err) = self.autopilot.dismiss_decision(
                        dec_id,
                        Some("Porte humaine désactivée par la politique de revue."),
                    ) && !matches!(
                        err.code,
                        "decision_already_closed" | "decision_not_found"
                    ) {
                        return Err(super::from_autopilot(err));
                    }
                }
                if unlocked_phase.is_some() && plan.status == "waiting_human" {
                    let refreshed_steps = self.steps_for(&plan.plan_id)?;
                    let still_waiting = refreshed_steps
                        .iter()
                        .any(|s| matches!(s.status.as_str(), "waiting_human" | "blocked"));
                    if !still_waiting {
                        self.database
                            .connection
                            .execute(
                                "UPDATE active_plans SET status='active', updated_at_ms=?1 WHERE plan_id=?2",
                                params![now, plan.plan_id],
                            )
                            .map_err(database_error)?;
                        plan.status = "active".to_owned();
                        if let Some(phase) = unlocked_phase.as_deref() {
                            let _ = self.autopilot.sync_stage_from_planner(
                                pid,
                                phase,
                                Some("running"),
                            );
                        }
                    }
                }
                if plan.status == "active"
                    && let Some(current_id) = plan.current_step_id.clone()
                    && let Some(step) = editable.iter_mut().find(|s| {
                        s.step_id == current_id
                            && s.status == "active"
                            && s.requires_human_gate
                            && s.linked_decision_id.is_none()
                    })
                {
                    self.ensure_human_gate_decision_for_step(&mut plan, step, "review_policy")?;
                }
                Ok(json!({
                    "ok": true,
                    "scope": "project",
                    "projectId": pid,
                    "channelId": plan.channel_id,
                    "policy": normalized,
                    "effectivePolicy": normalized,
                    "updatedSteps": editable.len(),
                }))
            }
            other => Err(PlannerError::invalid(format!(
                "Scope review-policy inconnu : {other}."
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_policy_normalize_and_option1_vs_option2_gates() {
        let p = ReviewPolicy {
            mode: "custom_interval".to_owned(),
            interval_sec: 420,
            full_auto_keep_initial_angle_gate: true,
            silent_self_audit_hook_30s: false,
            keep_final_export_gate: true,
            pause_after_storyboard: false,
            storyboard_pause_mode: "hook_only".to_owned(),
        }
        .normalize()
        .unwrap();
        assert!(p.silent_self_audit_hook_30s);
        assert_eq!(p.interval_sec, 420);
        assert_eq!(p.storyboard_pause_mode, "hook_only");
        assert!(p.pause_after_storyboard);

        assert!(
            ReviewPolicy {
                mode: "custom_interval".to_owned(),
                interval_sec: 30,
                ..Default::default()
            }
            .normalize()
            .is_err()
        );
    }

    #[test]
    fn review_policy_three_level_cascade_and_pin_lock_guard() {
        let dir = std::env::temp_dir().join(format!(
            "qrm_rp_cascade_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ActivePlannerStore::from_path(&dir).unwrap();
        let ctx = store.active_context().unwrap();

        store
            .set_review_policy("global", None, None, &json!({ "mode": "custom_interval", "intervalSec": 480 }))
            .unwrap();
        let ch_res = store
            .get_review_policy("channel", None, Some(&ctx.channel_id))
            .unwrap();
        assert_eq!(ch_res["effectivePolicy"]["intervalSec"], 480);

        store
            .hub
            .create_account(
                &json!({ "handle": "verrou-rp", "display_name": "Compte verrouillé", "pin": "1234" }),
                true,
            )
            .unwrap();
        store.hub.lock_account().unwrap();
        let locked_err = store
            .set_review_policy("global", None, None, &json!({ "mode": "every_5min" }))
            .unwrap_err();
        assert_eq!(locked_err.code, "account_locked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_policy_option1_vs_option2_preserves_qrm1_anti_slop_checks() {
        let dir = std::env::temp_dir().join(format!(
            "qrm_rp_opt12_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ActivePlannerStore::from_path(&dir).unwrap();
        let detail = store.init_plan("proj_rp_opt", None).unwrap();
        assert_eq!(detail.steps.len(), 19);

        store
            .set_review_policy(
                "project",
                Some("proj_rp_opt"),
                None,
                &json!({
                    "mode": "full_auto_end_review",
                    "fullAutoKeepInitialAngleGate": true
                }),
            )
            .unwrap();
        let opt1 = store.show_plan("proj_rp_opt").unwrap();
        let angle1 = opt1.steps.iter().find(|s| s.step_key == "idea_angle_selection").unwrap();
        assert!(angle1.requires_human_gate);

        store
            .set_review_policy(
                "project",
                Some("proj_rp_opt"),
                None,
                &json!({
                    "mode": "full_auto_end_review",
                    "fullAutoKeepInitialAngleGate": false
                }),
            )
            .unwrap();
        let opt2 = store.show_plan("proj_rp_opt").unwrap();
        let angle2 = opt2.steps.iter().find(|s| s.step_key == "idea_angle_selection").unwrap();
        assert!(!angle2.requires_human_gate);

        // Toggle storyboardPauseMode on step 11 (visual_coverage_check, Porte B).
        store
            .set_review_policy(
                "project",
                Some("proj_rp_opt"),
                None,
                &json!({
                    "mode": "full_auto_end_review",
                    "storyboardPauseMode": "hook_only"
                }),
            )
            .unwrap();
        let paused = store.show_plan("proj_rp_opt").unwrap();
        let gate_b = paused.steps.iter().find(|s| s.step_key == "visual_coverage_check").unwrap();
        assert!(gate_b.requires_human_gate);
        assert_eq!(gate_b.decision_kind.as_deref(), Some("review_segment"));

        store
            .set_review_policy(
                "project",
                Some("proj_rp_opt"),
                None,
                &json!({
                    "mode": "full_auto_end_review",
                    "pauseAfterStoryboard": false,
                    "storyboardPauseMode": "off"
                }),
            )
            .unwrap();
        let resumed = store.show_plan("proj_rp_opt").unwrap();
        let gate_b_resumed = resumed.steps.iter().find(|s| s.step_key == "visual_coverage_check").unwrap();
        assert!(!gate_b_resumed.requires_human_gate);
        assert!(gate_b_resumed.decision_kind.is_none());

        let audit_step = opt2
            .steps
            .iter()
            .find(|s| s.step_key == "pacing_and_style_self_audit")
            .unwrap();
        assert!(audit_step.auto_checks.iter().any(|c| c.kind == "min_retention_score"));
        assert!(audit_step.auto_checks.iter().any(|c| c.kind == "zero_copyright_blockers"));

        let packet = store.next_mission(Some("proj_rp_opt")).unwrap();
        let bytes = serde_json::to_vec(&packet).unwrap().len();
        assert!(bytes <= 6000, "MissionPacket too large: {bytes}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_review_policy_hook_only_syncs_settings_and_blocks_transfer_guard() {
        use crate::editing_studio::storyboard::transfer_guard::{
            enforce_storyboard_transfer_guards_at, read_persisted_pause_mode,
        };
        use crate::editing_studio::{
            ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
            VisualTimingBasis,
        };

        let dir = std::env::temp_dir().join(format!(
            "sb_rp_sync_guard_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ActivePlannerStore::from_path(&dir).unwrap();
        let pid = "proj_rp_sync";
        store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO project_registry
                 (folder_id,project_id,title,draft_id,archived,link_status,
                  observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
                 VALUES('folder-rp-sync',?1,'Sync Test',NULL,0,'missing',NULL,NULL,?2,1)",
                rusqlite::params![pid, "0".repeat(64)],
            )
            .unwrap();
        store.init_plan(pid, None).unwrap();

        store
            .set_review_policy(
                "project",
                Some(pid),
                None,
                &json!({
                    "mode": "full_auto_end_review",
                    "storyboardPauseMode": "hook_only"
                }),
            )
            .unwrap();

        assert_eq!(
            store
                .database
                .setting_value(&format!("storyboard.pause_mode.{pid}"))
                .unwrap()
                .and_then(|v| v.as_str().map(str::to_owned)),
            Some("hook_only".to_owned())
        );
        assert_eq!(
            store
                .database
                .setting_value(&format!("storyboard.pause_after.{pid}"))
                .unwrap()
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(read_persisted_pause_mode(&store.database, pid), "hook_only");

        let db_path = store
            .database
            .connection
            .path()
            .map(std::path::Path::new)
            .expect("temp db path");
        let doc = ScriptVisualDocument::new_for_composition(pid, Some("comp-1"));
        let placement = ScriptVisualPlacement {
            placement_id: "pl-sync".to_owned(),
            candidate_id: "cand-sync".to_owned(),
            review_state: ScriptVisualPlacementReviewState::Approved,
            passage_ids: vec!["p-1".to_owned()],
            start_us: 0,
            end_us: 4_000_000,
            timing_basis: VisualTimingBasis::Imported,
            source_in_us: 0,
            timing_needs_review: false,
        };
        let err = enforce_storyboard_transfer_guards_at(
            Some(db_path),
            pid,
            "comp-1",
            &doc,
            &placement,
            None,
        )
        .unwrap_err();
        assert!(err.starts_with("PAUSE_AFTER_STORYBOARD_BLOCKED:"), "{err}");

        // Vérifie que `read_persisted_pause_mode` priorise `active_plans.review_policy_json`
        // même si `settings` contient une valeur divergente.
        store
            .database
            .set_setting_value(&format!("storyboard.pause_mode.{pid}"), &json!("off"))
            .unwrap();
        assert_eq!(read_persisted_pause_mode(&store.database, pid), "hook_only");

        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
