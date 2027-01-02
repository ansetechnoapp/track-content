//! Mutations agent atomiques (`TransactionBehavior::Immediate`) du planificateur actif.

use super::plan_init::new_step_record;
use super::store::{
    ActivePlannerStore, flag, insert_receipt_in_conn, recount_completed_steps_in_conn,
    save_plan_in_conn, save_step_in_conn, steps_for_in_conn,
};
use super::verifier::{self, CompleteStepRequest};
use super::{
    ActivePlanRecord, ActivePlanStepRecord, MAX_STEPS_PER_PLAN, PlannerError, PlannerResult,
    StepCompletionReport, StepReceiptRecord, clip, database_error, from_autopilot, now_ms,
    parse_payload, serialization_error, valid_project_id,
};
use crate::niche_forge::AutoCheckSpec;
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HumanGateTarget {
    pub studio_view: Option<&'static str>,
    pub expected_asset_kind: Option<&'static str>,
    pub timecode_sec: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct BlockRequest {
    reason: String,
    agent_id: Option<String>,
    request_decision: bool,
    decision: Option<DecisionPayload>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DecisionPayload {
    kind: Option<String>,
    title: Option<String>,
    prompt: Option<String>,
    options: Vec<DecisionOptionPayload>,
    target_screen: Option<String>,
    target_studio_view: Option<String>,
    target_timecode_sec: Option<f64>,
    expected_asset_kind: Option<String>,
    blocking: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DecisionOptionPayload {
    id: String,
    label: String,
    summary: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct InsertStepRequest {
    after_step_key: Option<String>,
    step_key: String,
    phase: String,
    title: String,
    objective: Option<String>,
    requires_human_gate: bool,
    decision_kind: Option<String>,
    skill_slug: Option<String>,
    allowed_commands: Vec<String>,
    auto_checks: Vec<AutoCheckSpec>,
}

fn build_receipt(
    plan: &ActivePlanRecord,
    step: &ActivePlanStepRecord,
    attempt: u32,
    outcome: &str,
    request: &CompleteStepRequest,
    check_results: &[super::PlanCheckResult],
    created_at_ms: i64,
) -> StepReceiptRecord {
    StepReceiptRecord {
        receipt_id: format!("receipt_{}", Uuid::new_v4().simple()),
        plan_id: plan.plan_id.clone(),
        step_id: step.step_id.clone(),
        account_id: plan.account_id.clone(),
        channel_id: plan.channel_id.clone(),
        project_id: plan.project_id.clone(),
        attempt_number: attempt,
        agent_id: clip(&request.agent_id, 120),
        outcome: outcome.to_owned(),
        summary: clip(&request.summary, 2000),
        metrics: request.metrics.clone(),
        check_results: check_results.to_vec(),
        artifacts: request.artifacts.iter().take(20).cloned().collect(),
        created_at_ms,
    }
}

fn sync_channel_plan_item_status_in_conn(
    conn: &Connection,
    plan: &ActivePlanRecord,
    from_status: &str,
    to_status: &str,
    now: i64,
) -> PlannerResult<bool> {
    let table_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type='table' AND name='channel_plan_items'",
            [],
            |row| row.get(0),
        )
        .map_err(database_error)?;
    if table_exists == 0 {
        return Ok(false);
    }
    let changed = conn
        .execute(
            "UPDATE channel_plan_items SET status=?1, updated_at_ms=?2
             WHERE account_id=?3 AND channel_id=?4 AND linked_project_id=?5 AND status=?6",
            params![
                to_status,
                now,
                plan.account_id,
                plan.channel_id,
                plan.project_id,
                from_status
            ],
        )
        .map_err(database_error)?;
    Ok(changed > 0)
}

fn activate_following_step_in_conn(
    conn: &Connection,
    plan: &mut ActivePlanRecord,
    current: &ActivePlanStepRecord,
    now: i64,
) -> PlannerResult<Option<ActivePlanStepRecord>> {
    let steps = steps_for_in_conn(conn, &plan.plan_id)?;
    let next = steps
        .iter()
        .filter(|step| step.step_id != current.step_id && step.status == "pending")
        .min_by_key(|step| step.order_index)
        .cloned();

    match next {
        Some(mut next) => {
            next.status = "active".to_owned();
            next.started_at_ms.get_or_insert(now);
            next.updated_at_ms = now;
            save_step_in_conn(conn, &next)?;
            plan.status = "active".to_owned();
            plan.current_step_id = Some(next.step_id.clone());
            plan.updated_at_ms = now;
            save_plan_in_conn(conn, plan)?;
            Ok(Some(next))
        }
        None => {
            plan.status = "completed".to_owned();
            plan.current_step_id = None;
            plan.last_note = format!("Étape {} terminée; plan complet.", current.step_key);
            plan.updated_at_ms = now;
            save_plan_in_conn(conn, plan)?;
            sync_channel_plan_item_status_in_conn(
                conn,
                plan,
                "in_production",
                "ready_to_publish",
                now,
            )?;
            Ok(None)
        }
    }
}

impl ActivePlannerStore {
    /// Garantit qu'une étape `requires_human_gate == true` possède une carte `HumanDecisionCard`
    /// liée dans Gouvernance & Décisions. Toujours appelée HORS transaction SQLite ouverte sur
    /// `self.database.connection` (évite tout `SQLITE_BUSY` avec la connexion `self.autopilot`).
    pub(crate) fn ensure_human_gate_decision_for_step(
        &mut self,
        plan: &mut ActivePlanRecord,
        step: &mut ActivePlanStepRecord,
        requested_by: &str,
    ) -> PlannerResult<Option<String>> {
        if !step.requires_human_gate || matches!(step.status.as_str(), "done" | "skipped") {
            return Ok(None);
        }

        if let Some(existing_id) = step.linked_decision_id.clone() {
            let decisions = self
                .autopilot
                .list_decisions(Some(&plan.project_id), Some("all"))
                .map_err(from_autopilot)?;
            if let Some(card) = decisions
                .into_iter()
                .find(|decision| decision.decision_id == existing_id)
            {
                if card.status == "pending" {
                    let needs_sync = step.status != "waiting_human"
                        || plan.status != "waiting_human"
                        || plan.current_step_id.as_deref() != Some(step.step_id.as_str());
                    if needs_sync {
                        let now = now_ms();
                        step.status = "waiting_human".to_owned();
                        step.updated_at_ms = now;
                        plan.status = "waiting_human".to_owned();
                        plan.current_step_id = Some(step.step_id.clone());
                        plan.updated_at_ms = now;
                        let tx = self
                            .database
                            .connection
                            .transaction_with_behavior(TransactionBehavior::Immediate)
                            .map_err(database_error)?;
                        save_step_in_conn(&tx, step)?;
                        save_plan_in_conn(&tx, plan)?;
                        tx.commit().map_err(database_error)?;
                        let _ = self.autopilot.sync_stage_from_planner(
                            &plan.project_id,
                            &step.phase,
                            Some("waiting_human"),
                        );
                    }
                    return Ok(Some(existing_id));
                }
                if matches!(card.status.as_str(), "resolved" | "dismissed") {
                    return Ok(None);
                }
            }
        }

        let raw_kind = step.decision_kind.as_deref().unwrap_or("review_segment");
        // Zéro option factice avant enrichissement explicite via `block_step`.
        let auto_kind = if raw_kind == "choice" {
            "review_segment"
        } else {
            raw_kind
        };
        let target = default_decision_target_for_step(&step.step_key, &step.phase, raw_kind);
        let title = format!("Validation requise : {}", clip(&step.title, 110));
        let prompt = if !step.objective.trim().is_empty() {
            clip(step.objective.trim(), 4000)
        } else {
            format!(
                "Vérifiez l'étape « {} » dans l'espace dédié puis validez ou demandez une retouche.",
                clip(&step.title, 120)
            )
        };
        let agent = if !requested_by.trim().is_empty() {
            clip(requested_by.trim(), 120)
        } else if !plan.last_agent_id.trim().is_empty() {
            clip(plan.last_agent_id.trim(), 120)
        } else {
            "active_planner".to_owned()
        };

        let mut body = json!({
            "stage": step.phase,
            "kind": auto_kind,
            "title": title,
            "prompt": prompt,
            "requestedByAgent": agent,
            "blocking": true,
        });
        if let Some(view) = target.studio_view {
            body["targetStudioView"] = json!(view);
        }
        if let Some(asset_kind) = target.expected_asset_kind {
            body["expectedAssetKind"] = json!(asset_kind);
        }
        if let Some(timecode) = target.timecode_sec {
            body["targetTimecodeSec"] = json!(timecode);
        }

        let decision = self
            .autopilot
            .request_decision(&plan.project_id, &body)
            .map_err(from_autopilot)?;

        let now = now_ms();
        step.status = "waiting_human".to_owned();
        step.linked_decision_id = Some(decision.decision_id.clone());
        step.updated_at_ms = now;
        plan.status = "waiting_human".to_owned();
        plan.current_step_id = Some(step.step_id.clone());
        plan.updated_at_ms = now;

        {
            let tx = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(database_error)?;
            save_step_in_conn(&tx, step)?;
            save_plan_in_conn(&tx, plan)?;
            tx.commit().map_err(database_error)?;
        }

        let _ = self.autopilot.sync_stage_from_planner(
            &plan.project_id,
            &step.phase,
            Some("waiting_human"),
        );

        Ok(Some(decision.decision_id))
    }

    pub fn complete_step(
        &mut self,
        project_id: &str,
        step_reference: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<StepCompletionReport> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        self.sync_decisions_for_project(project_id)?;
        let context = self.active_context()?;
        let mut plan = self.plan_in_scope(project_id, &context)?;
        let mut step = self.step_in_plan(&plan.plan_id, step_reference)?;
        let request: CompleteStepRequest = parse_payload(payload, "de clôture")?;
        validate_complete_request(&request)?;

        if plan.current_step_id.as_deref() != Some(step.step_id.as_str()) {
            return Err(PlannerError::new(
                "step_out_of_order",
                "Seule l'étape courante du plan peut être clôturée (ordre strict).",
            ));
        }
        let gate_ready = step.status == "waiting_human" && self.gate_resolved(&plan, &step)?;
        if step.status != "active" && !gate_ready {
            return Err(PlannerError::new(
                "step_not_active",
                "Seule l'étape active du plan peut être clôturée.",
            ));
        }
        let effective = self.resolve_for_step(&plan, &step)?;
        let mut evaluated_step = step.clone();
        evaluated_step.auto_checks = effective.auto_checks;
        let mut check_results = verifier::evaluate(self, &plan, &evaluated_step, &request)?;
        let all_passed = check_results.iter().all(|check| check.passed);
        let diagnostic = verifier::diagnostic(&check_results);
        let now = now_ms();
        let attempt = step.attempt_count.saturating_add(1);
        step.attempt_count = attempt;
        step.last_check_results = check_results.clone();
        step.updated_at_ms = now;

        if all_passed {
            step.status = "done".to_owned();
            step.completed_at_ms = Some(now);
            step.last_error.clear();
            step.artifact_summary = clip(&request.summary, 500);
            step.artifact_paths = request.artifacts.iter().take(20).cloned().collect();
            step.preview_meta = request.preview_meta.clone();
            let receipt = build_receipt(&plan, &step, attempt, "passed", &request, &check_results, now);

            let mut next = {
                let tx = self
                    .database
                    .connection
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(database_error)?;
                save_step_in_conn(&tx, &step)?;
                insert_receipt_in_conn(&tx, &receipt)?;
                recount_completed_steps_in_conn(&tx, &mut plan)?;
                let next = activate_following_step_in_conn(&tx, &mut plan, &step, now)?;
                tx.commit().map_err(database_error)?;
                next
            };

            let mut created_decision_id = None;
            if let Some(ref mut next_step) = next {
                if next_step.requires_human_gate {
                    created_decision_id = self.ensure_human_gate_decision_for_step(
                        &mut plan,
                        next_step,
                        &request.agent_id,
                    )?;
                }
                if created_decision_id.is_none() {
                    let _ = self.autopilot.sync_stage_from_planner(
                        &plan.project_id,
                        &next_step.phase,
                        Some("running"),
                    );
                }
            } else if plan.status == "completed" {
                let _ = self.autopilot.sync_stage_from_planner(
                    &plan.project_id,
                    "delivery",
                    Some("completed"),
                );
            }

            Ok(StepCompletionReport {
                passed: true,
                escalated: created_decision_id.is_some(),
                decision_id: created_decision_id,
                step,
                next_step: next,
                plan,
                check_results,
                diagnostic: String::new(),
            })
        } else if step.attempt_count >= step.max_attempts {
            let decision = self.escalate(&plan, &step, &request, &diagnostic)?;
            step.status = "waiting_human".to_owned();
            step.linked_decision_id = Some(decision.decision_id.clone());
            step.last_error = clip(&diagnostic, 2000);
            plan.status = "waiting_human".to_owned();
            plan.current_step_id = Some(step.step_id.clone());
            plan.updated_at_ms = now;
            let receipt =
                build_receipt(&plan, &step, attempt, "escalated", &request, &check_results, now);

            {
                let tx = self
                    .database
                    .connection
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(database_error)?;
                save_step_in_conn(&tx, &step)?;
                save_plan_in_conn(&tx, &plan)?;
                insert_receipt_in_conn(&tx, &receipt)?;
                tx.commit().map_err(database_error)?;
            }

            let _ = self.autopilot.sync_stage_from_planner(
                &plan.project_id,
                &step.phase,
                Some("waiting_human"),
            );
            check_results.push(super::PlanCheckResult {
                kind: "human_decision_requested".to_owned(),
                operator: "exists".to_owned(),
                label: "Décision humaine demandée".to_owned(),
                passed: false,
                measured: json!(decision.decision_id),
                message:
                    "La boucle d'échec a atteint le plafond : une carte humaine bloque l'étape."
                        .to_owned(),
            });
            Ok(StepCompletionReport {
                passed: false,
                escalated: true,
                decision_id: Some(decision.decision_id),
                step,
                next_step: None,
                plan,
                check_results,
                diagnostic,
            })
        } else {
            step.status = "active".to_owned();
            step.last_error = clip(&diagnostic, 2000);
            let receipt =
                build_receipt(&plan, &step, attempt, "failed", &request, &check_results, now);

            {
                let tx = self
                    .database
                    .connection
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(database_error)?;
                save_step_in_conn(&tx, &step)?;
                insert_receipt_in_conn(&tx, &receipt)?;
                tx.commit().map_err(database_error)?;
            }

            Ok(StepCompletionReport {
                passed: false,
                escalated: false,
                decision_id: None,
                step,
                next_step: None,
                plan,
                check_results,
                diagnostic,
            })
        }
    }

    fn escalate(
        &mut self,
        plan: &ActivePlanRecord,
        step: &ActivePlanStepRecord,
        request: &CompleteStepRequest,
        diagnostic: &str,
    ) -> PlannerResult<crate::autopilot::HumanDecisionCard> {
        let kind = step
            .decision_kind
            .clone()
            .unwrap_or_else(|| "review_segment".to_owned());

        let mut body = json!({
            "stage": step.phase,
            "kind": kind,
            "title": format!("Déblocage étape : {}", clip(&step.title, 120)),
            "prompt": clip(diagnostic, 4000),
            "requestedByAgent": clip(&request.agent_id, 120),
            "blocking": true,
        });

        if kind == "choice" {
            body["options"] = json!([
                { "id": "continue_with_adjustments", "label": "Continuer avec ajustements" },
                { "id": "skip_step", "label": "Sauter cette étape" }
            ]);
        }

        let target = default_decision_target_for_step(&step.step_key, &step.phase, &kind);
        if let Some(view) = target.studio_view {
            body["targetStudioView"] = json!(view);
        }
        if let Some(asset_kind) = target.expected_asset_kind {
            body["expectedAssetKind"] = json!(asset_kind);
        }
        if let Some(timecode) = target.timecode_sec {
            body["targetTimecodeSec"] = json!(timecode);
        }

        self.autopilot
            .request_decision(&plan.project_id, &body)
            .map_err(from_autopilot)
    }

    pub fn block_step(
        &mut self,
        project_id: &str,
        step_reference: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<StepCompletionReport> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let mut plan = self.plan_in_scope(project_id, &context)?;
        let mut step = self.step_in_plan(&plan.plan_id, step_reference)?;
        if matches!(step.status.as_str(), "done" | "skipped") {
            return Err(PlannerError::new(
                "step_already_final",
                "Une étape déjà clôturée ne peut pas être bloquée.",
            ));
        }
        let request: BlockRequest = parse_payload(payload, "de blocage")?;
        let reason = request.reason.trim();
        if reason.is_empty() || reason.chars().count() > 1000 {
            return Err(PlannerError::invalid(
                "reason doit compter entre 1 et 1000 caractères.",
            ));
        }
        if request
            .agent_id
            .as_deref()
            .is_some_and(|agent| agent.chars().count() > 120)
        {
            return Err(PlannerError::invalid(
                "agentId doit compter 120 caractères maximum.",
            ));
        }

        let now = now_ms();
        let mut decision_id = None;

        if request.request_decision || request.decision.is_some() {
            let payload = request.decision.unwrap_or_default();
            let explicit_kind = payload.kind.clone();
            let raw_kind = explicit_kind
                .clone()
                .or_else(|| step.decision_kind.clone())
                .unwrap_or_else(|| "review_segment".to_owned());
            let kind = if raw_kind == "choice"
                && payload.options.is_empty()
                && explicit_kind.is_none()
            {
                "review_segment".to_owned()
            } else {
                raw_kind.clone()
            };
            let mut body = json!({
                "stage": step.phase,
                "kind": kind,
                "title": payload
                    .title
                    .clone()
                    .unwrap_or_else(|| format!("Déblocage étape : {}", clip(&step.title, 120))),
                "prompt": payload.prompt.clone().unwrap_or_else(|| clip(reason, 4000)),
                "requestedByAgent": clip(
                    request.agent_id.as_deref().unwrap_or(&plan.last_agent_id),
                    120
                ),
                "blocking": payload.blocking.unwrap_or(true),
            });
            if !payload.options.is_empty() {
                body["options"] = json!(
                    payload
                        .options
                        .iter()
                        .map(|option| json!({
                            "id": option.id,
                            "label": option.label,
                            "summary": option.summary,
                        }))
                        .collect::<Vec<_>>()
                );
            } else if kind == "choice" {
                body["options"] = json!([
                    { "id": "continue_with_adjustments", "label": "Continuer avec ajustements" },
                    { "id": "skip_step", "label": "Sauter cette étape" }
                ]);
            }

            let has_target_screen = payload
                .target_screen
                .as_deref()
                .is_some_and(|screen| !screen.trim().is_empty());
            let explicit_studio_view = payload
                .target_studio_view
                .as_deref()
                .filter(|view| !view.trim().is_empty());
            let default_target =
                default_decision_target_for_step(&step.step_key, &step.phase, &raw_kind);

            if let Some(screen) = payload.target_screen {
                body["targetScreen"] = json!(clip(&screen, 128));
            }

            if let Some(view) = explicit_studio_view.or(if has_target_screen {
                None
            } else {
                default_target.studio_view
            }) {
                body["targetStudioView"] = json!(clip(view, 128));
            }

            if let Some(timecode) = payload.target_timecode_sec.or_else(|| {
                if has_target_screen || explicit_studio_view.is_some() {
                    None
                } else {
                    default_target.timecode_sec
                }
            }) {
                body["targetTimecodeSec"] = json!(timecode);
            }

            if let Some(asset) = payload
                .expected_asset_kind
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    if has_target_screen || explicit_studio_view.is_some() {
                        None
                    } else {
                        default_target.expected_asset_kind
                    }
                })
            {
                body["expectedAssetKind"] = json!(clip(asset, 128));
            }

            let existing_pending_id = step.linked_decision_id.as_deref().and_then(|id| {
                self.autopilot
                    .list_decisions(Some(&plan.project_id), Some("pending"))
                    .ok()
                    .and_then(|pending| {
                        pending
                            .into_iter()
                            .find(|card| card.decision_id == id && card.status == "pending")
                            .map(|card| card.decision_id)
                    })
            });

            let decision = if let Some(existing_id) = existing_pending_id {
                self.autopilot
                    .update_pending_decision(&existing_id, &body)
                    .map_err(from_autopilot)?
            } else {
                self.autopilot
                    .request_decision(&plan.project_id, &body)
                    .map_err(from_autopilot)?
            };

            step.status = "waiting_human".to_owned();
            step.linked_decision_id = Some(decision.decision_id.clone());
            step.last_error = clip(reason, 2000);
            plan.status = "waiting_human".to_owned();
            decision_id = Some(decision.decision_id);
        } else {
            step.status = "blocked".to_owned();
            step.last_error = clip(reason, 2000);
            plan.status = "paused".to_owned();
        }

        step.updated_at_ms = now;
        plan.current_step_id = Some(step.step_id.clone());
        plan.updated_at_ms = now;

        {
            let tx = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(database_error)?;
            save_step_in_conn(&tx, &step)?;
            save_plan_in_conn(&tx, &plan)?;
            tx.commit().map_err(database_error)?;
        }

        if step.status == "waiting_human" {
            let _ = self.autopilot.sync_stage_from_planner(
                &plan.project_id,
                &step.phase,
                Some("waiting_human"),
            );
        }

        let results = step.last_check_results.clone();
        Ok(StepCompletionReport {
            passed: false,
            escalated: decision_id.is_some(),
            decision_id,
            step,
            next_step: None,
            plan,
            check_results: results,
            diagnostic: clip(reason, 2000),
        })
    }

    pub fn insert_step(
        &mut self,
        project_id: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<super::ActivePlanDetail> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let mut plan = self.plan_in_scope(project_id, &context)?;
        let request: InsertStepRequest = parse_payload(payload, "d'insertion")?;
        let mut steps = self.steps_for(&plan.plan_id)?;

        if steps.len() >= MAX_STEPS_PER_PLAN {
            return Err(PlannerError::new(
                "plan_step_limit_reached",
                format!("Un plan actif ne peut pas dépasser {MAX_STEPS_PER_PLAN} étapes."),
            ));
        }

        let step_key = request.step_key.trim().to_owned();
        if step_key.is_empty() || step_key.chars().count() > 80 {
            return Err(PlannerError::invalid(
                "stepKey doit compter entre 1 et 80 caractères.",
            ));
        }
        if steps.iter().any(|step| step.step_key == step_key) {
            return Err(PlannerError::new(
                "duplicate_step_key",
                format!("Le stepKey {step_key} existe déjà dans ce plan."),
            ));
        }

        let phase = request.phase.trim().to_owned();
        if !crate::autopilot::AUTOPILOT_STAGES.contains(&phase.as_str()) {
            return Err(PlannerError::invalid(format!("phase inconnue : {phase}.")));
        }

        if let Some(kind) = request.decision_kind.as_deref()
            && !crate::autopilot::DECISION_KINDS.contains(&kind)
        {
            return Err(PlannerError::invalid(format!(
                "decisionKind inconnu : {kind}."
            )));
        }
        if request.title.trim().is_empty() || request.title.chars().count() > 100 {
            return Err(PlannerError::invalid(
                "title doit compter entre 1 et 100 caractères.",
            ));
        }
        if request
            .objective
            .as_deref()
            .is_some_and(|objective| objective.chars().count() > 300)
        {
            return Err(PlannerError::invalid(
                "objective doit compter 300 caractères maximum.",
            ));
        }
        if request.allowed_commands.len() > 10
            || request
                .allowed_commands
                .iter()
                .any(|command| command.trim().is_empty() || command.chars().count() > 240)
        {
            return Err(PlannerError::invalid(
                "allowedCommands doit contenir au plus 10 commandes valides.",
            ));
        }
        verifier::validate_checks(&request.auto_checks)?;

        let anchor = request
            .after_step_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty());

        let position = match anchor {
            Some(key) => steps
                .iter()
                .position(|step| step.step_key == key)
                .ok_or_else(|| {
                    PlannerError::new("step_not_found", format!("afterStepKey {key} inconnu."))
                })?,
            None => steps
                .iter()
                .position(|step| Some(step.step_id.as_str()) == plan.current_step_id.as_deref())
                .or_else(|| {
                    steps
                        .iter()
                        .position(|step| matches!(step.status.as_str(), "active" | "waiting_human"))
                })
                .unwrap_or_else(|| steps.len().saturating_sub(1)),
        };

        let now = now_ms();
        let mut new_step =
            new_step_record(&context, &plan.plan_id, &plan.project_id, &step_key, now);
        new_step.requires_human_gate = request.requires_human_gate;
        new_step.decision_kind = request.decision_kind;
        new_step.skill_slug = request.skill_slug;
        new_step.phase = phase;
        new_step.title = request.title.trim().to_owned();
        new_step.objective = clip(request.objective.as_deref().unwrap_or_default(), 300);
        new_step.allowed_commands = request.allowed_commands;
        new_step.auto_checks = request.auto_checks;

        steps.insert(position + 1, new_step);

        {
            let transaction = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(database_error)?;

            transaction
                .execute(
                    "INSERT INTO active_plan_steps
                     (step_id,plan_id,account_id,channel_id,project_id,step_key,order_index,phase,
                      title,objective,status,requires_human_gate,decision_kind,skill_slug,
                      allowed_commands_json,auto_checks_json,attempt_count,max_attempts,
                      last_check_results_json,last_error,artifact_summary,artifact_paths_json,
                      preview_meta_json,started_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'pending',?11,?12,?13,?14,?15,0,?16,
                            '[]','','','[]','{}',NULL,?17)",
                    params![
                        steps[position + 1].step_id,
                        steps[position + 1].plan_id,
                        steps[position + 1].account_id,
                        steps[position + 1].channel_id,
                        steps[position + 1].project_id,
                        steps[position + 1].step_key,
                        0_i64,
                        steps[position + 1].phase,
                        steps[position + 1].title,
                        steps[position + 1].objective,
                        flag(steps[position + 1].requires_human_gate),
                        steps[position + 1].decision_kind,
                        steps[position + 1].skill_slug,
                        serde_json::to_string(&steps[position + 1].allowed_commands)
                            .map_err(serialization_error)?,
                        serde_json::to_string(&steps[position + 1].auto_checks)
                            .map_err(serialization_error)?,
                        i64::from(steps[position + 1].max_attempts),
                        now
                    ],
                )
                .map_err(database_error)?;

            for (index, step) in steps.iter_mut().enumerate() {
                let order = u32::try_from(index + 1).unwrap_or(u32::MAX);
                transaction
                    .execute(
                        "UPDATE active_plan_steps SET order_index=?1 WHERE step_id=?2",
                        params![i64::from(order), step.step_id],
                    )
                    .map_err(database_error)?;
                step.order_index = order;
            }

            plan.total_steps = u32::try_from(steps.len()).unwrap_or(u32::MAX);
            recount_completed_steps_in_conn(&transaction, &mut plan)?;
            plan.updated_at_ms = now;
            save_plan_in_conn(&transaction, &plan)?;
            transaction.commit().map_err(database_error)?;
        }

        self.show_plan(&plan.project_id)
    }

    pub fn skip_step(
        &mut self,
        project_id: &str,
        step_reference: &str,
        reason: Option<&str>,
    ) -> PlannerResult<super::ActivePlanDetail> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let mut plan = self.plan_in_scope(project_id, &context)?;
        let mut step = self.step_in_plan(&plan.plan_id, step_reference)?;
        if matches!(step.status.as_str(), "done" | "skipped") {
            return Err(PlannerError::new(
                "step_already_final",
                "Une étape déjà clôturée ne peut plus être modifiée.",
            ));
        }

        let reason_trimmed = reason.unwrap_or_default().trim();
        if reason_trimmed.chars().count() < 10 {
            return Err(PlannerError::invalid(
                "Une raison d'au moins 10 caractères est obligatoire pour sauter une étape.",
            ));
        }
        if step.requires_human_gate && !self.gate_resolved(&plan, &step)? {
            return Err(PlannerError::new(
                "human_gate_required",
                "Cette étape exige une décision humaine résolue avant d'être sautée.",
            ));
        }
        let has_mandatory_checks = step
            .auto_checks
            .iter()
            .any(|check| check.kind != "non_empty_artifact")
            || !crate::niche_forge::mandatory_checks::mandatory_checks(&step.step_key).is_empty();
        if has_mandatory_checks && !self.gate_resolved(&plan, &step)? {
            return Err(PlannerError::new(
                "mandatory_step_cannot_be_skipped",
                "Cette étape obligatoire (contrôles automatiques) ne peut pas être sautée sans décision humaine résolue.",
            ));
        }

        let now = now_ms();
        let was_current = plan.current_step_id.as_deref() == Some(step.step_id.as_str());
        let was_paused = plan.status == "paused";
        step.status = "skipped".to_owned();
        step.completed_at_ms = Some(now);
        step.last_error = clip(reason_trimmed, 1000);
        step.updated_at_ms = now;

        let receipt = super::StepReceiptRecord {
            receipt_id: uuid::Uuid::new_v4().to_string(),
            plan_id: plan.plan_id.clone(),
            step_id: step.step_id.clone(),
            account_id: plan.account_id.clone(),
            channel_id: plan.channel_id.clone(),
            project_id: plan.project_id.clone(),
            attempt_number: step.attempt_count.saturating_add(1),
            agent_id: String::new(),
            outcome: "skipped".to_owned(),
            summary: format!("Étape {} sautée : {}", step.step_key, clip(reason_trimmed, 240)),
            metrics: json!({ "reason": reason_trimmed }),
            check_results: Vec::new(),
            artifacts: Vec::new(),
            created_at_ms: now,
        };

        let next_activated = {
            let tx = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(database_error)?;
            save_step_in_conn(&tx, &step)?;
            insert_receipt_in_conn(&tx, &receipt)?;
            recount_completed_steps_in_conn(&tx, &mut plan)?;
            let next = if was_current {
                let next = activate_following_step_in_conn(&tx, &mut plan, &step, now)?;
                if was_paused && plan.status == "active" {
                    plan.status = "paused".to_owned();
                    save_plan_in_conn(&tx, &plan)?;
                }
                next
            } else {
                plan.updated_at_ms = now;
                save_plan_in_conn(&tx, &plan)?;
                None
            };
            tx.commit().map_err(database_error)?;
            next
        };

        if let Some(mut next_step) = next_activated {
            if next_step.requires_human_gate {
                let _ = self.ensure_human_gate_decision_for_step(
                    &mut plan,
                    &mut next_step,
                    "active_planner",
                )?;
            } else if plan.status == "active" {
                let _ = self.autopilot.sync_stage_from_planner(
                    &plan.project_id,
                    &next_step.phase,
                    Some("running"),
                );
            }
        } else if plan.status == "completed" {
            let _ = self.autopilot.sync_stage_from_planner(
                &plan.project_id,
                "delivery",
                Some("completed"),
            );
        }

        self.show_plan(&plan.project_id)
    }

    /// Retour doux `active_planner -> channel_plan_items`, sans dépendance de module.
    pub(crate) fn sync_channel_plan_item_status(
        &self,
        plan: &ActivePlanRecord,
        from_status: &str,
        to_status: &str,
        now: i64,
    ) -> PlannerResult<bool> {
        sync_channel_plan_item_status_in_conn(
            &self.database.connection,
            plan,
            from_status,
            to_status,
            now,
        )
    }

    fn gate_resolved(
        &self,
        plan: &ActivePlanRecord,
        step: &ActivePlanStepRecord,
    ) -> PlannerResult<bool> {
        let (resolved, blocking_pending, _) = verifier::evaluate_human_gate(self, plan, step)
            .map_err(|message| PlannerError::new("autopilot_error", message))?;
        Ok(resolved && !blocking_pending)
    }
}

