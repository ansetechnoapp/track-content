use crate::domain::{AgentOutputContract, ExecutorKind, RunPlan, RunSummary};
use rusqlite::{Connection, TransactionBehavior, params};
use std::fs;
use std::path::PathBuf;

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA est absent; cette version cible Windows.".to_owned())?;
        let data_dir = local_app_data.join("TrackContent").join("NativePrototype");
        fs::create_dir_all(&data_dir)
            .map_err(|error| format!("Impossible de créer le dossier de données du prototype : {error}"))?;

        let database_path = data_dir.join("track-content.db");
        let connection = Connection::open(&database_path)
            .map_err(|error| format!("Impossible d’ouvrir la base locale : {error}"))?;
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|error| format!("Impossible d’activer le journal SQLite : {error}"))?;
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 CREATE TABLE IF NOT EXISTS runs (
                   run_id TEXT PRIMARY KEY,
                   project_title TEXT NOT NULL,
                   recipe_id TEXT NOT NULL,
                   recipe_version INTEGER NOT NULL,
                   status TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   worker_pid INTEGER,
                   plan_json TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS tasks (
                   run_id TEXT NOT NULL REFERENCES runs(run_id) ON DELETE CASCADE,
                   task_id TEXT NOT NULL,
                   sequence INTEGER NOT NULL,
                   status TEXT NOT NULL,
                   task_json TEXT NOT NULL,
                   PRIMARY KEY (run_id, task_id)
                 );",
            )
            .map_err(|error| format!("Impossible de préparer la base locale : {error}"))?;
        ensure_worker_pid_column(&connection)?;

        Ok(Self { connection })
    }

    pub fn save_plan(&mut self, plan: &RunPlan) -> Result<(), String> {
        let plan_json = serde_json::to_string_pretty(plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let transaction = self.connection.transaction()
            .map_err(|error| format!("Impossible de démarrer la transaction SQLite : {error}"))?;

        transaction.execute(
            "INSERT INTO runs (run_id, project_title, recipe_id, recipe_version, status, created_at_ms, worker_pid, plan_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![plan.run_id, plan.project_title, plan.recipe_id, plan.recipe_version, plan.status, plan.created_at_ms, plan.worker_pid.map(i64::from), plan_json],
        ).map_err(|error| format!("Impossible d’enregistrer le plan : {error}"))?;
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task)
                .map_err(|error| format!("Impossible de sérialiser la tâche {} : {error}", task.id))?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible d’enregistrer la tâche {} : {error}", task.id))?;
        }
        transaction.commit().map_err(|error| format!("Impossible de valider le plan enregistré : {error}"))
    }

    /// Atomically claim a run so the desktop app and agent CLI cannot execute it twice.
    pub fn claim_run(&mut self, run_id: &str, worker_pid: u32) -> Result<RunPlan, String> {
        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver l’exécution : {error}"))?;
        let (current_status, current_plan_json): (String, String) = transaction.query_row(
            "SELECT status, plan_json FROM runs WHERE run_id = ?1",
            [run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if current_status == "running_checks" {
            return Err(format!("Le plan {run_id} est déjà en cours d’exécution."));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        plan.status = "running_checks".to_owned();
        plan.worker_pid = Some(worker_pid);
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = ?3, plan_json = ?4 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan.worker_pid.map(i64::from), plan_json],
        ).map_err(|error| format!("Impossible de réserver l’exécution : {error}"))?;
        if changed != 1 {
            return Err(format!("Le plan {run_id} est déjà en cours d’exécution."));
        }
        transaction.commit().map_err(|error| format!("Impossible de confirmer la réservation : {error}"))
            .map(|()| plan)
    }

    pub fn save_progress(&mut self, plan: &RunPlan) -> Result<(), String> {
        let plan_json = serde_json::to_string_pretty(plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let transaction = self.connection.transaction()
            .map_err(|error| format!("Impossible de démarrer la transaction SQLite : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = ?3, plan_json = ?4 WHERE run_id = ?1",
            params![plan.run_id, plan.status, plan.worker_pid.map(i64::from), plan_json],
        ).map_err(|error| format!("Impossible de mettre à jour le plan : {error}"))?;
        if changed != 1 { return Err(format!("Le plan {} n’existe plus dans SQLite.", plan.run_id)); }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task)
                .map_err(|error| format!("Impossible de sérialiser la tâche {} : {error}", task.id))?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id, task_id) DO UPDATE SET sequence = excluded.sequence, status = excluded.status, task_json = excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible de mettre à jour la tâche {} : {error}", task.id))?;
        }
        transaction.commit().map_err(|error| format!("Impossible de valider la progression : {error}"))
    }

    /// Atomically accept one validated agent result and refresh dependency states.
    pub fn submit_agent_result(
        &mut self,
        run_id: &str,
        task_id: &str,
        contract: AgentOutputContract,
        result_json: &str,
    ) -> Result<RunPlan, String> {
        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver l’enregistrement du résultat : {error}"))?;
        let (run_status, current_plan_json): (String, String) = transaction.query_row(
            "SELECT status, plan_json FROM runs WHERE run_id = ?1",
            [run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if run_status == "running_checks" {
            return Err(format!("Le plan {run_id} exécute encore ses contrôles locaux."));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        if plan.run_id != run_id {
            return Err("L’identifiant interne du plan ne correspond pas à la demande.".to_owned());
        }
        let index = plan.tasks.iter().position(|task| task.id == task_id)
            .ok_or_else(|| format!("Tâche inconnue dans le plan : {task_id}."))?;
        if plan.tasks[index].executor != ExecutorKind::AgentPlan {
            return Err(format!("La tâche {task_id} n’est pas une tâche agent."));
        }
        if plan.tasks[index].output_contract != Some(contract) {
            return Err(format!("Le contrat de sortie ne correspond pas à la tâche {task_id}."));
        }
        if matches!(plan.tasks[index].status.as_str(), "completed" | "failed" | "blocked_dependency") {
            return Err(format!("La tâche {task_id} est terminée ou bloquée; le résultat ne peut pas être accepté."));
        }
        let unmet: Vec<String> = plan.tasks[index].depends_on.iter().filter(|dependency| {
            !plan.tasks.iter().any(|task| task.id == **dependency && task.status == "completed")
        }).cloned().collect();
        if !unmet.is_empty() {
            return Err(format!("La tâche {task_id} attend encore ses dépendances : {}.", unmet.join(", ")));
        }

        plan.tasks[index].status = "completed".to_owned();
        plan.tasks[index].result = Some(result_json.to_owned());
        plan.tasks[index].error = None;
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        plan.tasks[index].finished_at_ms = Some(now_ms);
        plan.tasks[index].duration_ms = None;

        refresh_agent_dependency_states(&mut plan);
        plan.worker_pid = None;
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan mis à jour : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = NULL, plan_json = ?3 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan_json],
        ).map_err(|error| format!("Impossible de mettre à jour le plan après le résultat : {error}"))?;
        if changed != 1 {
            return Err(format!("Le plan {run_id} est en cours d’exécution ou n’existe plus."));
        }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task)
                .map_err(|error| format!("Impossible de sérialiser la tâche {} : {error}", task.id))?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id,task_id) DO UPDATE SET sequence=excluded.sequence,status=excluded.status,task_json=excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible d’enregistrer la tâche {} : {error}", task.id))?;
        }
        transaction.commit().map_err(|error| format!("Impossible de valider le résultat agent : {error}"))?;
        Ok(plan)
    }

    /// Persist one explicit human decision for a review task after all of its dependencies complete.
    pub fn decide_human_review(
        &mut self,
        run_id: &str,
        task_id: &str,
        approved: bool,
        note: &str,
    ) -> Result<RunPlan, String> {
        let note = note.trim();
        if note.len() > 4_000 {
            return Err("La note de revue dépasse la limite de 4 000 caractères.".to_owned());
        }
        if !approved && note.is_empty() {
            return Err("Ajoute une note courte pour expliquer le refus du plan.".to_owned());
        }

        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver la décision de revue : {error}"))?;
        let (run_status, current_plan_json): (String, String) = transaction.query_row(
            "SELECT status, plan_json FROM runs WHERE run_id = ?1",
            [run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if run_status == "running_checks" {
            return Err(format!("Le plan {run_id} exécute encore ses contrôles locaux."));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        if plan.run_id != run_id {
            return Err("L’identifiant interne du plan ne correspond pas à la demande.".to_owned());
        }
        let index = plan.tasks.iter().position(|task| task.id == task_id)
            .ok_or_else(|| format!("Tâche inconnue dans le plan : {task_id}."))?;
        if plan.tasks[index].executor != ExecutorKind::HumanReview {
            return Err(format!("La tâche {task_id} n’est pas une tâche de revue humaine."));
        }
        if plan.tasks[index].status != "awaiting_review" {
            return Err(format!("La tâche {task_id} n’est pas prête pour une décision de revue."));
        }
        let unmet: Vec<String> = plan.tasks[index].depends_on.iter().filter(|dependency| {
            !plan.tasks.iter().any(|task| task.id == **dependency && task.status == "completed")
        }).cloned().collect();
        if !unmet.is_empty() {
            return Err(format!("La revue {task_id} attend encore ses dépendances : {}.", unmet.join(", ")));
        }

        plan.tasks[index].status = if approved { "completed" } else { "rejected" }.to_owned();
        plan.tasks[index].result = Some(serde_json::to_string_pretty(&serde_json::json!({
            "decision": if approved { "approved" } else { "rejected" },
            "note": note,
        })).map_err(|error| format!("Impossible de sérialiser la décision de revue : {error}"))?);
        plan.tasks[index].error = None;
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        plan.tasks[index].finished_at_ms = Some(now_ms);
        refresh_agent_dependency_states(&mut plan);
        plan.worker_pid = None;
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan mis à jour : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = NULL, plan_json = ?3 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan_json],
        ).map_err(|error| format!("Impossible d’enregistrer la décision de revue : {error}"))?;
        if changed != 1 {
            return Err(format!("Le plan {run_id} est en cours d’exécution ou n’existe plus."));
        }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task)
                .map_err(|error| format!("Impossible de sérialiser la tâche {} : {error}", task.id))?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id,task_id) DO UPDATE SET sequence=excluded.sequence,status=excluded.status,task_json=excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible de mettre à jour la tâche {} : {error}", task.id))?;
        }
        transaction.commit().map_err(|error| format!("Impossible de confirmer la décision de revue : {error}"))?;
        Ok(plan)
    }

    pub fn load_plan(&self, run_id: &str) -> Result<RunPlan, String> {
        let plan_json: String = self.connection.query_row(
            "SELECT plan_json FROM runs WHERE run_id = ?1", [run_id], |row| row.get(0),
        ).map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        serde_json::from_str(&plan_json).map_err(|error| format!("Le plan enregistré est illisible : {error}"))
    }

    pub fn recover_interrupted(&mut self) -> Result<usize, String> {
        let running: Vec<(String, String, Option<i64>)> = {
            let mut statement = self.connection.prepare("SELECT run_id, plan_json, worker_pid FROM runs WHERE status = 'running_checks'")
                .map_err(|error| format!("Impossible de rechercher les opérations interrompues : {error}"))?;
            let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .map_err(|error| format!("Impossible de lire les opérations interrompues : {error}"))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| format!("Une opération interrompue est illisible : {error}"))?
        };
        let mut recovered = 0;
        for (run_id, plan_json, worker_pid) in running {
            if let Some(pid) = worker_pid {
                let pid = u32::try_from(pid)
                    .map_err(|_| format!("Le PID enregistré pour {run_id} est invalide."))?;
                if process_is_running(pid)? { continue; }
            }
            let mut plan: RunPlan = serde_json::from_str(&plan_json)
                .map_err(|error| format!("Le plan interrompu {run_id} est illisible : {error}"))?;
            for task in &mut plan.tasks {
                if task.status == "running" { task.status = "interrupted".to_owned(); }
            }
            plan.status = "interrupted".to_owned();
            plan.worker_pid = None;
            self.save_progress(&plan)?;
            recovered += 1;
        }
        Ok(recovered)
    }

    pub fn recent_runs(&self) -> Result<Vec<RunSummary>, String> {
        let mut statement = self.connection.prepare(
            "SELECT run_id, project_title, recipe_id, recipe_version, status FROM runs ORDER BY created_at_ms DESC LIMIT 50",
        ).map_err(|error| format!("Impossible de lire l’historique : {error}"))?;
        let rows = statement.query_map([], |row| Ok(RunSummary {
            run_id: row.get(0)?, project_title: row.get(1)?, recipe_id: row.get(2)?,
            recipe_version: row.get(3)?, status: row.get(4)?,
        })).map_err(|error| format!("Impossible de parcourir l’historique : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une entrée de l’historique est illisible : {error}"))
    }
}

