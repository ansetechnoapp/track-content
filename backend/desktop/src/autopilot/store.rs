use super::{
    AUTOPILOT_RUN_STATUSES, AUTOPILOT_STAGES, AutopilotError, AutopilotResult,
    AutopilotRunRecord, AutopilotSummary, StageCheckpoint,
};
use crate::sqlite_pragmas::apply_busy_timeout;
use crate::storage::Database;
use crate::workspace_hub::{WorkspaceBootstrapSummary, store::WorkspaceHubStore};
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[path = "store_decisions.rs"]
mod store_decisions;
pub use store_decisions::DecisionResolution;

const RUN_COLUMNS: &str = "run_id,account_id,channel_id,project_id,reference_video_id,\
    benchmark_id,autonomy_mode,current_stage,status,goal_summary,stage_checkpoints_json,\
    last_agent_id,last_note,created_at_ms,updated_at_ms";

#[derive(Clone)]
pub(crate) struct AutopilotContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct RunRequest {
    #[serde(alias = "reference_video_id")]
    reference_video_id: Option<String>,
    #[serde(alias = "benchmark_id")]
    benchmark_id: Option<String>,
    #[serde(alias = "goal_summary")]
    goal_summary: Option<String>,
    #[serde(alias = "agent_id")]
    agent_id: Option<String>,
    summary: Option<String>,
    artifacts: Vec<Value>,
    #[serde(alias = "next_stage")]
    next_stage: Option<String>,
    stage: Option<String>,
}

pub struct AutopilotStore {
    pub(super) database: Database,
    pub(super) hub: WorkspaceHubStore,
}

impl AutopilotStore {
    pub fn open() -> AutopilotResult<Self> {
        let database = Database::open().map_err(database_error)?;
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        Self::build(database, hub)
    }

    #[cfg(test)]
    pub(crate) fn from_isolated(
        database: Database,
        hub: WorkspaceHubStore,
    ) -> AutopilotResult<Self> {
        Self::build(database, hub)
    }

