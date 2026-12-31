//! Persistance SQLite WAL dédiée (`workspace_leases.db`) — aucune écriture dans `storage.rs`.

use super::{
    DEFAULT_ACCOUNT_ID, LeaseAcquireRequest, LeaseCheckResult, LeaseControlRequest, LeaseError,
    LeaseMode, LeaseOwnerKind, LeaseResult, LeaseScopeKind, ResourceLease, clamp_ttl, guard,
    leases_conflict,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const DB_FILE: &str = "workspace_leases.db";
const COLUMNS: &str = "lease_id, account_id, project_id, scope_kind, resource_id, owner_kind, \
    owner_id, owner_label, owner_pid, mode, task_summary, progress_current, progress_total, \
    cancel_requested, cancel_requested_at_ms, acquired_at_ms, heartbeat_at_ms, expires_at_ms";

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS resource_leases (
    lease_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    resource_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    owner_label TEXT NOT NULL,
    owner_pid INTEGER,
    mode TEXT NOT NULL,
    task_summary TEXT NOT NULL,
    progress_current INTEGER,
    progress_total INTEGER,
    cancel_requested INTEGER NOT NULL DEFAULT 0,
    cancel_requested_at_ms INTEGER,
    acquired_at_ms INTEGER NOT NULL,
    heartbeat_at_ms INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_resource_leases_project
    ON resource_leases(account_id, project_id, expires_at_ms);";

pub struct WorkspaceLeaseStore {
    connection: Connection,
    pid_checker: Option<fn(u32) -> bool>,
    clock_offset_ms: i64,
}

impl WorkspaceLeaseStore {
    pub fn open() -> LeaseResult<Self> {
        let root = crate::desktop_data::root()
            .map_err(|error| LeaseError::store_error(format!("Profil Desktop indisponible : {error}")))?;
        Self::open_at(&root.join(DB_FILE))
    }

    fn open_at(path: &Path) -> LeaseResult<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let connection =
            Connection::open(path).map_err(LeaseError::store_error)?;
        Self::from_connection(connection)
    }

    /// Ouvre une base de baux à un chemin explicite (tests et checkpoints).
    pub fn open_at_path(path: &Path) -> LeaseResult<Self> {
        Self::open_at(path)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> LeaseResult<Self> {
        let connection = Connection::open_in_memory()
            .map_err(LeaseError::store_error)?;
        Self::from_connection(connection)
    }

    #[cfg(test)]
    pub fn with_pid_checker(mut self, checker: fn(u32) -> bool) -> Self {
        self.pid_checker = Some(checker);
        self
    }

    #[cfg(test)]
    pub fn advance_clock(&mut self, delta_ms: i64) {
        self.clock_offset_ms += delta_ms;
    }

    fn from_connection(connection: Connection) -> LeaseResult<Self> {
        crate::sqlite_pragmas::configure_sqlite_connection(&connection)
            .map_err(LeaseError::store_error)?;
        connection
            .execute_batch(SCHEMA)
            .map_err(LeaseError::store_error)?;
        Ok(Self {
            connection,
            pid_checker: None,
            clock_offset_ms: 0,
        })
    }

    fn now(&self) -> i64 {
        now_ms() + self.clock_offset_ms
    }

    fn immediate(&mut self) -> LeaseResult<rusqlite::Transaction<'_>> {
        self.connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(LeaseError::store_error)
    }

    pub fn acquire(&mut self, request: &LeaseAcquireRequest) -> LeaseResult<ResourceLease> {
        let project_id = request.project_id.trim().to_owned();
        if project_id.is_empty() {
            return Err(LeaseError::invalid_input("projectId est requis."));
        }
        let owner_id = request.owner_id.trim().to_owned();
        if owner_id.is_empty() {
            return Err(LeaseError::invalid_input("ownerId est requis."));
        }
        let owner_label = if request.owner_label.trim().is_empty() {
            owner_id.clone()
        } else {
            request.owner_label.trim().to_owned()
        };
        let scope = request.scope()?;
        let owner_kind = request.owner_kind.unwrap_or_default();
        let mode = request.mode.unwrap_or_default();
        let resource_id = request.resource();
        let account_id = request
            .account_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_ACCOUNT_ID)
            .to_owned();
        let ttl = clamp_ttl(request.ttl_ms, owner_kind);
        let now = self.now();
        let expires_at_ms = now + ttl;
        let pid_checker = self.pid_checker;
        let tx = self.immediate()?;
        purge_in(&tx, now, pid_checker)?;
        let active = load_active_in(&tx, &account_id, Some(&project_id))?;

        for holder in &active {
            if leases_conflict(
                holder,
                &account_id,
                &project_id,
                scope,
                &resource_id,
                mode,
                &owner_id,
            ) {
                let retry_after_ms = (holder.expires_at_ms - now).max(0);
                return Err(if holder.owner_kind == LeaseOwnerKind::HumanUi {
                    LeaseError::locked_by_user(holder.clone(), retry_after_ms)
                } else {
                    LeaseError::locked(holder.clone(), retry_after_ms)
                });
            }
        }

        if let Some(existing) = active.iter().find(|lease| {
            lease.owner_id == owner_id
                && lease.scope_kind == scope
                && lease.resource_id == resource_id
        }) {
            let lease_id = existing.lease_id.clone();
            let task_summary = if request.task_summary.trim().is_empty() {
                existing.task_summary.as_str()
            } else {
                request.task_summary.as_str()
            };
            tx.execute(
                "UPDATE resource_leases SET heartbeat_at_ms=?2, expires_at_ms=?3, task_summary=?4, \
                 progress_current=?5, progress_total=?6, owner_pid=?7, owner_label=?8, mode=?9 \
                 WHERE lease_id=?1",
                params![
                    lease_id,
                    now,
                    expires_at_ms,
                    task_summary,
                    request.progress_current,
                    request.progress_total,
                    request.owner_pid,
                    owner_label,
                    json_enum_text(&mode),
                ],
            )
            .map_err(LeaseError::store_error)?;
            let renewed = load_lease(&tx, &lease_id)?
                .ok_or_else(|| LeaseError::store_error("Bail renouvelé introuvable."))?;
            tx.commit().map_err(LeaseError::store_error)?;
            return Ok(renewed);
        }

        let lease = ResourceLease {
            lease_id: format!("wl_{}", Uuid::new_v4().simple()),
            account_id,
            project_id,
            scope_kind: scope,
            resource_id,
            owner_kind,
            owner_id,
            owner_label,
            owner_pid: request.owner_pid,
            mode,
            task_summary: request.task_summary.trim().to_owned(),
            progress_current: request.progress_current,
            progress_total: request.progress_total,
            cancel_requested: false,
            cancel_requested_at_ms: None,
            acquired_at_ms: now,
            heartbeat_at_ms: now,
            expires_at_ms,
        };
        tx.execute(
            "INSERT INTO resource_leases (lease_id, account_id, project_id, scope_kind, resource_id, \
             owner_kind, owner_id, owner_label, owner_pid, mode, task_summary, progress_current, \
             progress_total, cancel_requested, cancel_requested_at_ms, acquired_at_ms, \
             heartbeat_at_ms, expires_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,NULL,?14,?15,?16)",
            params![
                lease.lease_id,
                lease.account_id,
                lease.project_id,
                json_enum_text(&lease.scope_kind),
                lease.resource_id,
                json_enum_text(&lease.owner_kind),
                lease.owner_id,
                lease.owner_label,
                lease.owner_pid,
                json_enum_text(&lease.mode),
                lease.task_summary,
                lease.progress_current,
                lease.progress_total,
                lease.acquired_at_ms,
                lease.heartbeat_at_ms,
                lease.expires_at_ms,
            ],
        )
        .map_err(LeaseError::store_error)?;
        tx.commit().map_err(LeaseError::store_error)?;
        Ok(lease)
    }

    pub fn heartbeat(&mut self, request: &LeaseControlRequest) -> LeaseResult<ResourceLease> {
        let lease_id = require_lease_id(&request.lease_id)?;
        let now = self.now();
        let pid_checker = self.pid_checker;
        let tx = self.immediate()?;
        purge_in(&tx, now, pid_checker)?;
        let existing =
            load_lease(&tx, &lease_id)?.ok_or_else(|| LeaseError::not_found(&lease_id))?;
        ensure_owner(&existing, request.owner_id.as_deref())?;
        let ttl = clamp_ttl(request.ttl_ms, existing.owner_kind);
        tx.execute(
            "UPDATE resource_leases SET heartbeat_at_ms=?2, expires_at_ms=?3, task_summary=?4, \
             progress_current=?5, progress_total=?6 WHERE lease_id=?1",
            params![
                lease_id,
                now,
                now + ttl,
                request.task_summary.clone().unwrap_or(existing.task_summary),
                request.progress_current.or(existing.progress_current),
                request.progress_total.or(existing.progress_total),
            ],
        )
        .map_err(LeaseError::store_error)?;
        let updated =
            load_lease(&tx, &lease_id)?.ok_or_else(|| LeaseError::not_found(&lease_id))?;
        tx.commit().map_err(LeaseError::store_error)?;
        Ok(updated)
    }

    pub fn release(
        &mut self,
        lease_id: &str,
        owner_id: Option<&str>,
    ) -> LeaseResult<Option<ResourceLease>> {
        let lease_id = require_lease_id(lease_id)?;
        let now = self.now();
        let pid_checker = self.pid_checker;
        let tx = self.immediate()?;
        purge_in(&tx, now, pid_checker)?;
        let Some(existing) = load_lease(&tx, &lease_id)? else {
            tx.commit().map_err(LeaseError::store_error)?;
            return Ok(None);
        };
        ensure_owner(&existing, owner_id)?;
        tx.execute("DELETE FROM resource_leases WHERE lease_id=?1", [&lease_id])
            .map_err(LeaseError::store_error)?;
        tx.commit().map_err(LeaseError::store_error)?;
        Ok(Some(existing))
    }

    pub fn request_cancel(&mut self, lease_id: &str) -> LeaseResult<ResourceLease> {
        let lease_id = require_lease_id(lease_id)?;
        let now = self.now();
        let pid_checker = self.pid_checker;
        let tx = self.immediate()?;
        purge_in(&tx, now, pid_checker)?;
        load_lease(&tx, &lease_id)?.ok_or_else(|| LeaseError::not_found(&lease_id))?;
        tx.execute(
            "UPDATE resource_leases SET cancel_requested=1, \
             cancel_requested_at_ms=COALESCE(cancel_requested_at_ms, ?2) WHERE lease_id=?1",
            params![lease_id, now],
        )
        .map_err(LeaseError::store_error)?;
        let updated =
            load_lease(&tx, &lease_id)?.ok_or_else(|| LeaseError::not_found(&lease_id))?;
        tx.commit().map_err(LeaseError::store_error)?;
        Ok(updated)
    }

    pub fn force_unlock(&mut self, lease_id: &str, confirm: bool) -> LeaseResult<ResourceLease> {
        if !confirm {
            return Err(LeaseError::invalid_input(
                "Le déverrouillage forcé exige confirm = true.",
            ));
        }
        let lease_id = require_lease_id(lease_id)?;
        let tx = self.immediate()?;
        let existing =
            load_lease(&tx, &lease_id)?.ok_or_else(|| LeaseError::not_found(&lease_id))?;
        tx.execute("DELETE FROM resource_leases WHERE lease_id=?1", [&lease_id])
            .map_err(LeaseError::store_error)?;
        tx.commit().map_err(LeaseError::store_error)?;
        Ok(existing)
    }

    pub fn list_active(
        &mut self,
        account_id: &str,
        project_id: Option<&str>,
    ) -> LeaseResult<Vec<ResourceLease>> {
        let now = self.now();
        self.purge_expired_with_pid_check(now)?;
        load_active_in(&self.connection, account_id, project_id)
    }

    /// Purge les baux expirés et les baux dont le PID est confirmé mort.
    pub fn purge_expired_with_pid_check(&mut self, now: i64) -> LeaseResult<usize> {
        let pid_checker = self.pid_checker;
        purge_in(&self.connection, now, pid_checker)
    }

    pub fn check_access(
        &mut self,
        account_id: &str,
        project_id: &str,
        scope: LeaseScopeKind,
        resource_id: &str,
        mode: LeaseMode,
        owner_id: Option<&str>,
    ) -> LeaseResult<LeaseCheckResult> {
        let now = self.now();
        self.purge_expired_with_pid_check(now)?;
        let requester = owner_id.unwrap_or("");
        for holder in load_active_in(&self.connection, account_id, Some(project_id))? {
            if leases_conflict(
                &holder,
                account_id,
                project_id,
                scope,
                resource_id,
                mode,
                requester,
            ) {
                return Ok(LeaseCheckResult {
                    writable: false,
                    retry_after_ms: (holder.expires_at_ms - now).max(0),
                    blocking_lease: Some(holder),
                });
            }
        }
        Ok(LeaseCheckResult {
            writable: true,
            blocking_lease: None,
            retry_after_ms: 0,
        })
    }
}