fn validate_complete_request(request: &CompleteStepRequest) -> PlannerResult<()> {
    if request.agent_id.chars().count() > 120 || request.summary.chars().count() > 2000 {
        return Err(PlannerError::invalid(
            "agentId doit compter 120 caractères maximum et summary 2000 maximum.",
        ));
    }
    if request.artifacts.len() > 20
        || request
            .artifacts
            .iter()
            .any(|path| path.trim().is_empty() || path.chars().count() > 400)
    {
        return Err(PlannerError::invalid(
            "artifacts doit contenir au plus 20 chemins non vides de 400 caractères maximum.",
        ));
    }
    if request
        .composition_id
        .as_deref()
        .is_some_and(|id| id.chars().count() > 128)
    {
        return Err(PlannerError::invalid(
            "compositionId doit compter 128 caractères maximum.",
        ));
    }
    if !request.metrics.is_object() || !request.flags.is_object() {
        return Err(PlannerError::invalid(
            "metrics et flags doivent être des objets JSON.",
        ));
    }
    let Some(preview) = request.preview_meta.as_object() else {
        return Err(PlannerError::invalid(
            "previewMeta doit être un objet JSON.",
        ));
    };
    if preview
        .keys()
        .any(|key| !["kind", "thumbnailPath", "studioView", "timecodeSec"].contains(&key.as_str()))
    {
        return Err(PlannerError::invalid(
            "previewMeta contient une propriété inconnue.",
        ));
    }
    for (field, maximum) in [("kind", 64), ("studioView", 64), ("thumbnailPath", 400)] {
        if preview.get(field).is_some_and(|value| {
            value
                .as_str()
                .is_none_or(|text| text.chars().count() > maximum)
        }) {
            return Err(PlannerError::invalid(format!(
                "previewMeta.{field} doit être une chaîne de {maximum} caractères maximum."
            )));
        }
    }
    if preview.get("timecodeSec").is_some_and(|value| {
        value
            .as_f64()
            .is_none_or(|seconds| !seconds.is_finite() || seconds < 0.0)
    }) {
        return Err(PlannerError::invalid(
            "previewMeta.timecodeSec doit être un nombre positif fini.",
        ));
    }
    Ok(())
}

