//! Configuration SQLite uniforme partagée par toutes les bases Track Content Desktop.
//!
//! Évite les rétrogradations silencieuses de `busy_timeout` (10 s -> 2 s) et garantit
//! `WAL` + `synchronous = NORMAL` + `busy_timeout = 10 s` sur l'ensemble des bases.

use rusqlite::Connection;
use std::time::Duration;

/// Délai d'attente SQLite canonique sous concurrence (CLI + UI v2 + superviseur).
pub const DEFAULT_BUSY_TIMEOUT_MS: u64 = 10_000;

/// Applique uniquement le `busy_timeout` canonique de 10 s (pour les sous-stores
/// qui partagent déjà `track-content.db` configurée par `Database::open`).
pub fn apply_busy_timeout(connection: &Connection) -> Result<(), String> {
    connection
        .busy_timeout(Duration::from_millis(DEFAULT_BUSY_TIMEOUT_MS))
        .map_err(|error| format!("Configuration busy_timeout SQLite impossible : {error}"))
}

/// Configure une base SQLite satellite ou dédiée avec les pragmas canoniques :
/// `busy_timeout = 10 s`, `journal_mode = WAL`, `synchronous = NORMAL`.
pub fn configure_sqlite_connection(connection: &Connection) -> Result<(), String> {
    apply_busy_timeout(connection)?;
    let _ = connection.pragma_update(None, "journal_mode", "WAL");
    let _ = connection.pragma_update(None, "synchronous", "NORMAL");
    Ok(())
}

/// Garde RAII assurant `BEGIN IMMEDIATE` / `COMMIT` / `ROLLBACK` sur une référence
/// partagée `&Connection` (sans exiger `&mut Connection` ni casser les signatures `&self`).
pub struct ImmediateTxGuard<'a> {
    connection: &'a Connection,
    committed: bool,
}

impl<'a> ImmediateTxGuard<'a> {
    pub fn begin(connection: &'a Connection) -> Result<Self, String> {
        connection
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|error| format!("Ouverture transaction IMMEDIATE impossible : {error}"))?;
        Ok(Self {
            connection,
            committed: false,
        })
    }

    pub fn commit(mut self) -> Result<(), String> {
        self.connection
            .execute_batch("COMMIT;")
            .map_err(|error| format!("Validation transaction IMMEDIATE impossible : {error}"))?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for ImmediateTxGuard<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.connection.execute_batch("ROLLBACK;");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configure_sqlite_connection_sets_ten_second_busy_timeout() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        configure_sqlite_connection(&conn).expect("configure");
        let timeout_ms: i64 = conn
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))
            .expect("read busy_timeout");
        assert_eq!(timeout_ms, DEFAULT_BUSY_TIMEOUT_MS as i64);
    }

    #[test]
    fn immediate_tx_guard_commits_and_rolls_back_on_drop() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        conn.execute_batch("CREATE TABLE items (id INTEGER PRIMARY KEY);")
            .expect("schema");

        {
            let guard = ImmediateTxGuard::begin(&conn).expect("begin rollback");
            conn.execute("INSERT INTO items VALUES (1)", []).expect("insert 1");
            drop(guard);
        }
        let count_after_rollback: i64 = conn
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count_after_rollback, 0);

        {
            let guard = ImmediateTxGuard::begin(&conn).expect("begin commit");
            conn.execute("INSERT INTO items VALUES (2)", []).expect("insert 2");
            guard.commit().expect("commit");
        }
        let count_after_commit: i64 = conn
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count_after_commit, 1);
    }
}