fn refresh_agent_dependency_states(plan: &mut RunPlan) {
    for index in 0..plan.tasks.len() {
        if matches!(plan.tasks[index].status.as_str(), "completed" | "failed" | "running" | "rejected") {
            continue;
        }
        let dependency_failed = plan.tasks[index].depends_on.iter().any(|dependency| {
            plan.tasks.iter().find(|task| task.id == *dependency)
                .is_some_and(|task| matches!(task.status.as_str(), "failed" | "blocked_dependency" | "rejected"))
        });
        let dependencies_ready = plan.tasks[index].depends_on.iter().all(|dependency| {
            plan.tasks.iter().find(|task| task.id == *dependency)
                .is_some_and(|task| task.status == "completed")
        });
        plan.tasks[index].status = if dependency_failed {
            "blocked_dependency".to_owned()
        } else if !dependencies_ready {
            "waiting_dependencies".to_owned()
        } else {
            match plan.tasks[index].executor {
                ExecutorKind::AgentPlan => "awaiting_agent".to_owned(),
                ExecutorKind::HumanReview => "awaiting_review".to_owned(),
                ExecutorKind::ReadOnlyTool if plan.tasks[index].local_operation.is_none() => "unsupported_local_task".to_owned(),
                ExecutorKind::ReadOnlyTool => plan.tasks[index].status.clone(),
            }
        };
    }
    plan.status = if plan.tasks.iter().any(|task| task.executor == ExecutorKind::HumanReview && task.status == "rejected") {
        "review_rejected".to_owned()
    } else if plan.tasks.iter().any(|task| task.status == "failed" || task.status == "blocked_dependency") {
        "checks_failed".to_owned()
    } else if plan.tasks.iter().any(|task| task.executor == ExecutorKind::AgentPlan && task.status != "completed") {
        "awaiting_agent".to_owned()
    } else if plan.tasks.iter().any(|task| task.executor == ExecutorKind::HumanReview && task.status != "completed") {
        "awaiting_review".to_owned()
    } else if plan.tasks.iter().all(|task| task.status == "completed") {
        if plan.tasks.iter().any(|task| task.executor == ExecutorKind::HumanReview) {
            "plan_approved".to_owned()
        } else {
            "completed".to_owned()
        }
    } else if plan.tasks.iter().any(|task| task.local_operation.is_some() && task.status != "completed") {
        "checks_completed".to_owned()
    } else {
        "plan_ready".to_owned()
    };
}

