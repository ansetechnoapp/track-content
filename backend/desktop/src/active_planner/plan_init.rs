//! Instanciation automatique du plan actif depuis le gabarit de niche.

use super::store::{ActivePlannerStore, PlannerContext, flag};
use super::{
    ActivePlanRecord, ActivePlanStepRecord, DEFAULT_MAX_ATTEMPTS, MAX_ATTEMPTS_LIMIT,
    MAX_STEPS_PER_PLAN, PlannerError, PlannerResult, clip, database_error, from_forge, now_ms,
    parse_payload, serialization_error, valid_project_id,
};
use crate::niche_forge::PlanTemplateStep;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct InitRequest {
    title: Option<String>,
    goal_summary: Option<String>,
    agent_id: Option<String>,
    reset: bool,
    force_reset: bool,
    max_attempts_per_step: Option<u32>,
    review_policy: Option<crate::niche_forge::ReviewPolicy>,
}

impl ActivePlannerStore {
    pub fn init_plan(
        &mut self,
        project_id: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<super::ActivePlanDetail> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let request: InitRequest = parse_payload(payload, "de plan")?;
        let context = self.active_context()?;
        if request
            .title
            .as_deref()
            .is_some_and(|title| title.chars().count() > 140)
        {
            return Err(PlannerError::invalid(
                "title doit compter 140 caractères maximum.",
            ));
        }
        if request
            .goal_summary
            .as_deref()
            .is_some_and(|summary| summary.chars().count() > 2000)
        {
            return Err(PlannerError::invalid(
                "goalSummary doit compter 2000 caractères maximum.",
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
        let max_attempts = match request.max_attempts_per_step {
            Some(value) if (1..=MAX_ATTEMPTS_LIMIT).contains(&value) => value,
            Some(_) => {
                return Err(PlannerError::invalid(format!(
                    "maxAttemptsPerStep doit être compris entre 1 et {MAX_ATTEMPTS_LIMIT}."
                )));
            }
            None => DEFAULT_MAX_ATTEMPTS,
        };
        let existing_plan_id = if let Some(existing) = self.plan_for_project(project_id)? {
            self.ensure_plan_scope(&existing, &context)?;
            if !request.reset {
                return self.show_plan(project_id);
            }
            if existing.status == "completed" && !request.force_reset {
                return Err(PlannerError::new(
                    "force_reset_required",
                    "Ce plan est terminé; ajoutez forceReset=true pour le réinitialiser.",
                ));
            }
            Some(existing.plan_id)
        } else {
            None
        };
        let template = match self
            .forge
            .template_get(Some(&context.channel_id))
            .map_err(from_forge)?
        {
            Some(template) => template,
            None => self
                .forge
                .compile_template(Some(&context.channel_id), None)
                .map_err(from_forge)?,
        };
        let template_steps = template.steps;
        if template_steps.is_empty() {
            return Err(PlannerError::new(
                "template_empty",
                "Le gabarit de plan de la niche ne contient aucune étape.",
            ));
        }
        if template_steps.len() > MAX_STEPS_PER_PLAN {
            return Err(PlannerError::new(
                "plan_step_limit_reached",
                format!("Un plan actif ne peut pas dépasser {MAX_STEPS_PER_PLAN} étapes."),
            ));
        }
        for step in &template_steps {
            super::verifier::validate_checks(&step.auto_checks)?;
        }
        let style_version = self
            .forge
            .style_get(Some(&context.channel_id))
            .map_err(from_forge)?
            .map_or(0, |style| style.version);
        let title = match request.title.as_deref().map(str::trim) {
            Some(title) if !title.is_empty() => title.to_owned(),
            _ => clip(&template.title, 140),
        };
        let run_id = self.start_run(
            project_id,
            request.goal_summary.as_deref(),
            request.agent_id.as_deref(),
        )?;
        let now = now_ms();
        let plan_id = format!("plan_{}", Uuid::new_v4().simple());
        let effective_policy = super::review_policy::resolve_effective_policy(
            self,
            &context.account_id,
            &context.channel_id,
            request.review_policy,
        );
        let mut steps = build_steps(
            &context,
            project_id,
            &plan_id,
            &template_steps,
            max_attempts,
            now,
        );
        super::review_policy::apply_review_policy_to_steps(&mut steps, &effective_policy);
        let mut plan = ActivePlanRecord {
            plan_id: plan_id.clone(),
            account_id: context.account_id.clone(),
            channel_id: context.channel_id.clone(),
            project_id: project_id.to_owned(),
            run_id,
            template_id: template.template_id,
            template_version: template.version,
            style_profile_version: style_version,
            title,
            status: "active".to_owned(),
            current_step_id: steps.first().map(|step| step.step_id.clone()),
            total_steps: u32::try_from(steps.len()).unwrap_or(u32::MAX),
            completed_steps: 0,
            last_agent_id: request
                .agent_id
                .map(|agent| agent.trim().to_owned())
                .unwrap_or_default(),
            last_note: String::new(),
            review_policy: effective_policy,
            created_at_ms: now,
            updated_at_ms: now,
        };
        self.insert_plan(&plan, &steps, existing_plan_id.as_deref())?;
        if let Some(mut first_step) = steps.into_iter().next()
            && first_step.requires_human_gate
        {
            let requested_by = plan.last_agent_id.clone();
            let _ = self.ensure_human_gate_decision_for_step(
                &mut plan,
                &mut first_step,
                &requested_by,
            )?;
        }
        self.show_plan(project_id)
    }

    fn start_run(
        &mut self,
        project_id: &str,
        goal_summary: Option<&str>,
        agent_id: Option<&str>,
    ) -> PlannerResult<Option<String>> {
        let mut body = json!({});
        if let Some(goal) = goal_summary.map(str::trim).filter(|goal| !goal.is_empty()) {
            body["goalSummary"] = json!(goal);
        }
        if let Some(agent) = agent_id.map(str::trim).filter(|agent| !agent.is_empty()) {
            body["agentId"] = json!(agent);
        }
        match self.autopilot.start_or_resume_run(project_id, &body) {
            Ok(run) => Ok(Some(run.run_id)),
            Err(error) if error.code == "run_completed" => {
                match self
                    .autopilot
                    .run_by_project(project_id)
                    .map_err(super::from_autopilot)?
                {
                    Some(run) => Ok(Some(run.run_id)),
                    None => Err(super::from_autopilot(error)),
                }
            }
            Err(error) => Err(super::from_autopilot(error)),
        }
    }

    fn insert_plan(
        &self,
        plan: &ActivePlanRecord,
        steps: &[ActivePlanStepRecord],
        replace_plan_id: Option<&str>,
    ) -> PlannerResult<()> {
        let transaction = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        if let Some(plan_id) = replace_plan_id {
            for statement in [
                "DELETE FROM active_plan_receipts WHERE plan_id=?1",
                "DELETE FROM active_plan_steps WHERE plan_id=?1",
                "DELETE FROM active_plans WHERE plan_id=?1",
            ] {
                transaction
                    .execute(statement, [plan_id])
                    .map_err(database_error)?;
            }
        }
        let review_policy_json = serde_json::to_string(&plan.review_policy)
            .unwrap_or_else(|_| "{}".to_owned());
        transaction
            .execute(
                "INSERT INTO active_plans
                 (plan_id,account_id,channel_id,project_id,run_id,template_id,template_version,
                  style_profile_version,title,status,current_step_id,total_steps,completed_steps,
                  last_agent_id,last_note,created_at_ms,updated_at_ms,review_policy_json)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
                params![
                    plan.plan_id,
                    plan.account_id,
                    plan.channel_id,
                    plan.project_id,
                    plan.run_id,
                    plan.template_id,
                    i64::from(plan.template_version),
                    i64::from(plan.style_profile_version),
                    plan.title,
                    plan.status,
                    plan.current_step_id,
                    i64::from(plan.total_steps),
                    i64::from(plan.completed_steps),
                    plan.last_agent_id,
                    plan.last_note,
                    plan.created_at_ms,
                    plan.updated_at_ms,
                    review_policy_json
                ],
            )
            .map_err(database_error)?;
        for step in steps {
            transaction
                .execute(
                    "INSERT INTO active_plan_steps
                     (step_id,plan_id,account_id,channel_id,project_id,step_key,order_index,phase,
                      title,objective,status,requires_human_gate,decision_kind,skill_slug,
                      allowed_commands_json,auto_checks_json,attempt_count,max_attempts,
                      last_check_results_json,last_error,artifact_summary,artifact_paths_json,
                      preview_meta_json,started_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,0,?17,
                            '[]','','','[]','{}',?18,?19)",
                    params![
                        step.step_id,
                        step.plan_id,
                        step.account_id,
                        step.channel_id,
                        step.project_id,
                        step.step_key,
                        i64::from(step.order_index),
                        step.phase,
                        step.title,
                        step.objective,
                        step.status,
                        flag(step.requires_human_gate),
                        step.decision_kind,
                        step.skill_slug,
                        serde_json::to_string(&step.allowed_commands)
                            .map_err(serialization_error)?,
                        serde_json::to_string(&step.auto_checks).map_err(serialization_error)?,
                        i64::from(step.max_attempts),
                        step.started_at_ms,
                        step.updated_at_ms
                    ],
                )
                .map_err(database_error)?;
        }
        transaction.commit().map_err(database_error)
    }
}
pub(super) fn new_step_record(
    context: &PlannerContext,
    plan_id: &str,
    project_id: &str,
    step_key: &str,
    now: i64,
) -> ActivePlanStepRecord {
    ActivePlanStepRecord {
        step_id: format!("step_{}", Uuid::new_v4().simple()),
        plan_id: plan_id.to_owned(),
        account_id: context.account_id.clone(),
        channel_id: context.channel_id.clone(),
        project_id: project_id.to_owned(),
        step_key: step_key.to_owned(),
        order_index: 0,
        phase: String::new(),
        title: String::new(),
        objective: String::new(),
        status: "pending".to_owned(),
        requires_human_gate: false,
        decision_kind: None,
        linked_decision_id: None,
        skill_slug: None,
        allowed_commands: Vec::new(),
        auto_checks: Vec::new(),
        attempt_count: 0,
        max_attempts: DEFAULT_MAX_ATTEMPTS,
        last_check_results: Vec::new(),
        last_error: String::new(),
        artifact_summary: String::new(),
        artifact_paths: Vec::new(),
        preview_meta: json!({}),
        started_at_ms: None,
        completed_at_ms: None,
        updated_at_ms: now,
    }
}

fn build_steps(
    context: &PlannerContext,
    project_id: &str,
    plan_id: &str,
    template_steps: &[PlanTemplateStep],
    max_attempts: u32,
    now: i64,
) -> Vec<ActivePlanStepRecord> {
    template_steps
        .iter()
        .enumerate()
        .map(|(index, template)| {
            let order = u32::try_from(index + 1).unwrap_or(u32::MAX);
            let mut step = new_step_record(context, plan_id, project_id, &template.step_key, now);
            step.order_index = order;
            step.requires_human_gate = template.requires_human_gate;
            step.decision_kind = template.decision_kind.clone();
            step.skill_slug = template.skill_slug.clone();
            step.phase = template.phase.clone();
            step.title = template.title.clone();
            step.objective = template.objective.clone();
            step.allowed_commands = template.allowed_commands.clone();
            step.auto_checks = template.auto_checks.clone();
            step.max_attempts = max_attempts;
            if order == 1 {
                step.status = "active".to_owned();
                step.started_at_ms = Some(now);
            }
            step
        })
        .collect()
}