/// Source unique de routage d'inspection d'une porte humaine (`step_key` prioritaire, repli `phase`).
pub(crate) fn default_decision_target_for_step(
    step_key: &str,
    phase: &str,
    kind: &str,
) -> HumanGateTarget {
    let key = step_key.trim();
    if key == "idea_angle_selection" {
        return HumanGateTarget {
            studio_view: Some("text_audio_workshop"),
            expected_asset_kind: None,
            timecode_sec: None,
        };
    }
    if matches!(key, "visual_shot_list" | "visual_coverage_check") || key.contains("storyboard") {
        return HumanGateTarget {
            studio_view: Some("script_visuals"),
            expected_asset_kind: Some("storyboard:animatic:all"),
            timecode_sec: Some(0.0),
        };
    }
    if key == "human_segment_review" {
        return HumanGateTarget {
            studio_view: Some("montage_video"),
            expected_asset_kind: None,
            timecode_sec: Some(0.0),
        };
    }
    if key == "thumbnail_variants_creation" {
        return HumanGateTarget {
            studio_view: Some("frame_review"),
            expected_asset_kind: None,
            timecode_sec: None,
        };
    }
    if matches!(key, "final_export_gate" | "final_export_and_archive") {
        return HumanGateTarget {
            studio_view: Some("video_review"),
            expected_asset_kind: None,
            timecode_sec: None,
        };
    }
    match phase {
        "ideation" | "script" => HumanGateTarget {
            studio_view: Some("text_audio_workshop"),
            expected_asset_kind: None,
            timecode_sec: None,
        },
        "audio" => HumanGateTarget {
            studio_view: Some("audio_workshop"),
            expected_asset_kind: None,
            timecode_sec: None,
        },
        "visuals" => HumanGateTarget {
            studio_view: Some("script_visuals"),
            expected_asset_kind: None,
            timecode_sec: None,
        },
        "assembly" | "benchmark_audit" => HumanGateTarget {
            studio_view: Some("montage_video"),
            expected_asset_kind: None,
            timecode_sec: Some(0.0),
        },
        "delivery" => HumanGateTarget {
            studio_view: if kind == "choice" {
                Some("frame_review")
            } else {
                Some("video_review")
            },
            expected_asset_kind: None,
            timecode_sec: None,
        },
        _ => HumanGateTarget {
            studio_view: None,
            expected_asset_kind: None,
            timecode_sec: None,
        },
    }
}