    pub fn build(database: Database, hub: WorkspaceHubStore) -> AutopilotResult<Self> {
        apply_busy_timeout(&database.connection).map_err(database_error)?;
        let store = Self { database, hub };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> AutopilotResult<()> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS autopilot_runs (
                    run_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    project_id TEXT NOT NULL UNIQUE,
                    reference_video_id TEXT,
                    benchmark_id TEXT,
                    autonomy_mode TEXT NOT NULL DEFAULT 'autopilot',
                    current_stage TEXT NOT NULL DEFAULT 'ideation',
                    status TEXT NOT NULL DEFAULT 'running',
                    goal_summary TEXT NOT NULL DEFAULT '',
                    stage_checkpoints_json TEXT NOT NULL DEFAULT '[]',
                    last_agent_id TEXT NOT NULL DEFAULT '',
                    last_note TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_autopilot_runs_channel
                    ON autopilot_runs(channel_id, status, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS autopilot_decisions (
                    decision_id TEXT PRIMARY KEY,
                    run_id TEXT NOT NULL,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    project_id TEXT NOT NULL,
                    stage TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    title TEXT NOT NULL,
                    prompt TEXT NOT NULL,
                    options_json TEXT NOT NULL DEFAULT '[]',
                    target_screen TEXT NOT NULL DEFAULT '',
                    target_studio_view TEXT NOT NULL DEFAULT '',
                    target_timecode_sec REAL,
                    expected_asset_kind TEXT NOT NULL DEFAULT '',
                    blocking INTEGER NOT NULL DEFAULT 1,
                    status TEXT NOT NULL DEFAULT 'pending',
                    requested_by_agent TEXT NOT NULL DEFAULT '',
                    selected_option_id TEXT NOT NULL DEFAULT '',
                    response_text TEXT NOT NULL DEFAULT '',
                    provided_path TEXT NOT NULL DEFAULT '',
                    remembered_directive TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL,
                    resolved_at_ms INTEGER,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_autopilot_decisions_channel
                    ON autopilot_decisions(channel_id, status, created_at_ms DESC);
                CREATE INDEX IF NOT EXISTS idx_autopilot_decisions_project
                    ON autopilot_decisions(project_id, status, created_at_ms DESC);",
            )
            .map_err(database_error)?;
        self.add_column_if_missing(
            "ALTER TABLE autopilot_decisions
             ADD COLUMN audio_session_ids_json TEXT NOT NULL DEFAULT '[]'",
        )
    }

    fn add_column_if_missing(&self, statement: &str) -> AutopilotResult<()> {
        match self.database.connection.execute(statement, []) {
            Ok(_) => Ok(()),
            Err(error) if error.to_string().contains("duplicate column name") => Ok(()),
            Err(error) => Err(database_error(error)),
        }
    }

    pub(crate) fn active_context(
        &self,
        channel_id: Option<&str>,
    ) -> AutopilotResult<AutopilotContext> {
        if channel_id.map(str::trim).filter(|id| !id.is_empty()).is_none()
            && let Some(scope) = crate::execution_scope::ExecutionScope::autonomous_from_env()
                .map_err(|msg| AutopilotError::new("invalid_scope", msg))?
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
                AutopilotError::new(
                    "channel_not_found",
                    "La chaîne du scope autonome est introuvable ou archivée.",
                )
            })?;
            return Ok(AutopilotContext {
                account_id: scope.account_id,
                channel_id: scope.channel_id,
                channel_name,
            });
        }
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let channel = match channel_id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => summary
                .channels
                .iter()
                .find(|channel| channel.channel_id == id)
                .ok_or_else(|| {
                    AutopilotError::new(
                        "channel_not_found",
                        "Cette niche n’appartient pas au compte actif.",
                    )
                })?,
            None => &summary.active_channel,
        };
        Ok(AutopilotContext {
            account_id: summary.active_account.account_id,
            channel_id: channel.channel_id.clone(),
            channel_name: channel.name.clone(),
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> AutopilotResult<()> {
        if self.hub.bootstrap_summary().map_err(from_hub)?.locked {
            return Err(AutopilotError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier l’autopilote.",
            ));
        }
        Ok(())
    }

    pub fn start_or_resume_run(
        &mut self,
        project_id: &str,
        payload: &Value,
    ) -> AutopilotResult<AutopilotRunRecord> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let request: RunRequest = parse_payload(payload)?;
        validate_run_request(&request)?;
        let context = self.active_context(None)?;
        let now = now_ms();
        if let Some(mut run) = self.run_by_project(project_id)? {
            ensure_run_scope(&run, &context)?;
            match run.status.as_str() {
                "paused" | "failed" | "idle" => {
                    let has_blockers = self.has_blocking_decisions(project_id, &context)?;
                    let status = if has_blockers { "waiting_human" } else { "running" };
                    self.database
                        .connection
                        .execute(
                            "UPDATE autopilot_runs
                             SET status=?1,reference_video_id=COALESCE(?2,reference_video_id),
                                 benchmark_id=COALESCE(?3,benchmark_id),
                                 goal_summary=COALESCE(?4,goal_summary),updated_at_ms=?5
                             WHERE project_id=?6 AND account_id=?7 AND channel_id=?8",
                            params![
                                status,
                                request.reference_video_id,
                                request.benchmark_id,
                                request.goal_summary,
                                now,
                                project_id,
                                context.account_id,
                                context.channel_id
                            ],
                        )
                        .map_err(database_error)?;
                    run.status = status.to_owned();
                    run.reference_video_id = request.reference_video_id.or(run.reference_video_id);
                    run.benchmark_id = request.benchmark_id.or(run.benchmark_id);
                    if let Some(goal) = request.goal_summary {
                        run.goal_summary = goal;
                    }
                    run.updated_at_ms = now;
                }
                "completed" => {
                    return Err(AutopilotError::new(
                        "run_completed",
                        "Ce projet possède déjà un autopilote terminé.",
                    ));
                }
                _ => {}
            }
            return Ok(run);
        }

        let workspace = self.hub.bootstrap_summary().map_err(from_hub)?;
        let autonomy_mode = match workspace.active_account.collab_preferences.autonomy_mode {
            crate::workspace_hub::AutonomyMode::Autopilot => "autopilot",
            crate::workspace_hub::AutonomyMode::Guided => "guided",
            crate::workspace_hub::AutonomyMode::ReviewAll => "review_all",
        };
        let run_id = format!("run_{}", Uuid::new_v4().simple());
        self.database
            .connection
            .execute(
                "INSERT INTO autopilot_runs
                 (run_id,account_id,channel_id,project_id,reference_video_id,benchmark_id,
                  autonomy_mode,current_stage,status,goal_summary,stage_checkpoints_json,
                  last_agent_id,last_note,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,'ideation','running',?8,'[]','','',?9,?9)",
                params![
                    run_id,
                    context.account_id,
                    context.channel_id,
                    project_id,
                    request.reference_video_id,
                    request.benchmark_id,
                    autonomy_mode,
                    request.goal_summary.unwrap_or_default(),
                    now
                ],
            )
            .map_err(database_error)?;
        self.run_by_project(project_id)?
            .ok_or_else(|| AutopilotError::new("run_not_found", "Le run créé est introuvable."))
    }

    pub fn advance_stage(
        &mut self,
        project_id: &str,
        payload: &Value,
    ) -> AutopilotResult<AutopilotRunRecord> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let request: RunRequest = parse_payload(payload)?;
        validate_run_request(&request)?;
        let context = self.active_context(None)?;
        let mut run = self.scoped_run(project_id, &context)?;
        if request
            .stage
            .as_deref()
            .is_some_and(|stage| stage != run.current_stage)
        {
            return Err(AutopilotError::new(
                "stage_mismatch",
                "L’étape fournie ne correspond pas à l’étape courante.",
            ));
        }
        if self.has_blocking_decisions(project_id, &context)? {
            return Err(AutopilotError::new(
                "pending_decisions_blocking",
                "Résolvez les décisions humaines bloquantes avant de passer à l’étape suivante.",
            ));
        }
        if run.status != "running" {
            return Err(AutopilotError::new(
                "run_not_running",
                "L’autopilote doit être actif pour avancer d’une étape.",
            ));
        }
        let now = now_ms();
        run.stage_checkpoints.push(StageCheckpoint {
            stage: run.current_stage.clone(),
            completed_at_ms: now,
            agent_id: request.agent_id.unwrap_or_default(),
            summary: request.summary.unwrap_or_default(),
            artifacts: request.artifacts,
        });
        let next_stage = request.next_stage.as_deref();
        if let Some(stage) = next_stage
            && !AUTOPILOT_STAGES.contains(&stage)
        {
            return Err(AutopilotError::new(
                "invalid_stage",
                "L’étape suivante ne fait pas partie du workflow autopilote.",
            ));
        }
        let status = if run.current_stage == "delivery" && next_stage.is_none() {
            "completed"
        } else {
            "running"
        };
        let current_stage = match next_stage {
            Some(stage) => stage.to_owned(),
            None if status == "completed" => run.current_stage.clone(),
            None => {
                let index = AUTOPILOT_STAGES
                    .iter()
                    .position(|stage| *stage == run.current_stage)
                    .ok_or_else(|| {
                        AutopilotError::new("invalid_stage", "L’étape courante est invalide.")
                    })?;
                AUTOPILOT_STAGES
                    .get(index + 1)
                    .copied()
                    .ok_or_else(|| {
                        AutopilotError::new("invalid_stage", "Aucune étape suivante n’existe.")
                    })?
                    .to_owned()
            }
        };
        let checkpoints =
            serde_json::to_string(&run.stage_checkpoints).map_err(serialization_error)?;
        let last_agent = run
            .stage_checkpoints
            .last()
            .map(|checkpoint| checkpoint.agent_id.as_str())
            .unwrap_or("");
        let last_note = run
            .stage_checkpoints
            .last()
            .map(|checkpoint| checkpoint.summary.as_str())
            .unwrap_or("");
        self.database
            .connection
            .execute(
                "UPDATE autopilot_runs
                 SET current_stage=?1,status=?2,stage_checkpoints_json=?3,
                     last_agent_id=?4,last_note=?5,updated_at_ms=?6
                 WHERE project_id=?7 AND account_id=?8 AND channel_id=?9",
                params![
                    current_stage,
                    status,
                    checkpoints,
                    last_agent,
                    last_note,
                    now,
                    project_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        run.current_stage = current_stage;
        run.status = status.to_owned();
        run.last_agent_id = last_agent.to_owned();
        run.last_note = last_note.to_owned();
        run.updated_at_ms = now;
        Ok(run)
    }

    pub fn set_run_status(
        &mut self,
        project_id: &str,
        status: &str,
        note: Option<&str>,
    ) -> AutopilotResult<AutopilotRunRecord> {
        self.ensure_unlocked()?;
        if !["running", "paused", "failed", "completed"].contains(&status) {
            return Err(AutopilotError::new(
                "invalid_status",
                "Le statut doit être running, paused, failed ou completed.",
            ));
        }
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context(None)?;
        let mut run = self.scoped_run(project_id, &context)?;
        if status == "running" && self.has_blocking_decisions(project_id, &context)? {
            return Err(AutopilotError::new(
                "pending_decisions_blocking",
                "Résolvez les décisions humaines bloquantes avant de reprendre l’autopilote.",
            ));
        }
        let now = now_ms();
        let note = note.unwrap_or_default();
        self.database
            .connection
            .execute(
                "UPDATE autopilot_runs SET status=?1,last_note=?2,updated_at_ms=?3
                 WHERE project_id=?4 AND account_id=?5 AND channel_id=?6",
                params![status, note, now, project_id, context.account_id, context.channel_id],
            )
            .map_err(database_error)?;
        run.status = status.to_owned();
        run.last_note = note.to_owned();
        run.updated_at_ms = now;
        Ok(run)
    }

    pub fn status(&self, project_id: Option<&str>) -> AutopilotResult<AutopilotSummary> {
        let context = self.active_context(None)?;
        let runs = self.list_runs(None, None)?;
        let active_run = match project_id {
            Some(project_id) => self.scoped_run_optional(project_id, &context)?,
            None => runs
                .iter()
                .find(|run| matches!(run.status.as_str(), "running" | "waiting_human"))
                .cloned(),
        };
        let pending_decision_count = self.count_decisions(None, Some("pending"), &context)?;
        Ok(AutopilotSummary {
            account_id: context.account_id,
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            run_count: runs.len(),
            pending_decision_count,
            active_run,
        })
    }

    pub fn list_runs(
        &self,
        channel_id: Option<&str>,
        status: Option<&str>,
    ) -> AutopilotResult<Vec<AutopilotRunRecord>> {
        let context = self.active_context(channel_id)?;
        if let Some(status) = status
            && !AUTOPILOT_RUN_STATUSES.contains(&status)
        {
            return Err(AutopilotError::new("invalid_status", "Statut de run inconnu."));
        }
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {RUN_COLUMNS} FROM autopilot_runs
                 WHERE account_id=?1 AND channel_id=?2 AND (?3 IS NULL OR status=?3)
                 ORDER BY updated_at_ms DESC,run_id"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![context.account_id, context.channel_id, status], run_from_row)
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<AutopilotResult<Vec<_>>>()
    }

    pub fn next_action(
        &self,
        project_id: Option<&str>,
    ) -> AutopilotResult<super::NextActionBrief> {
        store_decisions::next_action(self, project_id)
    }

    pub(crate) fn scoped_run(
        &self,
        project_id: &str,
        context: &AutopilotContext,
    ) -> AutopilotResult<AutopilotRunRecord> {
        self.scoped_run_optional(project_id, context)?.ok_or_else(|| {
            AutopilotError::new("run_not_found", "Aucun autopilote ne correspond à ce projet.")
        })
    }

    pub(crate) fn scoped_run_optional(
        &self,
        project_id: &str,
        context: &AutopilotContext,
    ) -> AutopilotResult<Option<AutopilotRunRecord>> {
        let run = self.run_by_project(project_id)?;
        if let Some(run) = &run {
            ensure_run_scope(run, context)?;
        }
        Ok(run)
    }

    pub(crate) fn run_by_project(
        &self,
        project_id: &str,
    ) -> AutopilotResult<Option<AutopilotRunRecord>> {
        self.database
            .connection
            .query_row(
                &format!("SELECT {RUN_COLUMNS} FROM autopilot_runs WHERE project_id=?1"),
                [project_id],
                run_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    pub(crate) fn has_blocking_decisions(
        &self,
        project_id: &str,
        context: &AutopilotContext,
    ) -> AutopilotResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM autopilot_decisions
                 WHERE project_id=?1 AND account_id=?2 AND channel_id=?3
                   AND status='pending' AND blocking=1)",
                params![project_id, context.account_id, context.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)
    }

    pub(crate) fn count_decisions(
        &self,
        project_id: Option<&str>,
        status: Option<&str>,
        context: &AutopilotContext,
    ) -> AutopilotResult<usize> {
        let count: i64 = self
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM autopilot_decisions
                 WHERE account_id=?1 AND channel_id=?2
                   AND (?3 IS NULL OR project_id=?3) AND (?4 IS NULL OR status=?4)",
                params![context.account_id, context.channel_id, project_id, status],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        usize::try_from(count).map_err(database_error)
    }

    pub fn sync_stage_from_planner(
        &self,
        project_id: &str,
        stage: &str,
        status: Option<&str>,
    ) -> AutopilotResult<()> {
        if !AUTOPILOT_STAGES.contains(&stage) {
            return Err(AutopilotError::new(
                "invalid_stage",
                "L’étape ne fait pas partie du workflow autopilote.",
            ));
        }
        if let Some(status_value) = status
            && !matches!(
                status_value,
                "running" | "waiting_human" | "paused" | "completed" | "failed"
            )
        {
            return Err(AutopilotError::new(
                "invalid_status",
                "Le statut autopilote fourni est invalide.",
            ));
        }
        let context = self.active_context(None)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE autopilot_runs
                 SET current_stage=?1, status=COALESCE(?2, status), updated_at_ms=?3
                 WHERE project_id=?4 AND account_id=?5 AND channel_id=?6",
                params![
                    stage,
                    status,
                    now,
                    project_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        Ok(())
    }
}

pub(crate) fn ensure_run_scope(
    run: &AutopilotRunRecord,
    context: &AutopilotContext,
) -> AutopilotResult<()> {
    if run.account_id != context.account_id || run.channel_id != context.channel_id {
        return Err(AutopilotError::new(
            "project_scope_mismatch",
            "Ce projet appartient à un autre compte ou à une autre niche active.",
        ));
    }
    Ok(())
}

pub(crate) fn valid_project_id(project_id: &str) -> AutopilotResult<&str> {
    let project_id = project_id.trim();
    if project_id.is_empty() || project_id.chars().count() > 128 {
        return Err(AutopilotError::new(
            "invalid_project_id",
            "L’identifiant du projet doit contenir entre 1 et 128 caractères.",
        ));
    }
    Ok(project_id)
}

pub(crate) fn parse_payload<T: for<'de> Deserialize<'de>>(payload: &Value) -> AutopilotResult<T> {
    serde_json::from_value(payload.clone()).map_err(|error| {
        AutopilotError::new("invalid_payload", format!("Requête autopilote invalide : {error}"))
    })
}

pub(crate) fn from_hub(error: crate::workspace_hub::HubError) -> AutopilotError {
    AutopilotError::new(error.code, error.message)
}

pub(crate) fn database_error(error: impl std::fmt::Display) -> AutopilotError {
    AutopilotError::new("database_error", format!("SQLite autopilote : {error}"))
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> AutopilotError {
    AutopilotError::new("serialization_error", format!("JSON autopilote invalide : {error}"))
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub(crate) fn active_summary(
    hub: &WorkspaceHubStore,
) -> AutopilotResult<WorkspaceBootstrapSummary> {
    hub.bootstrap_summary().map_err(from_hub)
}

fn validate_run_request(request: &RunRequest) -> AutopilotResult<()> {
    for (field, value, limit) in [
        ("referenceVideoId", request.reference_video_id.as_deref(), 128),
        ("benchmarkId", request.benchmark_id.as_deref(), 128),
        ("goalSummary", request.goal_summary.as_deref(), 4000),
        ("agentId", request.agent_id.as_deref(), 128),
        ("summary", request.summary.as_deref(), 8000),
    ] {
        validate_optional_text(field, value, limit)?;
    }
    if request.artifacts.len() > 100 {
        return Err(AutopilotError::new(
            "invalid_payload",
            "Une étape ne peut contenir plus de 100 artefacts.",
        ));
    }
    for stage in [request.stage.as_deref(), request.next_stage.as_deref()]
        .into_iter()
        .flatten()
    {
        if !AUTOPILOT_STAGES.contains(&stage) {
            return Err(AutopilotError::new(
                "invalid_stage",
                "L’étape ne fait pas partie du workflow autopilote.",
            ));
        }
    }
    Ok(())
}

fn validate_optional_text(
    field: &str,
    value: Option<&str>,
    limit: usize,
) -> AutopilotResult<()> {
    if value.is_some_and(|value| value.chars().count() > limit) {
        Err(AutopilotError::new(
            "invalid_payload",
            format!("Le champ {field} dépasse {limit} caractères."),
        ))
    } else {
        Ok(())
    }
}

fn run_from_row(row: &Row<'_>) -> rusqlite::Result<AutopilotRunRecord> {
    let checkpoints_json: String = row.get(10)?;
    let stage_checkpoints = serde_json::from_str(&checkpoints_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            10,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    Ok(AutopilotRunRecord {
        run_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        project_id: row.get(3)?,
        reference_video_id: row.get(4)?,
        benchmark_id: row.get(5)?,
        autonomy_mode: row.get(6)?,
        current_stage: row.get(7)?,
        status: row.get(8)?,
        goal_summary: row.get(9)?,
        stage_checkpoints,
        last_agent_id: row.get(11)?,
        last_note: row.get(12)?,
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
    })
}