fn purge_in(
    connection: &Connection,
    now: i64,
    pid_checker: Option<fn(u32) -> bool>,
) -> LeaseResult<usize> {
    let mut purged = connection
        .execute(
            "DELETE FROM resource_leases WHERE expires_at_ms<=?1",
            [now],
        )
        .map_err(LeaseError::store_error)?;
    let checker = pid_checker.unwrap_or(guard::is_pid_alive);
    let mut statement = connection
        .prepare("SELECT lease_id, owner_pid FROM resource_leases WHERE owner_pid IS NOT NULL")
        .map_err(LeaseError::store_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
        })
        .map_err(LeaseError::store_error)?;
    let mut dead = Vec::new();
    for row in rows {
        let (lease_id, pid) = row.map_err(LeaseError::store_error)?;
        if !checker(pid) {
            dead.push(lease_id);
        }
    }
    for lease_id in dead {
        purged += connection
            .execute(
                "DELETE FROM resource_leases WHERE lease_id=?1",
                [&lease_id],
            )
            .map_err(LeaseError::store_error)?;
    }
    Ok(purged)
}

fn load_active_in(
    connection: &Connection,
    account_id: &str,
    project_id: Option<&str>,
) -> LeaseResult<Vec<ResourceLease>> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT {COLUMNS} FROM resource_leases WHERE account_id=?1 AND (?2 IS NULL OR project_id=?2) \
             ORDER BY acquired_at_ms ASC, lease_id ASC"
        ))
        .map_err(LeaseError::store_error)?;
    let rows = statement
        .query_map(params![account_id, project_id], lease_from_row)
        .map_err(LeaseError::store_error)?;
    rows.map(|row| row.map_err(LeaseError::store_error))
        .collect()
}