fn ensure_worker_pid_column(connection: &Connection) -> Result<(), String> {
    let has_worker_pid = {
        let mut statement = connection.prepare("PRAGMA table_info(runs)")
            .map_err(|error| format!("Impossible de vérifier le schéma local : {error}"))?;
        let columns = statement.query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| format!("Impossible de lire le schéma local : {error}"))?;
        let mut found = false;
        for column in columns {
            if column.map_err(|error| format!("Nom de colonne SQLite invalide : {error}"))? == "worker_pid" {
                found = true;
                break;
            }
        }
        found
    };
    if has_worker_pid { return Ok(()); }
    connection.execute("ALTER TABLE runs ADD COLUMN worker_pid INTEGER", [])
        .map_err(|error| format!("Impossible de mettre à jour le schéma local : {error}"))?;
    Ok(())
}

fn process_is_running(pid: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        let filter = format!("PID eq {pid}");
        let output = Command::new("tasklist")
            .args(["/FI", filter.as_str(), "/FO", "CSV", "/NH"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| format!("Impossible de vérifier le processus {pid} : {error}"))?;
        if !output.status.success() {
            return Err(format!("Windows n’a pas pu vérifier le processus {pid}."));
        }
        let listing = String::from_utf8_lossy(&output.stdout);
        return Ok(listing.lines().any(|line| {
            line.split(',')
                .nth(1)
                .and_then(|value| value.trim().trim_matches('"').parse::<u32>().ok())
                == Some(pid)
        }));
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err("La reprise d’un worker ne peut être vérifiée que sur Windows.".to_owned())
    }
}
