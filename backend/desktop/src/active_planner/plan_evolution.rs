use rusqlite::params;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::autopilot::DECISION_KINDS;
use crate::niche_forge::{AutoCheckSpec, PlanTemplateStep};

use super::store::ActivePlannerStore;
use super::verifier::validate_checks;
use super::{
    ActivePlanDetail, PlannerError, PlannerResult, PromoteStepReport,
    database_error, from_autopilot, from_forge, now_ms,
};

fn clip(raw: &str, max: usize) -> String {
    raw.chars().take(max).collect()
}

fn to_json(value: &impl serde::Serialize) -> PlannerResult<String> {
    serde_json::to_string(value)
        .map_err(|error| PlannerError::new("serialization_error", error.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateStepRequest {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    objective: Option<String>,
    #[serde(default)]
    skill_slug: Option<String>,
    #[serde(default)]
    clear_skill_slug: bool,
    #[serde(default)]
    allowed_commands: Option<Vec<String>>,
    #[serde(default)]
    auto_checks: Option<Vec<AutoCheckSpec>>,
    #[serde(default)]
    requires_human_gate: Option<bool>,
    #[serde(default)]
    decision_kind: Option<String>,
    #[serde(default)]
    preview_meta: Option<Value>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    agent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReopenStepRequest {
    reason: String,
    #[serde(default)]
    objective: Option<String>,
    #[serde(default)]
    agent_id: Option<String>,
    #[serde(default)]
    clear_linked_decision: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PromoteStepRequest {
    #[serde(default)]
    target_step_key: Option<String>,
    #[serde(default)]
    after_step_key: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    objective: Option<String>,
    #[serde(default)]
    use_effective_checks: Option<bool>,
}

fn validate_preview_meta(value: &Value) -> PlannerResult<Value> {
    let obj = value
        .as_object()
        .ok_or_else(|| PlannerError::invalid("previewMeta doit être un objet JSON."))?;
    for (key, val) in obj {
        match key.as_str() {
            "kind" | "studioView" => {
                let s = val.as_str().ok_or_else(|| {
                    PlannerError::invalid(format!("previewMeta.{key} doit être une chaîne."))
                })?;
                if s.chars().count() > 64 {
                    return Err(PlannerError::invalid(format!(
                        "previewMeta.{key} dépasse 64 caractères."
                    )));
                }
            }
            "thumbnailPath" => {
                let s = val.as_str().ok_or_else(|| {
                    PlannerError::invalid("previewMeta.thumbnailPath doit être une chaîne.")
                })?;
                if s.chars().count() > 400 {
                    return Err(PlannerError::invalid(
                        "previewMeta.thumbnailPath dépasse 400 caractères.",
                    ));
                }
            }
            "timecodeSec" => {
                let n = val.as_f64().ok_or_else(|| {
                    PlannerError::invalid("previewMeta.timecodeSec doit être un nombre.")
                })?;
                if !n.is_finite() || n < 0.0 {
                    return Err(PlannerError::invalid(
                        "previewMeta.timecodeSec doit être >= 0.",
                    ));
                }
            }
            _ => {
                return Err(PlannerError::invalid(format!(
                    "Champ previewMeta non autorisé : {key}."
                )));
            }
        }
    }
    if to_json(value)?.len() > 2048 {
        return Err(PlannerError::invalid("previewMeta dépasse 2 048 octets."));
    }
    Ok(value.clone())
}

fn validate_step_text(raw: &str, min: usize, max: usize, field: &str) -> PlannerResult<String> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if !(min..=max).contains(&count) {
        return Err(PlannerError::invalid(format!(
            "{field} doit contenir entre {min} et {max} caractères."
        )));
    }
    Ok(trimmed.to_owned())
}

impl ActivePlannerStore {
    pub fn update_step(
        &mut self,
        project_id: &str,
        step_reference: &str,
        payload: &Value,
    ) -> PlannerResult<ActivePlanDetail> {
        self.ensure_unlocked()?;
        let context = self.active_context()?;
        let request: UpdateStepRequest = super::parse_payload(Some(payload), "update-step")?;

        let has_mutation = request.title.is_some()
            || request.objective.is_some()
            || request.skill_slug.is_some()
            || request.clear_skill_slug
            || request.allowed_commands.is_some()
            || request.auto_checks.is_some()
            || request.requires_human_gate.is_some()
            || request.decision_kind.is_some()
            || request.preview_meta.is_some();
        if !has_mutation {
            return Err(PlannerError::invalid(
                "Au moins un champ de mutation doit être fourni pour update-step.",
            ));
        }

        let plan = self.plan_in_scope(project_id, &context)?;
        let mut step = self.step_in_plan(&plan.plan_id, step_reference)?;

        if matches!(step.status.as_str(), "done" | "skipped") {
            return Err(PlannerError::new(
                "step_already_final",
                "Impossible de modifier une étape déjà clôturée ; appelez d'abord reopen-step.",
            ));
        }

        if let Some(title) = request.title {
            step.title = validate_step_text(&title, 1, 100, "title")?;
        }
        if let Some(objective) = request.objective {
            step.objective = validate_step_text(&objective, 0, 300, "objective")?;
        }
        if request.clear_skill_slug {
            step.skill_slug = None;
        } else if let Some(slug) = request.skill_slug {
            let clean = slug.trim();
            if !(2..=64).contains(&clean.len())
                || !clean
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(PlannerError::invalid(
                    "skillSlug doit correspondre à ^[A-Za-z0-9_-]{2,64}$.",
                ));
            }
            step.skill_slug = Some(clean.to_ascii_lowercase());
        }
        if let Some(commands) = request.allowed_commands {
            if commands.len() > 10 {
                return Err(PlannerError::invalid("allowedCommands : 10 éléments maximum."));
            }
            let mut out = Vec::with_capacity(commands.len());
            for cmd in commands {
                out.push(validate_step_text(&cmd, 1, 240, "allowedCommands")?);
            }
            step.allowed_commands = out;
        }
        if let Some(checks) = request.auto_checks {
            if checks.len() > 12 {
                return Err(PlannerError::invalid("autoChecks : 12 éléments maximum."));
            }
            validate_checks(&checks)?;
            step.auto_checks = checks;
        }
        if let Some(gate) = request.requires_human_gate {
            step.requires_human_gate = gate;
        }
        if let Some(kind) = request.decision_kind {
            if !DECISION_KINDS.contains(&kind.as_str()) {
                return Err(PlannerError::invalid(format!("decisionKind inconnu : {kind}.")));
            }
            step.decision_kind = Some(kind);
        }
        if let Some(meta) = request.preview_meta {
            step.preview_meta = validate_preview_meta(&meta)?;
        }

        let note = request
            .note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| validate_step_text(s, 1, 500, "note"))
            .transpose()?;
        let agent_id = request
            .agent_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| validate_step_text(s, 1, 120, "agentId"))
            .transpose()?
            .unwrap_or_default();

        let now = now_ms();
        let allowed_commands_json = to_json(&step.allowed_commands)?;
        let auto_checks_json = to_json(&step.auto_checks)?;
        let preview_meta_json = to_json(&step.preview_meta)?;

        self.database
            .connection
            .execute(
                "UPDATE active_plan_steps
                 SET title=?1,objective=?2,skill_slug=?3,allowed_commands_json=?4,
                     auto_checks_json=?5,requires_human_gate=?6,decision_kind=?7,
                     preview_meta_json=?8,updated_at_ms=?9
                 WHERE step_id=?10",
                params![
                    step.title,
                    step.objective,
                    step.skill_slug,
                    allowed_commands_json,
                    auto_checks_json,
                    i64::from(step.requires_human_gate),
                    step.decision_kind,
                    preview_meta_json,
                    now,
                    step.step_id
                ],
            )
            .map_err(database_error)?;

        let new_last_note = note
            .as_deref()
            .map(|n| clip(n, 500))
            .unwrap_or_else(|| plan.last_note.clone());
        self.database
            .connection
            .execute(
                "UPDATE active_plans SET last_note=?1, updated_at_ms=?2 WHERE plan_id=?3",
                params![new_last_note, now, plan.plan_id],
            )
            .map_err(database_error)?;

        let receipt_summary = note.unwrap_or_else(|| "Étape affinée en cours de montage.".to_owned());
        self.database
            .connection
            .execute(
                "INSERT INTO active_plan_receipts
                 (receipt_id,plan_id,step_id,account_id,channel_id,project_id,attempt_number,
                  agent_id,outcome,summary,metrics_json,check_results_json,artifacts_json,created_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'refined',?9,'{}','[]','[]',?10)",
                params![
                    format!("rcp_{}", Uuid::new_v4().simple()),
                    plan.plan_id,
                    step.step_id,
                    context.account_id,
                    context.channel_id,
                    project_id,
                    step.attempt_count,
                    agent_id,
                    receipt_summary,
                    now
                ],
            )
            .map_err(database_error)?;

        self.show_plan(project_id)
    }

    pub fn reopen_step(
        &mut self,
        project_id: &str,
        step_reference: &str,
        payload: &Value,
    ) -> PlannerResult<ActivePlanDetail> {
        self.ensure_unlocked()?;
        let context = self.active_context()?;
        let request: ReopenStepRequest = super::parse_payload(Some(payload), "reopen-step")?;

        let reason = validate_step_text(&request.reason, 1, 1000, "reason")?;
        let new_objective = request
            .objective
            .as_deref()
            .map(|o| validate_step_text(o, 0, 300, "objective"))
            .transpose()?;
        let agent_id = request
            .agent_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| validate_step_text(s, 1, 120, "agentId"))
            .transpose()?
            .unwrap_or_default();

        let mut plan = self.plan_in_scope(project_id, &context)?;
        let mut step = self.step_in_plan(&plan.plan_id, step_reference)?;

        if !matches!(step.status.as_str(), "done" | "skipped" | "blocked") {
            return Err(PlannerError::new(
                "step_not_reopenable",
                format!(
                    "Seule une étape clôturée ou bloquée peut être rouverte (statut actuel : {}).",
                    step.status
                ),
            ));
        }

        // Ne jamais réutiliser une ancienne validation déjà fermée lors d'une réouverture.
        let existing_decision_closed = if let Some(ref existing_id) = step.linked_decision_id {
            self.autopilot
                .list_decisions(Some(project_id), Some("all"))
                .map_err(from_autopilot)?
                .into_iter()
                .any(|decision| {
                    decision.decision_id == *existing_id
                        && matches!(decision.status.as_str(), "resolved" | "dismissed")
                })
        } else {
            false
        };

        let now = now_ms();
        let was_completed = plan.status == "completed";
        let last_error = clip(&reason, 2000);
        let objective = new_objective.unwrap_or_else(|| step.objective.clone());
        let linked_decision_id = if request.clear_linked_decision || existing_decision_closed {
            None
        } else {
            step.linked_decision_id.clone()
        };
        let last_note = clip(&format!("Reprise {} : {}", step.step_key, reason), 500);

        let completed_steps: i64 = {
            let tx = self
                .database
                .connection
                .unchecked_transaction()
                .map_err(database_error)?;

            tx.execute(
                "UPDATE active_plan_steps
                 SET status='pending', updated_at_ms=?1
                 WHERE plan_id=?2 AND status='active' AND step_id!=?3",
                params![now, plan.plan_id, step.step_id],
            )
            .map_err(database_error)?;

            tx.execute(
                "UPDATE active_plan_steps
                 SET status='active', attempt_count=0, completed_at_ms=NULL,
                     last_error=?1, objective=?2, linked_decision_id=?3, updated_at_ms=?4
                 WHERE step_id=?5",
                params![last_error, objective, linked_decision_id, now, step.step_id],
            )
            .map_err(database_error)?;

            let completed_steps: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM active_plan_steps
                     WHERE plan_id=?1 AND status IN ('done','skipped')",
                    [&plan.plan_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;

            tx.execute(
                "UPDATE active_plans
                 SET status='active', current_step_id=?1, completed_steps=?2,
                     last_note=?3, updated_at_ms=?4
                 WHERE plan_id=?5",
                params![step.step_id, completed_steps, last_note, now, plan.plan_id],
            )
            .map_err(database_error)?;

            tx.execute(
                "INSERT INTO active_plan_receipts
                 (receipt_id,plan_id,step_id,account_id,channel_id,project_id,attempt_number,
                  agent_id,outcome,summary,metrics_json,check_results_json,artifacts_json,created_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,0,?7,'reopened',?8,'{}','[]','[]',?9)",
                params![
                    format!("rcp_{}", Uuid::new_v4().simple()),
                    plan.plan_id,
                    step.step_id,
                    context.account_id,
                    context.channel_id,
                    project_id,
                    agent_id,
                    reason,
                    now
                ],
            )
            .map_err(database_error)?;

            tx.commit().map_err(database_error)?;
            completed_steps
        };

        step.status = "active".to_owned();
        step.attempt_count = 0;
        step.completed_at_ms = None;
        step.last_error = last_error;
        step.objective = objective;
        step.linked_decision_id = linked_decision_id;
        step.updated_at_ms = now;

        plan.status = "active".to_owned();
        plan.current_step_id = Some(step.step_id.clone());
        plan.completed_steps = u32::try_from(completed_steps).unwrap_or(u32::MAX);
        plan.last_note = last_note;
        plan.updated_at_ms = now;

        // Repasser d'abord l'autopilote de `completed` à `running` avant toute ouverture
        // de carte `◆` afin d'éviter `run_completed` lors d'une réouverture après fin de plan.
        if was_completed {
            let _ = self.autopilot.sync_stage_from_planner(
                &plan.project_id,
                &step.phase,
                Some("running"),
            );
        }
        let created_decision = if step.requires_human_gate {
            self.ensure_human_gate_decision_for_step(&mut plan, &mut step, &agent_id)?
        } else {
            None
        };
        if !was_completed && created_decision.is_none() {
            let _ = self.autopilot.sync_stage_from_planner(
                &plan.project_id,
                &step.phase,
                Some("running"),
            );
        }
        if was_completed {
            self.sync_channel_plan_item_status(
                &plan,
                "ready_to_publish",
                "in_production",
                now,
            )?;
        }
        self.show_plan(project_id)
    }

    pub fn promote_step_to_template(
        &mut self,
        project_id: &str,
        step_reference: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<PromoteStepReport> {
        self.ensure_unlocked()?;
        let context = self.active_context()?;
        let request: PromoteStepRequest = super::parse_payload(payload, "promote-step")?;

        let plan = self.plan_in_scope(project_id, &context)?;
        let step = self.step_in_plan(&plan.plan_id, step_reference)?;

        let use_effective = request.use_effective_checks.unwrap_or(true);
        let (allowed_commands, auto_checks) = if use_effective {
            let eff = self.resolve_for_step(&plan, &step)?;
            (
                eff.allowed_commands.into_iter().take(10).collect(),
                eff.auto_checks.into_iter().take(10).collect(),
            )
        } else {
            (
                step.allowed_commands.iter().take(10).cloned().collect(),
                step.auto_checks.iter().take(10).cloned().collect(),
            )
        };

        let template_step = PlanTemplateStep {
            step_key: request
                .target_step_key
                .unwrap_or_else(|| step.step_key.clone()),
            order_index: step.order_index,
            phase: step.phase.clone(),
            title: request.title.unwrap_or_else(|| step.title.clone()),
            objective: request.objective.unwrap_or_else(|| step.objective.clone()),
            requires_human_gate: step.requires_human_gate,
            decision_kind: step.decision_kind.clone(),
            skill_slug: step.skill_slug.clone(),
            allowed_commands,
            auto_checks,
        };

        let (template, created_new_template_step) = self
            .forge
            .upsert_template_step(
                Some(&context.channel_id),
                template_step,
                request.after_step_key.as_deref(),
            )
            .map_err(from_forge)?;

        Ok(PromoteStepReport {
            step,
            template,
            created_new_template_step,
        })
    }
}