#[cfg(test)]
fn default_studio_view_for_step(phase: &str, kind: &str) -> Option<&'static str> {
    default_decision_target_for_step("", phase, kind).studio_view
}

/// Vérifie qu'une demande d'insertion bâtie par un autre module garde la forme attendue ici.
#[cfg(test)]
pub(crate) fn check_insert_step_payload(payload: &Value) -> PlannerResult<()> {
    let request: InsertStepRequest = parse_payload(Some(payload), "d'insertion")?;
    verifier::validate_checks(&request.auto_checks)
}

#[cfg(test)]
mod tests {
    use super::{default_decision_target_for_step, default_studio_view_for_step};

    #[test]
    fn default_studio_view_for_step_maps_phases_and_kinds() {
        assert_eq!(
            default_studio_view_for_step("ideation", "choice"),
            Some("text_audio_workshop")
        );
        assert_eq!(
            default_studio_view_for_step("script", "review_segment"),
            Some("text_audio_workshop")
        );
        assert_eq!(
            default_studio_view_for_step("audio", "review_segment"),
            Some("audio_workshop")
        );
        assert_eq!(
            default_studio_view_for_step("visuals", "provide_asset"),
            Some("script_visuals")
        );
        assert_eq!(
            default_studio_view_for_step("assembly", "review_segment"),
            Some("montage_video")
        );
        assert_eq!(
            default_studio_view_for_step("benchmark_audit", "review_segment"),
            Some("montage_video")
        );
        assert_eq!(
            default_studio_view_for_step("delivery", "choice"),
            Some("frame_review")
        );
        assert_eq!(
            default_studio_view_for_step("delivery", "review_segment"),
            Some("video_review")
        );
        assert_eq!(default_studio_view_for_step("unknown", "choice"), None);
    }

    #[test]
    fn default_decision_target_for_step_maps_step_keys_to_exact_studio_views() {
        let angle = default_decision_target_for_step("idea_angle_selection", "ideation", "choice");
        assert_eq!(angle.studio_view, Some("text_audio_workshop"));
        assert_eq!(angle.expected_asset_kind, None);

        let gate_b =
            default_decision_target_for_step("visual_coverage_check", "visuals", "review_segment");
        assert_eq!(gate_b.studio_view, Some("script_visuals"));
        assert_eq!(gate_b.expected_asset_kind, Some("storyboard:animatic:all"));
        assert_eq!(gate_b.timecode_sec, Some(0.0));

        let seg = default_decision_target_for_step(
            "human_segment_review",
            "benchmark_audit",
            "review_segment",
        );
        assert_eq!(seg.studio_view, Some("montage_video"));
        assert_eq!(seg.timecode_sec, Some(0.0));

        let thumb =
            default_decision_target_for_step("thumbnail_variants_creation", "delivery", "review_segment");
        assert_eq!(thumb.studio_view, Some("frame_review"));

        let export =
            default_decision_target_for_step("final_export_and_archive", "delivery", "unlock_gate");
        assert_eq!(export.studio_view, Some("video_review"));
    }
}