fn load_lease(
    connection: &Connection,
    lease_id: &str,
) -> LeaseResult<Option<ResourceLease>> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM resource_leases WHERE lease_id=?1"),
            [lease_id],
            lease_from_row,
        )
        .optional()
        .map_err(LeaseError::store_error)
}

fn ensure_owner(lease: &ResourceLease, owner_id: Option<&str>) -> LeaseResult<()> {
    let Some(owner) = owner_id.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    if owner == lease.owner_id {
        return Ok(());
    }
    Err(LeaseError::forbidden(format!(
        "Le bail {} appartient à {}.",
        lease.lease_id, lease.owner_id
    )))
}

fn require_lease_id(lease_id: &str) -> LeaseResult<String> {
    let lease_id = lease_id.trim();
    if lease_id.is_empty() {
        return Err(LeaseError::invalid_input("leaseId est requis."));
    }
    Ok(lease_id.to_owned())
}

fn lease_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceLease> {
    Ok(ResourceLease {
        lease_id: row.get(0)?,
        account_id: row.get(1)?,
        project_id: row.get(2)?,
        scope_kind: parse_json_enum(&row.get::<_, String>(3)?, 3)?,
        resource_id: row.get(4)?,
        owner_kind: parse_json_enum(&row.get::<_, String>(5)?, 5)?,
        owner_id: row.get(6)?,
        owner_label: row.get(7)?,
        owner_pid: row.get(8)?,
        mode: parse_json_enum(&row.get::<_, String>(9)?, 9)?,
        task_summary: row.get(10)?,
        progress_current: row.get(11)?,
        progress_total: row.get(12)?,
        cancel_requested: row.get::<_, i64>(13)? != 0,
        cancel_requested_at_ms: row.get(14)?,
        acquired_at_ms: row.get(15)?,
        heartbeat_at_ms: row.get(16)?,
        expires_at_ms: row.get(17)?,
    })
}

fn parse_json_enum<T: serde::de::DeserializeOwned>(
    text: &str,
    column: usize,
) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(text.to_owned())).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

fn json_enum_text<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod pragma_tests {
    use super::*;

    #[test]
    fn workspace_leases_store_uses_canonical_ten_second_busy_timeout() {
        let store = WorkspaceLeaseStore::open_in_memory().expect("open in-memory leases");
        let timeout_ms: i64 = store
            .connection
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))
            .expect("query busy_timeout");
        assert_eq!(
            timeout_ms,
            crate::sqlite_pragmas::DEFAULT_BUSY_TIMEOUT_MS as i64
        );
    }
}
