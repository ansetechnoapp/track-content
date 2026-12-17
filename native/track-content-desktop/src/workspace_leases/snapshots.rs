//! Checkpoints de rollback par lot agent (`lease_rollback_checkpoints`).
//!
//! La table vit dans `workspace_leases.db` : aucune écriture dans `storage.rs`.
//! Un lot agent partage un `lease_id`; toutes ses mutations sous la même
//! composition conservent donc un seul instantané « avant » d'origine.

use super::store::{DB_FILE, WorkspaceLeaseStore};
use super::{
    HUMAN_UI_OWNER_ID, LeaseError, LeaseMode, LeaseOwnerKind, LeaseResult, LeaseScopeKind,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_CHECKPOINTS_PER_PROJECT: usize = 20;
const MAX_LIST_LIMIT: usize = 50;
const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS lease_rollback_checkpoints (
    checkpoint_id TEXT PRIMARY KEY,
    lease_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    composition_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    owner_label TEXT NOT NULL,
    task_summary TEXT NOT NULL,
    before_revision INTEGER NOT NULL,
    after_revision INTEGER NOT NULL,
    before_payload_json TEXT NOT NULL,
    rolled_back INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_lease_checkpoints_project
    ON lease_rollback_checkpoints(account_id, project_id, created_at_ms DESC);";

/// Résumé exposé à l'UI et à la CLI : le payload n'est jamais renvoyé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaseRollbackCheckpointSummary {
    pub checkpoint_id: String,
    pub lease_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub owner_id: String,
    pub owner_label: String,
    pub task_summary: String,
    pub before_revision: u64,
    pub after_revision: u64,
    pub rolled_back: bool,
    pub created_at_ms: i64,
}

fn resolve_db_path(db_path: Option<&Path>) -> LeaseResult<PathBuf> {
    match db_path {
        Some(path) => Ok(path.to_path_buf()),
        None => crate::desktop_data::root()
            .map(|root| root.join(DB_FILE))
            .map_err(LeaseError::store_error),
    }
}

fn open_connection(db_path: Option<&Path>) -> LeaseResult<Connection> {
    let path = resolve_db_path(db_path)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let connection = Connection::open(&path).map_err(LeaseError::store_error)?;
    connection
        .busy_timeout(std::time::Duration::from_millis(2_000))
        .map_err(LeaseError::store_error)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(LeaseError::store_error)?;
    Ok(connection)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn positive_revision(value: i64) -> u64 {
    u64::try_from(value).unwrap_or_default()
}

/// Enregistre un checkpoint « avant mutation », une seule fois par lot.
///
/// Retourne l'identifiant du checkpoint conservé, ou `""` si la composition
/// dépasse la limite de 16 Mio (l'édition n'est alors pas bloquée).
pub fn record_composition_checkpoint(
    db_path: Option<&Path>,
    lease_id: &str,
    account_id: &str,
    project_id: &str,
    composition: &crate::editing_studio::Composition,
    owner_id: &str,
    owner_label: &str,
    task_summary: &str,
) -> LeaseResult<String> {
    let lease_id = lease_id.trim();
    if lease_id.is_empty() {
        return Err(LeaseError::invalid_input("leaseId est requis."));
    }
    let connection = open_connection(db_path)?;
    let existing: Option<String> = connection
        .query_row(
            "SELECT checkpoint_id FROM lease_rollback_checkpoints
             WHERE lease_id=?1 AND composition_id=?2 AND rolled_back=0
             LIMIT 1",
            params![lease_id, composition.composition_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(LeaseError::store_error)?;
    if let Some(checkpoint_id) = existing {
        return Ok(checkpoint_id);
    }

    let payload = serde_json::to_string(composition).map_err(LeaseError::store_error)?;
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Ok(String::new());
    }
    let checkpoint_id = format!("cp_{}", Uuid::new_v4().simple());
    connection
        .execute(
            "INSERT INTO lease_rollback_checkpoints (checkpoint_id, lease_id, account_id, \
             project_id, composition_id, owner_id, owner_label, task_summary, before_revision, \
             after_revision, before_payload_json, rolled_back, created_at_ms) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,0,?12)",
            params![
                checkpoint_id,
                lease_id,
                account_id,
                project_id,
                composition.composition_id,
                owner_id,
                owner_label,
                task_summary,
                i64::try_from(composition.revision).unwrap_or(i64::MAX),
                i64::try_from(composition.revision).unwrap_or(i64::MAX),
                payload,
                now_ms(),
            ],
        )
        .map_err(LeaseError::store_error)?;
    prune_checkpoints(&connection, account_id, project_id)?;
    Ok(checkpoint_id)
}

fn prune_checkpoints(
    connection: &Connection,
    account_id: &str,
    project_id: &str,
) -> LeaseResult<()> {
    connection
        .execute(
            "DELETE FROM lease_rollback_checkpoints
             WHERE account_id=?1 AND project_id=?2 AND checkpoint_id NOT IN (
                 SELECT checkpoint_id FROM lease_rollback_checkpoints
                 WHERE account_id=?1 AND project_id=?2
                 ORDER BY created_at_ms DESC, checkpoint_id DESC
                 LIMIT ?3
             )",
            params![
                account_id,
                project_id,
                i64::try_from(MAX_CHECKPOINTS_PER_PROJECT).unwrap_or(20)
            ],
        )
        .map_err(LeaseError::store_error)?;
    Ok(())
}

/// Fige la révision atteinte après un enregistrement réussi.
pub fn finalize_checkpoint_after_revision(
    db_path: Option<&Path>,
    lease_id: &str,
    composition_id: &str,
    after_revision: u64,
) -> LeaseResult<()> {
    let connection = open_connection(db_path)?;
    connection
        .execute(
            "UPDATE lease_rollback_checkpoints SET after_revision=?3
             WHERE lease_id=?1 AND composition_id=?2 AND rolled_back=0",
            params![
                lease_id.trim(),
                composition_id,
                i64::try_from(after_revision).unwrap_or(i64::MAX)
            ],
        )
        .map_err(LeaseError::store_error)?;
    Ok(())
}

/// Liste les derniers lots du projet ; les lots déjà annulés viennent en fin.
pub fn list_checkpoints(
    db_path: Option<&Path>,
    account_id: &str,
    project_id: Option<&str>,
    limit: usize,
) -> LeaseResult<Vec<LeaseRollbackCheckpointSummary>> {
    let limit = limit.clamp(1, MAX_LIST_LIMIT);
    let connection = open_connection(db_path)?;
    let project = project_id.map(str::trim).filter(|value| !value.is_empty());
    let mut statement = connection
        .prepare(
            "SELECT checkpoint_id, lease_id, project_id, composition_id, owner_id, owner_label, \
             task_summary, before_revision, after_revision, rolled_back, created_at_ms \
             FROM lease_rollback_checkpoints
             WHERE account_id=?1 AND (?2 IS NULL OR project_id=?2)
             ORDER BY rolled_back ASC, created_at_ms DESC, checkpoint_id DESC
             LIMIT ?3",
        )
        .map_err(LeaseError::store_error)?;
    let rows = statement
        .query_map(
            params![
                account_id,
                project,
                i64::try_from(limit).unwrap_or(20)
            ],
            |row| {
                Ok(LeaseRollbackCheckpointSummary {
                    checkpoint_id: row.get(0)?,
                    lease_id: row.get(1)?,
                    project_id: row.get(2)?,
                    composition_id: row.get(3)?,
                    owner_id: row.get(4)?,
                    owner_label: row.get(5)?,
                    task_summary: row.get(6)?,
                    before_revision: positive_revision(row.get(7)?),
                    after_revision: positive_revision(row.get(8)?),
                    rolled_back: row.get::<_, i64>(9)? != 0,
                    created_at_ms: row.get(10)?,
                })
            },
        )
        .map_err(LeaseError::store_error)?;
    rows.map(|row| row.map_err(LeaseError::store_error))
        .collect()
}

struct StoredCheckpoint {
    project_id: String,
    composition_id: String,
    before_payload_json: String,
    before_revision: u64,
    rolled_back: bool,
}

fn load_checkpoint(
    connection: &Connection,
    account_id: &str,
    checkpoint_id: &str,
) -> LeaseResult<StoredCheckpoint> {
    connection
        .query_row(
            "SELECT project_id, composition_id, before_payload_json, before_revision, rolled_back \
             FROM lease_rollback_checkpoints WHERE checkpoint_id=?1 AND account_id=?2",
            params![checkpoint_id, account_id],
            |row| {
                Ok(StoredCheckpoint {
                    project_id: row.get(0)?,
                    composition_id: row.get(1)?,
                    before_payload_json: row.get(2)?,
                    before_revision: positive_revision(row.get(3)?),
                    rolled_back: row.get::<_, i64>(4)? != 0,
                })
            },
        )
        .optional()
        .map_err(LeaseError::store_error)?
        .ok_or_else(|| LeaseError::not_found(checkpoint_id))
}

fn ensure_timeline_free(
    db_path: Option<&Path>,
    account_id: &str,
    project_id: &str,
    composition_id: &str,
) -> LeaseResult<()> {
    let path = resolve_db_path(db_path)?;
    if !path.is_file() {
        return Ok(());
    }
    let mut store = WorkspaceLeaseStore::open_at_path(&path)?;
    let check = store.check_access(
        account_id,
        project_id,
        LeaseScopeKind::TimelineAll,
        composition_id,
        LeaseMode::Exclusive,
        Some(HUMAN_UI_OWNER_ID),
    )?;
    match check.blocking_lease {
        Some(holder) if holder.owner_kind != LeaseOwnerKind::HumanUi => Err(LeaseError::locked(
            holder,
            check.retry_after_ms,
        )),
        _ => Ok(()),
    }
}

fn rollback_in(
    db_path: Option<&Path>,
    account_id: &str,
    checkpoint_id: &str,
    confirm: bool,
    studio: &mut crate::editing_studio::StudioStore,
) -> LeaseResult<Value> {
    if !confirm {
        return Err(LeaseError::invalid_input(
            "L'annulation d'un lot exige confirm = true.",
        ));
    }
    let checkpoint_id = checkpoint_id.trim();
    if checkpoint_id.is_empty() {
        return Err(LeaseError::invalid_input("checkpointId est requis."));
    }
    let connection = open_connection(db_path)?;
    let checkpoint = load_checkpoint(&connection, account_id, checkpoint_id)?;
    if checkpoint.rolled_back {
        return Err(LeaseError::invalid_input(
            "Ce lot a déjà été annulé.",
        ));
    }
    ensure_timeline_free(
        db_path,
        account_id,
        &checkpoint.project_id,
        &checkpoint.composition_id,
    )?;

    let mut restored: crate::editing_studio::Composition =
        serde_json::from_str(&checkpoint.before_payload_json)
            .map_err(|error| LeaseError::store_error(format!("Instantané illisible : {error}")))?;
    let current = studio
        .list_compositions(&checkpoint.project_id)
        .map_err(LeaseError::store_error)?
        .into_iter()
        .find(|composition| composition.composition_id == checkpoint.composition_id)
        .ok_or_else(|| {
            LeaseError::not_found(&checkpoint.composition_id)
        })?;
    restored.composition_id = current.composition_id.clone();
    restored.project_id = current.project_id.clone();
    restored.revision = current.revision;
    let saved = studio
        .save_composition(&restored)
        .map_err(LeaseError::store_error)?;
    connection
        .execute(
            "UPDATE lease_rollback_checkpoints SET rolled_back=1 WHERE checkpoint_id=?1",
            params![checkpoint_id],
        )
        .map_err(LeaseError::store_error)?;
    Ok(json!({
        "ok": true,
        "checkpointId": checkpoint_id,
        "projectId": saved.project_id,
        "compositionId": saved.composition_id,
        "restoredFromRevision": checkpoint.before_revision,
        "newRevision": saved.revision,
    }))
}

/// Restaure l'instantané d'un lot agent, avec confirmation humaine explicite.
pub fn rollback_checkpoint(
    db_path: Option<&Path>,
    account_id: &str,
    checkpoint_id: &str,
    confirm: bool,
) -> LeaseResult<Value> {
    let mut studio = crate::editing_studio::StudioStore::open().map_err(LeaseError::store_error)?;
    rollback_in(db_path, account_id, checkpoint_id, confirm, &mut studio)
}

/// Test-only: restauration sur un `StudioStore` temporaire injecté.
#[cfg(test)]
pub fn rollback_checkpoint_with_store(
    db_path: Option<&Path>,
    account_id: &str,
    checkpoint_id: &str,
    confirm: bool,
    studio: &mut crate::editing_studio::StudioStore,
) -> LeaseResult<Value> {
    rollback_in(db_path, account_id, checkpoint_id, confirm, studio)
}

pub fn find_latest_active_checkpoint_for_composition(
    db_path: Option<&Path>,
    project_id: &str,
    composition_id: &str,
) -> LeaseResult<Option<String>> {
    let conn = open_connection(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT checkpoint_id FROM lease_rollback_checkpoints
             WHERE project_id = ?1 AND composition_id = ?2 AND rolled_back = 0
             ORDER BY created_at_ms DESC LIMIT 1",
        )
        .map_err(|e| LeaseError::invalid_input(e.to_string()))?;
    let mut rows = stmt
        .query(rusqlite::params![project_id, composition_id])
        .map_err(|e| LeaseError::invalid_input(e.to_string()))?;
    if let Some(row) = rows.next().map_err(|e| LeaseError::invalid_input(e.to_string()))? {
        let id: String = row.get(0).map_err(|e| LeaseError::invalid_input(e.to_string()))?;
        return Ok(Some(id));
    }
    Ok(None)
}

pub fn load_checkpoint_before_composition(
    db_path: Option<&Path>,
    checkpoint_id: &str,
) -> LeaseResult<(LeaseRollbackCheckpointSummary, crate::editing_studio::Composition)> {
    let conn = open_connection(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT checkpoint_id, lease_id, owner_id, owner_label, project_id, composition_id, task_summary, before_revision, after_revision, before_payload_json, rolled_back, created_at_ms
             FROM lease_rollback_checkpoints WHERE checkpoint_id = ?1",
        )
        .map_err(|e| LeaseError::invalid_input(e.to_string()))?;
    let row = stmt
        .query_row(rusqlite::params![checkpoint_id], |r| {
            let before_json: String = r.get(9)?;
            let summary = LeaseRollbackCheckpointSummary {
                checkpoint_id: r.get(0)?,
                lease_id: r.get(1)?,
                owner_id: r.get(2)?,
                owner_label: r.get(3)?,
                project_id: r.get(4)?,
                composition_id: r.get(5)?,
                task_summary: r.get(6)?,
                before_revision: r.get::<_, i64>(7)? as u64,
                after_revision: r.get::<_, i64>(8)? as u64,
                rolled_back: r.get::<_, i64>(10)? != 0,
                created_at_ms: r.get(11)?,
            };
            Ok((summary, before_json))
        })
        .map_err(|_| LeaseError::not_found(checkpoint_id))?;
    let comp: crate::editing_studio::Composition = serde_json::from_str(&row.1)
        .map_err(|e| LeaseError::invalid_input(format!("JSON checkpoint invalide: {e}")))?;
    Ok((row.0, comp))
}

pub fn mark_checkpoint_accepted(db_path: Option<&Path>, checkpoint_id: &str) -> LeaseResult<bool> {
    let conn = open_connection(db_path)?;
    let updated = conn
        .execute(
            "UPDATE lease_rollback_checkpoints SET rolled_back = 1 WHERE checkpoint_id = ?1",
            rusqlite::params![checkpoint_id],
        )
        .map_err(|e| LeaseError::invalid_input(e.to_string()))?;
    Ok(updated > 0)
}
