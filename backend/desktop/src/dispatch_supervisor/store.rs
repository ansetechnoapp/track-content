//! Persistance SQLite atomique (`TransactionBehavior::Immediate`) de la file unique
//! `dispatch_jobs` et de l'état `dispatch_supervisor_state` dans `track-content.db`.

use super::{
    BootRecoveryReport, DEFAULT_MAX_WIP_PROJECTS, DispatchEnqueueRequest, DispatchJobRecord,
    DispatchSummary, JobStatus, LaneSummary, QueueLane, SupervisorMode, disk_guard,
    has_active_cef_jobs, has_active_ui_jobs, now_ms,
};
use crate::sqlite_pragmas::apply_busy_timeout;
use crate::storage::Database;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde_json::Value;
use std::path::Path;
use uuid::Uuid;

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS dispatch_jobs (
    job_id TEXT PRIMARY KEY,
    idempotency_key TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    queue_lane TEXT NOT NULL,
    account_id TEXT NOT NULL DEFAULT '',
    channel_id TEXT NOT NULL DEFAULT '',
    project_id TEXT NOT NULL DEFAULT '',
    step_key TEXT,
    priority INTEGER NOT NULL DEFAULT 50,
    status TEXT NOT NULL DEFAULT 'queued',
    idempotent_retry INTEGER NOT NULL DEFAULT 0,
    requires_cef INTEGER NOT NULL DEFAULT 0,
    requires_ui_webview INTEGER NOT NULL DEFAULT 0,
    resource_memory_mib INTEGER NOT NULL DEFAULT 512,
    resource_cpu_threads INTEGER NOT NULL DEFAULT 1,
    wait_reason_fr TEXT NOT NULL DEFAULT '',
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    error_code TEXT,
    error_message TEXT,
    attempt INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 3,
    not_before_ms INTEGER NOT NULL DEFAULT 0,
    owner_pid INTEGER,
    created_at_ms INTEGER NOT NULL,
    started_at_ms INTEGER,
    completed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dispatch_jobs_lane_ready
    ON dispatch_jobs(queue_lane, status, not_before_ms ASC, priority DESC, created_at_ms ASC);
CREATE INDEX IF NOT EXISTS idx_dispatch_jobs_project
    ON dispatch_jobs(project_id, status, updated_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_dispatch_jobs_status
    ON dispatch_jobs(status, updated_at_ms DESC);
CREATE TABLE IF NOT EXISTS dispatch_supervisor_state (
    singleton_id INTEGER PRIMARY KEY CHECK (singleton_id = 1),
    mode TEXT NOT NULL DEFAULT 'paused',
    last_boot_recovery_json TEXT,
    updated_at_ms INTEGER NOT NULL
);
";

const JOB_COLUMNS: &str = "job_id,idempotency_key,kind,queue_lane,account_id,channel_id,project_id,\
step_key,priority,status,idempotent_retry,requires_cef,requires_ui_webview,resource_memory_mib,\
resource_cpu_threads,wait_reason_fr,payload_json,result_json,error_code,error_message,attempt,\
max_attempts,not_before_ms,owner_pid,created_at_ms,started_at_ms,completed_at_ms,updated_at_ms";

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;

pub struct DispatchStore {
    database: Database,
}

impl DispatchStore {
    pub fn open() -> Result<Self, String> {
        Self::from_database(Database::open()?)
    }

    pub fn open_at(path: &Path) -> Result<Self, String> {
        Self::from_database(Database::open_at(path)?)
    }

    pub fn from_database(database: Database) -> Result<Self, String> {
        apply_busy_timeout(&database.connection)?;
        database
            .connection
            .execute_batch(SCHEMA_SQL)
            .map_err(|error| format!("Init schéma dispatch_jobs impossible : {error}"))?;
        let now = now_ms();
        database
            .connection
            .execute(
                "INSERT OR IGNORE INTO dispatch_supervisor_state (singleton_id, mode, updated_at_ms)
                 VALUES (1, 'paused', ?1)",
                params![now],
            )
            .map_err(|error| format!("Init dispatch_supervisor_state impossible : {error}"))?;
        Ok(Self { database })
    }

    pub fn get_mode(&self) -> Result<SupervisorMode, String> {
        let raw: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT mode FROM dispatch_supervisor_state WHERE singleton_id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Lecture mode superviseur impossible : {e}"))?;
        match raw {
            Some(value) => SupervisorMode::parse(&value),
            None => Ok(SupervisorMode::Paused),
        }
    }

    pub fn set_mode(&mut self, mode: SupervisorMode) -> Result<SupervisorMode, String> {
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction set_mode impossible : {e}"))?;
        tx.execute(
            "INSERT INTO dispatch_supervisor_state (singleton_id, mode, updated_at_ms)
             VALUES (1, ?1, ?2)
             ON CONFLICT(singleton_id) DO UPDATE SET mode = excluded.mode, updated_at_ms = excluded.updated_at_ms",
            params![mode.as_str(), now_ms()],
        )
        .map_err(|e| format!("Écriture mode superviseur impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit set_mode impossible : {e}"))?;
        Ok(mode)
    }

    pub fn last_boot_recovery(&self) -> Result<Option<BootRecoveryReport>, String> {
        let raw: Option<Option<String>> = self
            .database
            .connection
            .query_row(
                "SELECT last_boot_recovery_json FROM dispatch_supervisor_state WHERE singleton_id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Lecture boot recovery impossible : {e}"))?;
        let Some(Some(json_str)) = raw else {
            return Ok(None);
        };
        if json_str.trim().is_empty() {
            return Ok(None);
        }
        Ok(serde_json::from_str(&json_str).ok())
    }

    /// Insertion strictement idempotente : même `idempotency_key` + même `payload_json` renvoie
    /// le job existant ; même clé avec payload différent renvoie une erreur explicite.
    pub fn enqueue(&mut self, req: &DispatchEnqueueRequest) -> Result<DispatchJobRecord, String> {
        let key = req.idempotency_key.trim();
        let kind = req.kind.trim();
        if key.is_empty() || key.chars().count() > 200 {
            return Err("idempotencyKey doit compter entre 1 et 200 caractères.".to_owned());
        }
        if kind.is_empty() || kind.chars().count() > 100 {
            return Err("kind doit compter entre 1 et 100 caractères.".to_owned());
        }
        let payload_str = serde_json::to_string(&req.payload_json)
            .map_err(|e| format!("Sérialisation payload_json impossible : {e}"))?;
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction enqueue impossible : {e}"))?;

        let existing: Option<(String, String, String)> = tx
            .query_row(
                "SELECT job_id, kind, payload_json FROM dispatch_jobs WHERE idempotency_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|e| format!("Vérification idempotency_key impossible : {e}"))?;

        let job_id = if let Some((existing_id, existing_kind, existing_payload)) = existing {
            if existing_kind != kind || existing_payload != payload_str {
                return Err(format!(
                    "idempotencyKey '{key}' déjà utilisé avec une charge différente."
                ));
            }
            existing_id
        } else {
            let new_id = format!("dj_{}", Uuid::new_v4().simple());
            let max_attempts = req.max_attempts.clamp(1, 6);
            tx.execute(
                "INSERT INTO dispatch_jobs (
                    job_id, idempotency_key, kind, queue_lane, account_id, channel_id, project_id,
                    step_key, priority, status, idempotent_retry, requires_cef, requires_ui_webview,
                    resource_memory_mib, resource_cpu_threads, wait_reason_fr, payload_json,
                    attempt, max_attempts, not_before_ms, created_at_ms, updated_at_ms
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,'queued',?10,?11,?12,?13,?14,'',?15,0,?16,?17,?18,?18)",
                params![
                    new_id,
                    key,
                    kind,
                    req.queue_lane.as_str(),
                    req.account_id.trim(),
                    req.channel_id.trim(),
                    req.project_id.trim(),
                    req.step_key.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    req.priority,
                    i64::from(req.idempotent_retry),
                    i64::from(req.requires_cef),
                    i64::from(req.requires_ui_webview),
                    i64::from(req.resource_memory_mib.clamp(64, 16_384)),
                    i64::from(req.resource_cpu_threads.clamp(1, 16)),
                    payload_str,
                    i64::from(max_attempts),
                    req.not_before_ms.max(0),
                    now,
                ],
            )
            .map_err(|e| format!("Insertion dispatch_jobs impossible : {e}"))?;
            new_id
        };
        tx.commit()
            .map_err(|e| format!("Commit enqueue impossible : {e}"))?;
        self.get_job(&job_id)?
            .ok_or_else(|| "Le job créé est introuvable.".to_owned())
    }

    pub fn get_job(&self, job_id: &str) -> Result<Option<DispatchJobRecord>, String> {
        self.database
            .connection
            .query_row(
                &format!("SELECT {JOB_COLUMNS} FROM dispatch_jobs WHERE job_id = ?1"),
                [job_id.trim()],
                job_from_row,
            )
            .optional()
            .map_err(|e| format!("Lecture dispatch_job impossible : {e}"))
    }

    /// Réclamation atomique (`TransactionBehavior::Immediate`) du prochain job prêt sur `lane`.
    pub fn claim_next_ready(
        &mut self,
        lane: QueueLane,
        owner_pid: u32,
        now: i64,
    ) -> Result<Option<DispatchJobRecord>, String> {
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction claim_next_ready impossible : {e}"))?;

        let running_on_lane: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM dispatch_jobs WHERE queue_lane = ?1 AND status = 'running'",
                [lane.as_str()],
                |row| row.get(0),
            )
            .map_err(|e| format!("Comptage running lane impossible : {e}"))?;
        if (running_on_lane as usize) >= lane.max_concurrency() {
            return Ok(None);
        }

        let candidate_id: Option<String> = tx
            .query_row(
                "SELECT job_id FROM dispatch_jobs
                 WHERE queue_lane = ?1
                   AND status = 'queued'
                   AND not_before_ms <= ?2
                   AND (
                       project_id = ''
                       OR NOT EXISTS (
                           SELECT 1 FROM dispatch_jobs r
                           WHERE r.project_id = dispatch_jobs.project_id
                             AND r.queue_lane = dispatch_jobs.queue_lane
                             AND r.status = 'running'
                       )
                   )
                 ORDER BY priority DESC, created_at_ms ASC, job_id ASC
                 LIMIT 1",
                params![lane.as_str(), now],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Sélection prochain job prêt impossible : {e}"))?;

        let Some(job_id) = candidate_id else {
            return Ok(None);
        };

        tx.execute(
            "UPDATE dispatch_jobs
             SET status = 'running',
                 attempt = attempt + 1,
                 owner_pid = ?2,
                 wait_reason_fr = '',
                 started_at_ms = COALESCE(started_at_ms, ?3),
                 updated_at_ms = ?3
             WHERE job_id = ?1 AND status = 'queued'",
            params![job_id, i64::from(owner_pid), now],
        )
        .map_err(|e| format!("Transition running impossible : {e}"))?;

        let job = tx
            .query_row(
                &format!("SELECT {JOB_COLUMNS} FROM dispatch_jobs WHERE job_id = ?1"),
                [&job_id],
                job_from_row,
            )
            .map_err(|e| format!("Relecture job réclamé impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit claim_next_ready impossible : {e}"))?;
        Ok(Some(job))
    }

    pub fn complete_job(&mut self, job_id: &str, result: Value) -> Result<(), String> {
        let now = now_ms();
        let result_str = serde_json::to_string(&result)
            .map_err(|e| format!("Sérialisation résultat job impossible : {e}"))?;
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction complete_job impossible : {e}"))?;
        tx.execute(
            "UPDATE dispatch_jobs
             SET status = 'completed',
                 result_json = ?2,
                 wait_reason_fr = '',
                 error_code = NULL,
                 error_message = NULL,
                 owner_pid = NULL,
                 completed_at_ms = ?3,
                 updated_at_ms = ?3
             WHERE job_id = ?1",
            params![job_id, result_str, now],
        )
        .map_err(|e| format!("Clôture job impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit complete_job impossible : {e}"))?;
        Ok(())
    }

    pub fn mark_waiting(
        &mut self,
        job_id: &str,
        status: JobStatus,
        wait_reason_fr: &str,
        not_before_ms: i64,
    ) -> Result<(), String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction mark_waiting impossible : {e}"))?;
        tx.execute(
            "UPDATE dispatch_jobs
             SET status = ?2,
                 wait_reason_fr = ?3,
                 not_before_ms = ?4,
                 owner_pid = NULL,
                 updated_at_ms = ?5
             WHERE job_id = ?1",
            params![job_id, status.as_str(), wait_reason_fr, not_before_ms.max(0), now],
        )
        .map_err(|e| format!("Mise en attente job impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit mark_waiting impossible : {e}"))?;
        Ok(())
    }

    pub fn fail_job(
        &mut self,
        job_id: &str,
        error_code: &str,
        error_message: &str,
        retry_after_ms: Option<i64>,
    ) -> Result<JobStatus, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction fail_job impossible : {e}"))?;
        let row: Option<(i64, i64)> = tx
            .query_row(
                "SELECT attempt, max_attempts FROM dispatch_jobs WHERE job_id = ?1",
                [job_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Lecture tentatives job impossible : {e}"))?;
        let Some((attempt, max_attempts)) = row else {
            return Err(format!("Job introuvable : {job_id}"));
        };
        let (next_status, not_before, wait_reason) = if let Some(delay) = retry_after_ms
            && attempt < max_attempts
        {
            (
                JobStatus::Queued,
                now.saturating_add(delay.max(1_000)),
                format!("Nouvel essai planifié ({attempt}/{max_attempts}) : {error_code}"),
            )
        } else {
            (JobStatus::Failed, 0, String::new())
        };
        let completed_at = if next_status.is_terminal() {
            Some(now)
        } else {
            None
        };
        tx.execute(
            "UPDATE dispatch_jobs
             SET status = ?2,
                 error_code = ?3,
                 error_message = ?4,
                 wait_reason_fr = ?5,
                 not_before_ms = ?6,
                 owner_pid = NULL,
                 completed_at_ms = ?7,
                 updated_at_ms = ?8
             WHERE job_id = ?1",
            params![
                job_id,
                next_status.as_str(),
                error_code,
                error_message,
                wait_reason,
                not_before,
                completed_at,
                now,
            ],
        )
        .map_err(|e| format!("Mise en échec job impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit fail_job impossible : {e}"))?;
        Ok(next_status)
    }

    pub fn cancel_job(&mut self, job_id: &str, reason: &str) -> Result<DispatchJobRecord, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction cancel_job impossible : {e}"))?;
        let changed = tx
            .execute(
                "UPDATE dispatch_jobs
                 SET status = 'cancelled',
                     wait_reason_fr = ?2,
                     owner_pid = NULL,
                     completed_at_ms = ?3,
                     updated_at_ms = ?3
                 WHERE job_id = ?1 AND status NOT IN ('completed', 'cancelled')",
                params![job_id.trim(), reason, now],
            )
            .map_err(|e| format!("Annulation job impossible : {e}"))?;
        if changed == 0 {
            return Err("Job introuvable ou déjà terminé.".to_owned());
        }
        tx.commit()
            .map_err(|e| format!("Commit cancel_job impossible : {e}"))?;
        self.get_job(job_id)?
            .ok_or_else(|| "Job annulé introuvable.".to_owned())
    }

    pub fn retry_job(&mut self, job_id: &str) -> Result<DispatchJobRecord, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction retry_job impossible : {e}"))?;
        let changed = tx
            .execute(
                "UPDATE dispatch_jobs
                 SET status = 'queued',
                     attempt = 0,
                     wait_reason_fr = '',
                     error_code = NULL,
                     error_message = NULL,
                     not_before_ms = 0,
                     owner_pid = NULL,
                     completed_at_ms = NULL,
                     updated_at_ms = ?2
                 WHERE job_id = ?1
                   AND status IN ('failed', 'cancelled', 'effect_indeterminate', 'waiting_quota', 'waiting_human', 'waiting_resources', 'waiting_zone_lease', 'waiting_account_unlock')",
                params![job_id.trim(), now],
            )
            .map_err(|e| format!("Relance job impossible : {e}"))?;
        if changed == 0 {
            return Err("Ce job ne peut pas être relancé dans son état actuel.".to_owned());
        }
        tx.commit()
            .map_err(|e| format!("Commit retry_job impossible : {e}"))?;
        self.get_job(job_id)?
            .ok_or_else(|| "Job relancé introuvable.".to_owned())
    }

    /// Réveille les jobs en attente (`waiting_quota`, `waiting_resources`, `waiting_zone_lease`)
    /// dont le `not_before_ms` est échu.
    pub fn promote_due_waiting_jobs(&mut self, now: i64) -> Result<usize, String> {
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction promote_due_waiting_jobs impossible : {e}"))?;
        let changed = tx
            .execute(
                "UPDATE dispatch_jobs
                 SET status = 'queued', wait_reason_fr = '', updated_at_ms = ?1
                 WHERE status IN ('waiting_quota', 'waiting_resources', 'waiting_zone_lease')
                   AND not_before_ms > 0 AND not_before_ms <= ?1",
                params![now],
            )
            .map_err(|e| format!("Promotion jobs différés impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit promote_due_waiting_jobs impossible : {e}"))?;
        Ok(changed)
    }

    /// Passe de récupération crash au démarrage (Option B) :
    /// tout job resté `running` dont le PID est mort est soit remis en `queued` (si idempotent),
    /// soit marqué `effect_indeterminate` (si mutant / publication) pour éviter tout doublon.
    pub fn recover_orphaned_jobs_on_boot(&mut self) -> Result<BootRecoveryReport, String> {
        self.recover_orphaned_jobs_with(crate::process_control::is_pid_alive)
    }

    pub fn recover_orphaned_jobs_with(
        &mut self,
        pid_alive: fn(u32) -> bool,
    ) -> Result<BootRecoveryReport, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction boot recovery impossible : {e}"))?;

        let running_rows: Vec<(String, Option<i64>, i64)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT job_id, owner_pid, idempotent_retry FROM dispatch_jobs WHERE status = 'running'",
                )
                .map_err(|e| format!("Lecture jobs running au boot impossible : {e}"))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| format!("Itération jobs running au boot impossible : {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Collecte jobs running au boot impossible : {e}"))?
        };

        let mut report = BootRecoveryReport {
            checked_at_ms: now,
            ..Default::default()
        };

        for (job_id, owner_pid, idempotent_retry) in running_rows {
            let alive = owner_pid
                .and_then(|p| u32::try_from(p).ok())
                .is_some_and(pid_alive);
            if alive {
                continue;
            }
            if idempotent_retry != 0 {
                tx.execute(
                    "UPDATE dispatch_jobs
                     SET status = 'queued',
                         owner_pid = NULL,
                         wait_reason_fr = 'Reprise automatique après arrêt inattendu (job idempotent).',
                         updated_at_ms = ?2
                     WHERE job_id = ?1",
                    params![job_id, now],
                )
                .map_err(|e| format!("Requeue crash recovery impossible : {e}"))?;
                report.requeued_idempotent += 1;
            } else {
                tx.execute(
                    "UPDATE dispatch_jobs
                     SET status = 'effect_indeterminate',
                         owner_pid = NULL,
                         error_code = 'crash_effect_indeterminate',
                         error_message = 'Le processus s''est arrêté en plein traitement mutant : vérification d''état requise avant relance.',
                         wait_reason_fr = 'Vérification requise après coupure (anti-doublon).',
                         completed_at_ms = ?2,
                         updated_at_ms = ?2
                     WHERE job_id = ?1",
                    params![job_id, now],
                )
                .map_err(|e| format!("Marquage effect_indeterminate impossible : {e}"))?;
                report.marked_indeterminate += 1;
            }
            report.recovered_job_ids.push(job_id);
        }

        if !report.recovered_job_ids.is_empty() {
            let report_json = serde_json::to_string(&report).unwrap_or_default();
            tx.execute(
                "UPDATE dispatch_supervisor_state
                 SET last_boot_recovery_json = ?1, updated_at_ms = ?2
                 WHERE singleton_id = 1",
                params![report_json, now],
            )
            .map_err(|e| format!("Sauvegarde boot recovery impossible : {e}"))?;
        }

        tx.commit()
            .map_err(|e| format!("Commit boot recovery impossible : {e}"))?;
        Ok(report)
    }

    /// Retourne le prochain timestamp `not_before_ms` futur pour endormir le `Condvar` exactement.
    pub fn next_delayed_wakeup_ms(&self, now: i64) -> Result<Option<i64>, String> {
        self.database
            .connection
            .query_row(
                "SELECT MIN(not_before_ms) FROM dispatch_jobs
                 WHERE status IN ('queued', 'waiting_quota', 'waiting_resources', 'waiting_zone_lease')
                   AND not_before_ms > ?1",
                params![now],
                |row| row.get::<_, Option<i64>>(0),
            )
            .map_err(|e| format!("Lecture prochain réveil différé impossible : {e}"))
    }

    pub fn has_ready_jobs(&self, now: i64) -> Result<bool, String> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM dispatch_jobs
                    WHERE status = 'queued' AND not_before_ms <= ?1
                 )",
                params![now],
                |row| row.get(0),
            )
            .map_err(|e| format!("Vérification jobs prêts impossible : {e}"))
    }

    pub fn list_jobs(
        &self,
        project_id: Option<&str>,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DispatchJobRecord>, String> {
        let clamped = limit.clamp(1, 200) as i64;
        let pid = project_id.map(str::trim).filter(|s| !s.is_empty());
        let st = status.map(str::trim).filter(|s| !s.is_empty());
        let mut stmt = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {JOB_COLUMNS} FROM dispatch_jobs
                 WHERE (?1 IS NULL OR project_id = ?1)
                   AND (?2 IS NULL OR status = ?2)
                 ORDER BY
                   CASE status
                     WHEN 'running' THEN 0
                     WHEN 'effect_indeterminate' THEN 1
                     WHEN 'waiting_human' THEN 2
                     WHEN 'queued' THEN 3
                     WHEN 'waiting_quota' THEN 4
                     WHEN 'waiting_zone_lease' THEN 5
                     WHEN 'waiting_resources' THEN 6
                     ELSE 7
                   END ASC,
                   priority DESC,
                   updated_at_ms DESC
                 LIMIT ?3"
            ))
            .map_err(|e| format!("Préparation list_jobs impossible : {e}"))?;
        let rows = stmt
            .query_map(params![pid, st, clamped], job_from_row)
            .map_err(|e| format!("Exécution list_jobs impossible : {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Lecture list_jobs impossible : {e}"))
    }

    pub fn summary(&self, grace_remaining_ms: u64) -> Result<DispatchSummary, String> {
        let now = now_ms();
        let mode = self.get_mode()?;
        let last_boot_recovery = self.last_boot_recovery()?;
        let conn = &self.database.connection;

        let count_status = |st: &str| -> usize {
            conn.query_row(
                "SELECT COUNT(*) FROM dispatch_jobs WHERE status = ?1",
                [st],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize
        };

        let running_count = count_status("running");
        let queued_count = count_status("queued");
        let waiting_human_count = count_status("waiting_human");
        let waiting_quota_count = count_status("waiting_quota");
        let waiting_other = count_status("waiting_resources")
            + count_status("waiting_zone_lease")
            + count_status("waiting_account_unlock");
        let waiting_count = waiting_human_count + waiting_quota_count + waiting_other;
        let indeterminate_count = count_status("effect_indeterminate");
        let completed_today_count = conn
            .query_row(
                "SELECT COUNT(*) FROM dispatch_jobs WHERE status = 'completed' AND completed_at_ms >= ?1",
                params![now.saturating_sub(DAY_MS)],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        let active_wip_projects = conn
            .query_row(
                "SELECT COUNT(DISTINCT project_id) FROM dispatch_jobs
                 WHERE project_id <> ''
                   AND status IN ('queued', 'running', 'waiting_resources', 'waiting_zone_lease', 'waiting_quota')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        let mut lanes = Vec::with_capacity(QueueLane::ALL.len());
        for lane in QueueLane::ALL {
            let lane_str = lane.as_str();
            let lane_running = conn
                .query_row(
                    "SELECT COUNT(*) FROM dispatch_jobs WHERE queue_lane = ?1 AND status = 'running'",
                    [lane_str],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or(0)
                .max(0) as usize;
            let lane_queued = conn
                .query_row(
                    "SELECT COUNT(*) FROM dispatch_jobs WHERE queue_lane = ?1 AND status = 'queued'",
                    [lane_str],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or(0)
                .max(0) as usize;
            let lane_waiting = conn
                .query_row(
                    "SELECT COUNT(*) FROM dispatch_jobs
                     WHERE queue_lane = ?1
                       AND status IN ('waiting_resources','waiting_zone_lease','waiting_human','waiting_quota','waiting_account_unlock')",
                    [lane_str],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or(0)
                .max(0) as usize;
            lanes.push(LaneSummary {
                lane,
                label_fr: lane.label_fr().to_owned(),
                running: lane_running,
                queued: lane_queued,
                waiting: lane_waiting,
                capacity: lane.max_concurrency(),
            });
        }

        Ok(DispatchSummary {
            mode,
            grace_active: grace_remaining_ms > 0,
            grace_remaining_ms,
            running_count,
            queued_count,
            waiting_count,
            waiting_human_count,
            waiting_quota_count,
            indeterminate_count,
            completed_today_count,
            active_wip_projects,
            max_wip_projects: DEFAULT_MAX_WIP_PROJECTS,
            has_active_cef_jobs: has_active_cef_jobs(),
            has_active_ui_jobs: has_active_ui_jobs(),
            lanes,
            disk_guard: disk_guard::check_default_disk_guard(),
            last_boot_recovery,
            updated_at_ms: now,
        })
    }

    /// Purge les jobs terminaux anciens (appelable par `storage::maintenance`).
    pub fn prune_terminal_jobs(&mut self, retention_days: u64, keep_recent: usize) -> Result<usize, String> {
        let cutoff = now_ms().saturating_sub((retention_days.max(1) as i64).saturating_mul(DAY_MS));
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction prune_terminal_jobs impossible : {e}"))?;
        let deleted = tx
            .execute(
                "DELETE FROM dispatch_jobs
                 WHERE status IN ('completed', 'failed', 'cancelled')
                   AND updated_at_ms < ?1
                   AND job_id NOT IN (
                       SELECT job_id FROM dispatch_jobs
                       WHERE status IN ('completed', 'failed', 'cancelled')
                       ORDER BY updated_at_ms DESC
                       LIMIT ?2
                   )",
                params![cutoff, keep_recent.max(50) as i64],
            )
            .map_err(|e| format!("Purge dispatch_jobs impossible : {e}"))?;
        tx.commit()
            .map_err(|e| format!("Commit prune_terminal_jobs impossible : {e}"))?;
        Ok(deleted)
    }

    pub fn connection(&self) -> &Connection {
        &self.database.connection
    }
}

fn job_from_row(row: &Row<'_>) -> rusqlite::Result<DispatchJobRecord> {
    let lane_raw: String = row.get(3)?;
    let status_raw: String = row.get(9)?;
    let payload_raw: String = row.get(16)?;
    let result_raw: Option<String> = row.get(17)?;
    let owner_pid: Option<i64> = row.get(23)?;
    Ok(DispatchJobRecord {
        job_id: row.get(0)?,
        idempotency_key: row.get(1)?,
        kind: row.get(2)?,
        queue_lane: QueueLane::parse(&lane_raw).unwrap_or(QueueLane::BackgroundIndex),
        account_id: row.get(4)?,
        channel_id: row.get(5)?,
        project_id: row.get(6)?,
        step_key: row.get(7)?,
        priority: row.get(8)?,
        status: JobStatus::parse(&status_raw),
        idempotent_retry: row.get::<_, i64>(10)? != 0,
        requires_cef: row.get::<_, i64>(11)? != 0,
        requires_ui_webview: row.get::<_, i64>(12)? != 0,
        resource_memory_mib: row.get::<_, i64>(13)?.max(64) as u32,
        resource_cpu_threads: row.get::<_, i64>(14)?.max(1) as u32,
        wait_reason_fr: row.get(15)?,
        payload_json: serde_json::from_str(&payload_raw).unwrap_or(Value::Null),
        result_json: result_raw.and_then(|s| serde_json::from_str(&s).ok()),
        error_code: row.get(18)?,
        error_message: row.get(19)?,
        attempt: row.get::<_, i64>(20)?.max(0) as u32,
        max_attempts: row.get::<_, i64>(21)?.max(1) as u32,
        not_before_ms: row.get(22)?,
        owner_pid: owner_pid.and_then(|v| u32::try_from(v).ok()),
        created_at_ms: row.get(24)?,
        started_at_ms: row.get(25)?,
        completed_at_ms: row.get(26)?,
        updated_at_ms: row.get(27)?,
    })
}
