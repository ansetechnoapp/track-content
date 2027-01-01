//! Socle SQLite du planificateur actif, isolé par compte et par niche.

use super::{
    ActivePlanDetail, ActivePlanRecord, ActivePlanStepRecord, ActivePlannerSummary, PlannerError,
    PlannerResult, StepReceiptRecord, database_error, from_autopilot, from_forge, from_hub, now_ms,
    serialization_error, valid_project_id,
};
use crate::autopilot::store::AutopilotStore;
use crate::editing_studio::StudioStore;
use crate::niche_forge::store::NicheForgeStore;
use crate::sqlite_pragmas::apply_busy_timeout;
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use rusqlite::{Connection, OptionalExtension, Row, params};

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS active_plans (
    plan_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL UNIQUE,
    run_id TEXT,
    template_id TEXT NOT NULL,
    template_version INTEGER NOT NULL DEFAULT 1,
    style_profile_version INTEGER NOT NULL DEFAULT 0,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    current_step_id TEXT,
    total_steps INTEGER NOT NULL DEFAULT 0,
    completed_steps INTEGER NOT NULL DEFAULT 0,
    last_agent_id TEXT NOT NULL DEFAULT '',
    last_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_active_plans_channel
    ON active_plans(account_id, channel_id, status, updated_at_ms DESC);
CREATE TABLE IF NOT EXISTS active_plan_steps (
    step_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    step_key TEXT NOT NULL,
    order_index INTEGER NOT NULL,
    phase TEXT NOT NULL,
    title TEXT NOT NULL,
    objective TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending',
    requires_human_gate INTEGER NOT NULL DEFAULT 0,
    decision_kind TEXT,
    linked_decision_id TEXT,
    skill_slug TEXT,
    allowed_commands_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_json TEXT NOT NULL DEFAULT '[]',
    attempt_count INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 3,
    last_check_results_json TEXT NOT NULL DEFAULT '[]',
    last_error TEXT NOT NULL DEFAULT '',
    artifact_summary TEXT NOT NULL DEFAULT '',
    artifact_paths_json TEXT NOT NULL DEFAULT '[]',
    preview_meta_json TEXT NOT NULL DEFAULT '{}',
    started_at_ms INTEGER,
    completed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(plan_id, step_key)
);
CREATE INDEX IF NOT EXISTS idx_active_plan_steps_order
    ON active_plan_steps(plan_id, order_index ASC);
CREATE TABLE IF NOT EXISTS active_plan_receipts (
    receipt_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    step_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    attempt_number INTEGER NOT NULL,
    agent_id TEXT NOT NULL DEFAULT '',
    outcome TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    metrics_json TEXT NOT NULL DEFAULT '{}',
    check_results_json TEXT NOT NULL DEFAULT '[]',
    artifacts_json TEXT NOT NULL DEFAULT '[]',
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_active_plan_receipts_project
    ON active_plan_receipts(project_id, created_at_ms DESC);
CREATE TABLE IF NOT EXISTS project_skills (
    project_skill_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    scope_kind TEXT NOT NULL DEFAULT 'project',
    scope_value TEXT NOT NULL DEFAULT '',
    base_niche_skill_slug TEXT,
    title TEXT NOT NULL,
    objective TEXT NOT NULL DEFAULT '',
    rules_add_json TEXT NOT NULL DEFAULT '[]',
    rules_replace_json TEXT NOT NULL DEFAULT '[]',
    parameters_override_json TEXT NOT NULL DEFAULT '{}',
    allowed_commands_add_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_override_json TEXT NOT NULL DEFAULT '[]',
    origin TEXT NOT NULL DEFAULT 'agent_discovered',
    origin_decision_id TEXT,
    promoted_to_niche_skill_id TEXT,
    priority INTEGER NOT NULL DEFAULT 60,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(project_id, slug)
);
CREATE INDEX IF NOT EXISTS idx_project_skills_scope
    ON project_skills(account_id, channel_id, project_id, enabled, scope_kind, priority DESC);
";

pub(crate) const PLAN_COLUMNS: &str = "plan_id,account_id,channel_id,project_id,run_id,\
template_id,template_version,style_profile_version,title,status,current_step_id,total_steps,\
completed_steps,last_agent_id,last_note,created_at_ms,updated_at_ms,review_policy_json";

pub(crate) const STEP_COLUMNS: &str = "step_id,plan_id,account_id,channel_id,project_id,\
step_key,order_index,phase,title,objective,status,requires_human_gate,decision_kind,\
linked_decision_id,skill_slug,allowed_commands_json,auto_checks_json,attempt_count,\
max_attempts,last_check_results_json,last_error,artifact_summary,artifact_paths_json,\
preview_meta_json,started_at_ms,completed_at_ms,updated_at_ms";

const RECEIPT_COLUMNS: &str = "receipt_id,plan_id,step_id,account_id,channel_id,project_id,\
attempt_number,agent_id,outcome,summary,metrics_json,check_results_json,artifacts_json,\
created_at_ms";

#[derive(Clone)]
pub(crate) struct PlannerContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
}

pub struct ActivePlannerStore {
    pub(crate) database: Database,
    pub(crate) hub: WorkspaceHubStore,
    pub(crate) forge: NicheForgeStore,
    pub(crate) autopilot: AutopilotStore,
    pub(crate) studio: StudioStore,
}

impl ActivePlannerStore {
    pub fn open() -> PlannerResult<Self> {
        let database = Database::open().map_err(database_error)?;
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        let forge = NicheForgeStore::open().map_err(from_forge)?;
        let autopilot = AutopilotStore::open().map_err(from_autopilot)?;
        let studio = StudioStore::open().map_err(database_error)?;
        Self::build(database, hub, forge, autopilot, studio)
    }

    /// Lecture légère mono-connexion de l'étape active (1 handle SQLite au lieu de 9).
    pub fn current_step_readonly(project_id: &str) -> PlannerResult<Option<ActivePlanStepRecord>> {
        let project_id = valid_project_id(project_id)?;
        let database = Database::open().map_err(database_error)?;
        let table_exists: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='active_plans'",
                [],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if table_exists == 0 {
            return Ok(None);
        }
        let step_id: Option<String> = database
            .connection
            .query_row(
                "SELECT current_step_id FROM active_plans WHERE project_id=?1",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?
            .flatten();
        let Some(step_id) = step_id else {
            return Ok(None);
        };
        database
            .connection
            .query_row(
                &format!("SELECT {STEP_COLUMNS} FROM active_plan_steps WHERE step_id=?1"),
                [step_id],
                step_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    #[cfg(test)]
    pub(crate) fn from_path(path: &std::path::Path) -> PlannerResult<Self> {
        let open = || Database::open_at(path).map_err(database_error);
        let hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let autopilot_hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let autopilot =
            AutopilotStore::from_isolated(open()?, autopilot_hub).map_err(from_autopilot)?;
        let forge = NicheForgeStore::from_path(path).map_err(from_forge)?;
        let studio = StudioStore {
            database: open()?,
            desktop_root: path.to_path_buf(),
            canonical_project_root: None,
        };
        Self::build(open()?, hub, forge, autopilot, studio)
    }

    fn build(
        database: Database,
        hub: WorkspaceHubStore,
        forge: NicheForgeStore,
        autopilot: AutopilotStore,
        studio: StudioStore,
    ) -> PlannerResult<Self> {
        apply_busy_timeout(&database.connection).map_err(database_error)?;
        let store = Self {
            database,
            hub,
            forge,
            autopilot,
            studio,
        };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> PlannerResult<()> {
        self.database
            .connection
            .execute_batch(SCHEMA_SQL)
            .map_err(database_error)?;
        self.ensure_plan_columns()
    }

    fn ensure_plan_columns(&self) -> PlannerResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(active_plans)")
            .map_err(database_error)?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(database_error)?;
        if !columns.iter().any(|column| column == "review_policy_json") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE active_plans ADD COLUMN review_policy_json TEXT NOT NULL DEFAULT '{}'",
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    pub(crate) fn active_context(&self) -> PlannerResult<PlannerContext> {
        if let Some(scope) = crate::execution_scope::ExecutionScope::autonomous_from_env()
            .map_err(PlannerError::invalid)?
        {
            let channel_name: Option<String> = self
                .database
                .connection
                .query_row(
                    "SELECT name FROM workspace_channels
                     WHERE account_id=?1 AND channel_id=?2 AND archived=0",
                    params![scope.account_id, scope.channel_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(database_error)?;
            let channel_name = channel_name.ok_or_else(|| {
                PlannerError::new(
                    "channel_not_found",
                    "La chaîne du scope autonome est introuvable ou archivée.",
                )
            })?;
            return Ok(PlannerContext {
                account_id: scope.account_id,
                channel_id: scope.channel_id,
                channel_name,
            });
        }
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        Ok(PlannerContext {
            account_id: summary.active_account.account_id,
            channel_id: summary.active_channel.channel_id,
            channel_name: summary.active_channel.name,
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> PlannerResult<()> {
        if self.hub.bootstrap_summary().map_err(from_hub)?.locked {
            return Err(PlannerError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier un plan actif.",
            ));
        }
        Ok(())
    }

    pub(crate) fn plan_for_project(
        &self,
        project_id: &str,
    ) -> PlannerResult<Option<ActivePlanRecord>> {
        self.database
            .connection
            .query_row(
                &format!("SELECT {PLAN_COLUMNS} FROM active_plans WHERE project_id=?1"),
                [project_id],
                plan_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    /// Vérifie qu'un projet appartient bien au compte et à la niche actifs.
    pub(crate) fn ensure_plan_scope(
        &self,
        plan: &ActivePlanRecord,
        context: &PlannerContext,
    ) -> PlannerResult<()> {
        if plan.account_id != context.account_id || plan.channel_id != context.channel_id {
            return Err(PlannerError::new(
                "project_scope_mismatch",
                "Ce projet possède un plan actif dans un autre compte ou une autre niche.",
            ));
        }
        Ok(())
    }

    pub(crate) fn plan_in_scope(
        &self,
        project_id: &str,
        context: &PlannerContext,
    ) -> PlannerResult<ActivePlanRecord> {
        let project_id = valid_project_id(project_id)?;
        let plan = self.plan_for_project(project_id)?.ok_or_else(|| {
            PlannerError::new(
                "plan_not_found",
                "Aucun plan actif ne correspond à ce projet.",
            )
        })?;
        self.ensure_plan_scope(&plan, context)?;
        Ok(plan)
    }

    pub(crate) fn steps_for(&self, plan_id: &str) -> PlannerResult<Vec<ActivePlanStepRecord>> {
        steps_for_in_conn(&self.database.connection, plan_id)
    }

    /// Étape en cours du plan d'un projet, sans resynchroniser ni rien écrire.
    pub fn current_step(&self, project_id: &str) -> PlannerResult<Option<ActivePlanStepRecord>> {
        match self
            .status(Some(project_id))?
            .active_plan
            .and_then(|plan| plan.current_step_id)
        {
            Some(step_id) => self.step_by_id(&step_id),
            None => Ok(None),
        }
    }

    pub(crate) fn step_by_id(&self, step_id: &str) -> PlannerResult<Option<ActivePlanStepRecord>> {
        self.database
            .connection
            .query_row(
                &format!("SELECT {STEP_COLUMNS} FROM active_plan_steps WHERE step_id=?1"),
                [step_id],
                step_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    /// Accepte un `step_id` complet ou un `step_key` lisible.
    pub(crate) fn step_in_plan(
        &self,
        plan_id: &str,
        step_id_or_key: &str,
    ) -> PlannerResult<ActivePlanStepRecord> {
        let reference = step_id_or_key.trim();
        if reference.is_empty() {
            return Err(PlannerError::invalid("L'identifiant d'étape est requis."));
        }
        let step = self.step_by_id(reference)?;
        let step = match step {
            Some(step) if step.plan_id == plan_id => step,
            _ => self
                .steps_for(plan_id)?
                .into_iter()
                .find(|step| step.step_key == reference)
                .ok_or_else(|| {
                    PlannerError::new(
                        "step_not_found",
                        format!("L'étape {reference} n'existe pas dans ce plan."),
                    )
                })?,
        };
        Ok(step)
    }

    pub(crate) fn save_plan(&self, plan: &ActivePlanRecord) -> PlannerResult<()> {
        save_plan_in_conn(&self.database.connection, plan)
    }

    pub(crate) fn save_step(&self, step: &ActivePlanStepRecord) -> PlannerResult<()> {
        save_step_in_conn(&self.database.connection, step)
    }

    /// Plan actif ou en attente humaine du projet, sinon le plus récent de la niche.
    pub(crate) fn resolve_active_plan(
        &self,
        project_id: Option<&str>,
        context: &PlannerContext,
    ) -> PlannerResult<ActivePlanRecord> {
        if let Some(project_id) = project_id.map(str::trim).filter(|id| !id.is_empty()) {
            return self.plan_in_scope(project_id, context);
        }
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {PLAN_COLUMNS} FROM active_plans
                     WHERE account_id=?1 AND channel_id=?2
                       AND status IN ('active','waiting_human')
                     ORDER BY updated_at_ms DESC,plan_id LIMIT 1"
                ),
                params![context.account_id, context.channel_id],
                plan_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                PlannerError::new(
                    "plan_not_found",
                    "Aucun plan actif dans la niche active; lancez `active-planner init <project-id>`.",
                )
            })
    }

    pub fn status(&self, project_id: Option<&str>) -> PlannerResult<ActivePlannerSummary> {
        let context = self.active_context()?;
        let plans = self.list_plans(Some(&context.channel_id), None)?;
        let active_plan = match project_id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => {
                let id = valid_project_id(id)?;
                match self.plan_for_project(id)? {
                    Some(plan) => {
                        self.ensure_plan_scope(&plan, &context)?;
                        Some(plan)
                    }
                    None => None,
                }
            }
            None => plans
                .iter()
                .find(|plan| {
                    plan.account_id == context.account_id
                        && plan.channel_id == context.channel_id
                        && matches!(plan.status.as_str(), "active" | "waiting_human")
                })
                .cloned(),
        };
        let pending_human_count = plans
            .iter()
            .filter(|plan| plan.status == "waiting_human")
            .count();
        Ok(ActivePlannerSummary {
            account_id: context.account_id,
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            plan_count: plans.len(),
            pending_human_count,
            active_plan,
        })
    }

    pub fn list_plans(
        &self,
        channel_id: Option<&str>,
        status: Option<&str>,
    ) -> PlannerResult<Vec<ActivePlanRecord>> {
        let (account_id, resolved_channel_id) =
            if let Some(scope) = crate::execution_scope::ExecutionScope::autonomous_from_env()
                .map_err(PlannerError::invalid)?
            {
                let target_ch = channel_id
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .unwrap_or(&scope.channel_id)
                    .to_owned();
                (scope.account_id, target_ch)
            } else {
                let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
                let ch = match channel_id.map(str::trim).filter(|id| !id.is_empty()) {
                    Some(id) => summary
                        .channels
                        .iter()
                        .find(|channel| channel.channel_id == id)
                        .map(|channel| channel.channel_id.clone())
                        .ok_or_else(|| {
                            PlannerError::new(
                                "channel_not_found",
                                "Cette niche n'appartient pas au compte actif.",
                            )
                        })?,
                    None => summary.active_channel.channel_id,
                };
                (summary.active_account.account_id, ch)
            };
        if let Some(status) = status
            && !super::PLAN_STATUSES.contains(&status)
        {
            return Err(PlannerError::new(
                "invalid_status",
                "Statut de plan inconnu.",
            ));
        }
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {PLAN_COLUMNS} FROM active_plans
                 WHERE account_id=?1 AND channel_id=?2 AND (?3 IS NULL OR status=?3)
                 ORDER BY updated_at_ms DESC,plan_id"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![account_id, resolved_channel_id, status],
                plan_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<PlannerResult<Vec<_>>>()
    }

    pub fn list_receipts(
        &self,
        project_id: &str,
        step_id: Option<&str>,
        limit: usize,
    ) -> PlannerResult<Vec<StepReceiptRecord>> {
        let project_id = valid_project_id(project_id)?;
        if limit == 0 {
            return Err(PlannerError::new(
                "invalid_limit",
                "La limite de reçus doit être un entier positif.",
            ));
        }
        let context = self.active_context()?;
        self.plan_in_scope(project_id, &context)?;
        let limit = i64::try_from(limit.min(200)).unwrap_or(200);
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {RECEIPT_COLUMNS} FROM active_plan_receipts
                 WHERE project_id=?1 AND (?2 IS NULL OR step_id=?2)
                 ORDER BY created_at_ms DESC,receipt_id LIMIT ?3"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![project_id, step_id, limit], receipt_from_row)
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<PlannerResult<Vec<_>>>()
    }

    pub fn show_plan(&mut self, project_id: &str) -> PlannerResult<ActivePlanDetail> {
        self.show_plan_with_sync(project_id)
            .map(|(detail, _)| detail)
    }

    /// Lit le plan actif et indique si la resynchronisation a réellement écrit.
    pub fn show_plan_with_sync(
        &mut self,
        project_id: &str,
    ) -> PlannerResult<(ActivePlanDetail, bool)> {
        let synced = self.sync_decisions_if_unlocked(project_id)?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let plan = self.plan_in_scope(project_id, &context)?;
        let steps = self.steps_for(&plan.plan_id)?;
        let receipts = self.list_receipts(project_id, None, 10)?;
        Ok((
            ActivePlanDetail {
                plan,
                steps,
                receipts,
            },
            synced,
        ))
    }

    /// Resynchronise les décisions humaines seulement si le compte est déverrouillé.
    pub fn sync_decisions_if_unlocked(
        &mut self,
        project_id: &str,
    ) -> PlannerResult<bool> {
        if self.hub.bootstrap_summary().map_err(from_hub)?.locked {
            return Ok(false);
        }
        self.sync_decisions_for_project(project_id)
    }

    /// Débloque automatiquement les étapes dont la décision humaine est fermée,
    /// et auto-répare toute porte humaine active orpheline (`linked_decision_id == None`).
    pub fn sync_decisions_for_project(&mut self, project_id: &str) -> PlannerResult<bool> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let mut plan = self.plan_in_scope(project_id, &context)?;
        let decisions = self
            .autopilot
            .list_decisions(Some(project_id), Some("all"))
            .map_err(from_autopilot)?;
        let mut changed = false;
        let mut first_unlocked_step: Option<(u32, String)> = None;
        for mut step in self.steps_for(&plan.plan_id)? {
            if step.status != "waiting_human" {
                continue;
            }
            let Some(decision_id) = step.linked_decision_id.as_deref() else {
                continue;
            };
            let closed = decisions.iter().any(|decision| {
                decision.decision_id == decision_id
                    && matches!(decision.status.as_str(), "resolved" | "dismissed")
            });
            if !closed {
                continue;
            }
            if step.attempt_count >= step.max_attempts {
                step.attempt_count = 0;
            }
            step.status = "active".to_owned();
            step.last_error.clear();
            step.updated_at_ms = now_ms();
            self.save_step(&step)?;
            if first_unlocked_step
                .as_ref()
                .is_none_or(|(order, _)| step.order_index < *order)
            {
                first_unlocked_step = Some((step.order_index, step.step_id.clone()));
            }
            changed = true;
        }
        if changed {
            let steps = self.steps_for(&plan.plan_id)?;
            let remaining = steps
                .iter()
                .any(|step| matches!(step.status.as_str(), "waiting_human" | "blocked"));
            if !remaining {
                plan.status = "active".to_owned();
                plan.current_step_id = first_unlocked_step
                    .map(|(_, step_id)| step_id)
                    .or(plan.current_step_id);
                plan.updated_at_ms = now_ms();
                self.save_plan(&plan)?;
            }
        }
        if plan.status == "active"
            && let Some(current_id) = plan.current_step_id.clone()
            && let Some(mut current_step) = self.step_by_id(&current_id)?
            && current_step.status == "active"
            && current_step.requires_human_gate
            && current_step.linked_decision_id.is_none()
            && self
                .ensure_human_gate_decision_for_step(
                    &mut plan,
                    &mut current_step,
                    "active_planner",
                )?
                .is_some()
        {
            changed = true;
        }
        Ok(changed)
    }
}

pub(crate) fn steps_for_in_conn(
    conn: &Connection,
    plan_id: &str,
) -> PlannerResult<Vec<ActivePlanStepRecord>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {STEP_COLUMNS} FROM active_plan_steps
             WHERE plan_id=?1 ORDER BY order_index ASC,step_id"
        ))
        .map_err(database_error)?;
    let rows = statement
        .query_map([plan_id], step_from_row)
        .map_err(database_error)?;
    rows.map(|row| row.map_err(database_error))
        .collect::<PlannerResult<Vec<_>>>()
}

pub(crate) fn save_plan_in_conn(conn: &Connection, plan: &ActivePlanRecord) -> PlannerResult<()> {
    conn.execute(
        "UPDATE active_plans SET run_id=?1,template_id=?2,template_version=?3,
         style_profile_version=?4,title=?5,status=?6,current_step_id=?7,
         total_steps=?8,completed_steps=?9,last_agent_id=?10,last_note=?11,
         updated_at_ms=?12
         WHERE plan_id=?13",
        params![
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
            plan.updated_at_ms,
            plan.plan_id
        ],
    )
    .map_err(database_error)
    .map(|_| ())
}

pub(crate) fn save_step_in_conn(
    conn: &Connection,
    step: &ActivePlanStepRecord,
) -> PlannerResult<()> {
    let allowed = serde_json::to_string(&step.allowed_commands).map_err(serialization_error)?;
    let checks = serde_json::to_string(&step.auto_checks).map_err(serialization_error)?;
    let results =
        serde_json::to_string(&step.last_check_results).map_err(serialization_error)?;
    let paths = serde_json::to_string(&step.artifact_paths).map_err(serialization_error)?;
    let preview = serde_json::to_string(&step.preview_meta).map_err(serialization_error)?;
    conn.execute(
        "UPDATE active_plan_steps SET step_key=?1,order_index=?2,phase=?3,title=?4,
         objective=?5,status=?6,requires_human_gate=?7,decision_kind=?8,
         linked_decision_id=?9,skill_slug=?10,allowed_commands_json=?11,
         auto_checks_json=?12,attempt_count=?13,max_attempts=?14,
         last_check_results_json=?15,last_error=?16,artifact_summary=?17,
         artifact_paths_json=?18,preview_meta_json=?19,started_at_ms=?20,
         completed_at_ms=?21,updated_at_ms=?22
         WHERE step_id=?23",
        params![
            step.step_key,
            i64::from(step.order_index),
            step.phase,
            step.title,
            step.objective,
            step.status,
            flag(step.requires_human_gate),
            step.decision_kind,
            step.linked_decision_id,
            step.skill_slug,
            allowed,
            checks,
            i64::from(step.attempt_count),
            i64::from(step.max_attempts),
            results,
            step.last_error,
            step.artifact_summary,
            paths,
            preview,
            step.started_at_ms,
            step.completed_at_ms,
            step.updated_at_ms,
            step.step_id
        ],
    )
    .map_err(database_error)
    .map(|_| ())
}

pub(crate) fn insert_receipt_in_conn(
    conn: &Connection,
    receipt: &StepReceiptRecord,
) -> PlannerResult<()> {
    let metrics = serde_json::to_string(&receipt.metrics).map_err(serialization_error)?;
    let results = serde_json::to_string(&receipt.check_results).map_err(serialization_error)?;
    let artifacts = serde_json::to_string(&receipt.artifacts).map_err(serialization_error)?;
    conn.execute(
        "INSERT INTO active_plan_receipts
         (receipt_id,plan_id,step_id,account_id,channel_id,project_id,attempt_number,
          agent_id,outcome,summary,metrics_json,check_results_json,artifacts_json,
          created_at_ms)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![
            receipt.receipt_id,
            receipt.plan_id,
            receipt.step_id,
            receipt.account_id,
            receipt.channel_id,
            receipt.project_id,
            i64::from(receipt.attempt_number),
            receipt.agent_id,
            receipt.outcome,
            receipt.summary,
            metrics,
            results,
            artifacts,
            receipt.created_at_ms
        ],
    )
    .map_err(database_error)
    .map(|_| ())
}

pub(crate) fn recount_completed_steps_in_conn(
    conn: &Connection,
    plan: &mut ActivePlanRecord,
) -> PlannerResult<()> {
    let completed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM active_plan_steps
             WHERE plan_id=?1 AND status IN ('done','skipped')",
            [&plan.plan_id],
            |row| row.get(0),
        )
        .map_err(database_error)?;
    plan.completed_steps = u32::try_from(completed).unwrap_or(u32::MAX);
    Ok(())
}

pub(crate) fn plan_from_row(row: &Row<'_>) -> rusqlite::Result<ActivePlanRecord> {
    let review_policy_raw: String = row.get(17).unwrap_or_else(|_| "{}".to_owned());
    let review_policy = if review_policy_raw.trim().is_empty() || review_policy_raw.trim() == "{}" {
        crate::niche_forge::ReviewPolicy::default()
    } else {
        serde_json::from_str(&review_policy_raw).unwrap_or_default()
    };
    Ok(ActivePlanRecord {
        plan_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        project_id: row.get(3)?,
        run_id: row.get(4)?,
        template_id: row.get(5)?,
        template_version: u32_value(row, 6)?,
        style_profile_version: u32_value(row, 7)?,
        title: row.get(8)?,
        status: row.get(9)?,
        current_step_id: row.get(10)?,
        total_steps: u32_value(row, 11)?,
        completed_steps: u32_value(row, 12)?,
        last_agent_id: row.get(13)?,
        last_note: row.get(14)?,
        review_policy,
        created_at_ms: row.get(15)?,
        updated_at_ms: row.get(16)?,
    })
}

pub(crate) fn step_from_row(row: &Row<'_>) -> rusqlite::Result<ActivePlanStepRecord> {
    Ok(ActivePlanStepRecord {
        step_id: row.get(0)?,
        plan_id: row.get(1)?,
        account_id: row.get(2)?,
        channel_id: row.get(3)?,
        project_id: row.get(4)?,
        step_key: row.get(5)?,
        order_index: u32_value(row, 6)?,
        phase: row.get(7)?,
        title: row.get(8)?,
        objective: row.get(9)?,
        status: row.get(10)?,
        requires_human_gate: row.get::<_, i64>(11)? != 0,
        decision_kind: row.get(12)?,
        linked_decision_id: row.get(13)?,
        skill_slug: row.get(14)?,
        allowed_commands: json_column(row, 15)?,
        auto_checks: json_column(row, 16)?,
        attempt_count: u32_value(row, 17)?,
        max_attempts: u32_value(row, 18)?,
        last_check_results: json_column(row, 19)?,
        last_error: row.get(20)?,
        artifact_summary: row.get(21)?,
        artifact_paths: json_column(row, 22)?,
        preview_meta: json_column(row, 23)?,
        started_at_ms: row.get(24)?,
        completed_at_ms: row.get(25)?,
        updated_at_ms: row.get(26)?,
    })
}

fn receipt_from_row(row: &Row<'_>) -> rusqlite::Result<StepReceiptRecord> {
    Ok(StepReceiptRecord {
        receipt_id: row.get(0)?,
        plan_id: row.get(1)?,
        step_id: row.get(2)?,
        account_id: row.get(3)?,
        channel_id: row.get(4)?,
        project_id: row.get(5)?,
        attempt_number: u32_value(row, 6)?,
        agent_id: row.get(7)?,
        outcome: row.get(8)?,
        summary: row.get(9)?,
        metrics: json_column(row, 10)?,
        check_results: json_column(row, 11)?,
        artifacts: json_column(row, 12)?,
        created_at_ms: row.get(13)?,
    })
}

pub(crate) fn flag(value: bool) -> i64 {
    if value { 1 } else { 0 }
}

fn u32_value(row: &Row<'_>, index: usize) -> rusqlite::Result<u32> {
    let value: i64 = row.get(index)?;
    Ok(u32::try_from(value).unwrap_or(0))
}

fn json_column<T: serde::de::DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(index)?;
    serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
