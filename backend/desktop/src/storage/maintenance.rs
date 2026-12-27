use super::Database;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params_from_iter, types::Value};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

macro_rules! report_struct {
    ($name:ident { $($field:ident: $kind:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub struct $name { $(pub $field: $kind),* }
    };
}

report_struct!(StorageTableStat {
    table_name: String, row_count: u64, payload_bytes: u64, dbstat_bytes: Option<u64>
});
report_struct!(StorageStatsReport {
    schema_version: u32, database_path: Option<String>, db_file_bytes: u64,
    wal_file_bytes: u64, shm_file_bytes: u64, total_disk_bytes: u64, page_size: u64,
    page_count: u64, freelist_count: u64, freelist_bytes: u64, journal_mode: String,
    synchronous_mode: i64, auto_vacuum_mode: i64, dbstat_available: bool,
    tables: Vec<StorageTableStat>, retention_preview: CompactStoragePreview
});
report_struct!(CompactStorageTableReport { table_name: String, eligible_rows: u64, deleted_rows: u64, estimated_payload_bytes: u64 });
report_struct!(CompactStoragePreview {
    eligible_rows: u64, estimated_payload_bytes: u64, browser_storage_bytes: u64,
    tables: Vec<CompactStorageTableReport>
});
report_struct!(CompactStorageSize { db_file_bytes: u64, wal_file_bytes: u64, total_disk_bytes: u64, freelist_bytes: u64, freelist_count: u64 });
report_struct!(CompactStorageReport {
    schema_version: u32, applied: bool, vacuum_executed: bool, backup_path: Option<String>,
    integrity_ok: Option<bool>, options: CompactStorageOptions, before: CompactStorageSize,
    after: CompactStorageSize, reclaimed_disk_bytes: i64,
    tables: Vec<CompactStorageTableReport>, duration_ms: u64
});

report_struct!(CompactStorageOptions { apply: bool, vacuum: bool, keep_revisions: usize, keep_events_per_project: usize, keep_operations_per_project: usize, retention_days: u64, prune_browser_storage: bool });

impl Default for CompactStorageOptions {
    fn default() -> Self {
        Self { apply: false, vacuum: false, keep_revisions: 10, keep_events_per_project: 500, keep_operations_per_project: 50, retention_days: 30, prune_browser_storage: false }
    }
}

struct Candidate {
    table: &'static str,
    where_sql: &'static str,
    values: Vec<Value>,
}

struct FileSizes {
    db: u64,
    wal: u64,
    shm: u64,
}

fn sql<T>(result: rusqlite::Result<T>, context: &str) -> Result<T, String> {
    result.map_err(|error| format!("{context}: {error}"))
}

pub(crate) fn apply_runtime_pragmas(conn: &Connection, fresh: bool) -> Result<(), String> {
    if fresh {
        sql(conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL"), "PRAGMA auto_vacuum")?;
    }
    sql(conn.pragma_update(None, "journal_mode", "WAL"), "Impossible d’activer le journal SQLite")?;
    for (name, value) in [("synchronous", "NORMAL"), ("temp_store", "MEMORY"), ("cache_size", "-16000"), ("wal_autocheckpoint", "1000")] {
        sql(conn.execute_batch(&format!("PRAGMA {name}={value}")), &format!("PRAGMA {name}"))?;
    }
    let _ = conn.execute_batch("PRAGMA mmap_size=134217728");
    Ok(())
}

pub(crate) fn database_file_path(conn: &Connection) -> Option<PathBuf> {
    conn.query_row("PRAGMA database_list", [], |row| Ok((row.get::<_, String>(1)?, row.get::<_, String>(2)?))).optional().ok().flatten().and_then(|(name, file)| (name == "main" && !file.is_empty() && file != ":memory:").then(|| PathBuf::from(file)))
}

impl Database {
    pub fn storage_stats(&self) -> Result<StorageStatsReport, String> {
        let c = &self.connection;
        let files = file_sizes(database_file_path(c).as_deref())?;
        let page_size = pragma(c, "page_size")?;
        let page_count = pragma(c, "page_count")?;
        let freelist_count = pragma(c, "freelist_count")?;
        let journal_mode = sql(c.pragma_query_value(None, "journal_mode", |r| r.get(0)), "PRAGMA journal_mode")?;
        let synchronous_mode = pragma(c, "synchronous")? as i64;
        let auto_vacuum_mode = pragma(c, "auto_vacuum")? as i64;
        let (dbstat_available, pages) = dbstat(c)?;
        let mut tables = Vec::new();
        for table in table_names(c)? {
            let (row_count, payload_bytes) = measure(c, &table, None)?;
            tables.push(StorageTableStat { table_name: table.clone(), row_count, payload_bytes, dbstat_bytes: pages.get(&table).copied() });
        }
        tables.sort_by(|a, b| b.dbstat_bytes.unwrap_or(b.payload_bytes).cmp(&a.dbstat_bytes.unwrap_or(a.payload_bytes)).then_with(|| b.row_count.cmp(&a.row_count)).then_with(|| a.table_name.cmp(&b.table_name)));
        Ok(StorageStatsReport {
            schema_version: 1,
            database_path: database_file_path(c).map(|p| p.display().to_string()),
            db_file_bytes: files.db,
            wal_file_bytes: files.wal,
            shm_file_bytes: files.shm,
            total_disk_bytes: files.db.saturating_add(files.wal).saturating_add(files.shm),
            page_size,
            page_count,
            freelist_count,
            freelist_bytes: page_size.saturating_mul(freelist_count),
            journal_mode,
            synchronous_mode,
            auto_vacuum_mode,
            dbstat_available,
            tables,
            retention_preview: self.preview(&CompactStorageOptions::default())?,
        })
    }

    pub fn compact_storage(&mut self, mut options: CompactStorageOptions) -> Result<CompactStorageReport, String> {
        options.keep_revisions = options.keep_revisions.max(1);
        options.keep_events_per_project = options.keep_events_per_project.max(50);
        options.keep_operations_per_project = options.keep_operations_per_project.max(10);
        options.retention_days = options.retention_days.max(1);
        if options.vacuum && !options.apply {
            return Err("--vacuum exige --apply.".into());
        }
        let started = Instant::now();
        let before = self.compact_size()?;
        let candidates = candidates(&self.connection, &options)?;
        let mut tables = table_reports(&self.connection, &candidates)?;
        let mut backup_path = None;
        let mut integrity_ok = None;
        let mut vacuum_executed = false;
        if options.apply {
            if options.vacuum {
                backup_path = self.backup()?;
            }
            let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| format!("Impossible de préparer le compactage : {e}"))?;
            for (candidate, report) in candidates.iter().zip(&mut tables) {
                let query = format!("DELETE FROM \"{}\" WHERE {}", candidate.table, candidate.where_sql);
                report.deleted_rows = tx.execute(&query, params_from_iter(candidate.values.iter())).map_err(|e| format!("Purge {} : {e}", candidate.table))? as u64;
            }
            tx.commit().map_err(|e| format!("Validation du compactage : {e}"))?;
            if options.vacuum {
                self.connection.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;").map_err(|e| format!("VACUUM SQLite : {e}"))?;
                let check = integrity_check(&self.connection)?;
                if check != "ok" {
                    return Err(format!("PRAGMA integrity_check a échoué ({check}); sauvegarde : {}", backup_path.as_deref().unwrap_or("(base en mémoire)")));
                }
                integrity_ok = Some(true);
                vacuum_executed = true;
            } else {
                self.connection.execute_batch("PRAGMA incremental_vacuum(2000); PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;").map_err(|e| format!("Entretien SQLite : {e}"))?;
            }
        }
        let after = self.compact_size()?;
        Ok(CompactStorageReport {
            schema_version: 1,
            applied: options.apply,
            vacuum_executed,
            backup_path,
            integrity_ok,
            reclaimed_disk_bytes: before.total_disk_bytes as i64 - after.total_disk_bytes as i64,
            options,
            before,
            after,
            tables,
            duration_ms: started.elapsed().as_millis() as u64,
        })
    }

    fn preview(&self, options: &CompactStorageOptions) -> Result<CompactStoragePreview, String> {
        let list = candidates(&self.connection, options)?;
        let tables = table_reports(&self.connection, &list)?;
        let browser_storage_bytes = if table_exists(&self.connection, "browser_storage_entries")? { measure(&self.connection, "browser_storage_entries", None)?.1 } else { 0 };
        Ok(CompactStoragePreview { eligible_rows: tables.iter().map(|t| t.eligible_rows).sum(), estimated_payload_bytes: tables.iter().map(|t| t.estimated_payload_bytes).sum(), browser_storage_bytes, tables })
    }

    fn compact_size(&self) -> Result<CompactStorageSize, String> {
        let f = file_sizes(database_file_path(&self.connection).as_deref())?;
        let size = pragma(&self.connection, "page_size")?;
        let free = pragma(&self.connection, "freelist_count")?;
        Ok(CompactStorageSize { db_file_bytes: f.db, wal_file_bytes: f.wal, total_disk_bytes: f.db.saturating_add(f.wal), freelist_bytes: size.saturating_mul(free), freelist_count: free })
    }

    fn backup(&self) -> Result<Option<String>, String> {
        let Some(db) = database_file_path(&self.connection) else {
            return Ok(None);
        };
        let path = db.with_file_name("track-content.db.pre-vacuum.bak");
        let tmp = db.with_file_name("track-content.db.pre-vacuum.bak.tmp");
        if tmp.exists() {
            fs::remove_file(&tmp).map_err(|e| format!("Nettoyage backup temporaire : {e}"))?;
        }
        let result = (|| {
            let mut dst = Connection::open(&tmp).map_err(|e| format!("Création backup : {e}"))?;
            {
                let b = rusqlite::backup::Backup::new(&self.connection, &mut dst).map_err(|e| format!("Initialisation backup SQLite : {e}"))?;
                b.run_to_completion(200, Duration::from_millis(5), None).map_err(|e| format!("Sauvegarde SQLite : {e}"))?;
            }
            if integrity_check(&dst)? != "ok" {
                return Err("La sauvegarde temporaire est invalide.".into());
            }
            drop(dst);
            if path.exists() {
                fs::remove_file(&path).map_err(|e| format!("Remplacement backup : {e}"))?;
            }
            fs::rename(&tmp, &path).map_err(|e| format!("Publication backup : {e}"))?;
            Ok(path.display().to_string())
        })();
        match result {
            Ok(p) => Ok(Some(p)),
            Err(e) if tmp.exists() => {
                fs::remove_file(&tmp).map_err(|cleanup| format!("{e}; nettoyage backup : {cleanup}"))?;
                Err(e)
            }
            Err(e) => Err(e),
        }
    }
}

fn pragma(c: &Connection, name: &str) -> Result<u64, String> {
    let value = pragma_i64(c, name)?;
    u64::try_from(value).map_err(|_| format!("PRAGMA {name} renvoie une valeur négative."))
}

fn pragma_i64(c: &Connection, name: &str) -> Result<i64, String> {
    sql(c.pragma_query_value(None, name, |r| r.get(0)), &format!("PRAGMA {name}"))
}

fn table_names(c: &Connection) -> Result<Vec<String>, String> {
    let mut s = sql(c.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name"), "Liste des tables")?;
    s.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

fn valid(name: &str) -> Result<(), String> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') { Err(format!("Nom de table SQLite invalide : {name}")) } else { Ok(()) }
}

fn table_exists(c: &Connection, name: &str) -> Result<bool, String> {
    sql(c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)", [name], |r| r.get(0)), &format!("Vérification table {name}"))
}

fn columns(c: &Connection, table: &str) -> Result<HashSet<String>, String> {
    Ok(table_info(c, table)?.into_iter().map(|(name, _)| name).collect())
}

fn table_info(c: &Connection, table: &str) -> Result<Vec<(String, String)>, String> {
    valid(table)?;
    let mut s = sql(c.prepare(&format!("PRAGMA table_info(\"{table}\")")), "Inspection colonnes")?;
    s.query_map([], |r| Ok((r.get(1)?, r.get(2)?))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

fn has_columns(c: &Connection, table: &str, required: &[&str]) -> Result<bool, String> {
    if !table_exists(c, table)? {
        return Ok(false);
    }
    let cols = columns(c, table)?;
    Ok(required.iter().all(|name| cols.contains(*name)))
}

fn payload_expr(c: &Connection, table: &str) -> Result<String, String> {
    let cols = table_info(c, table)?;
    let parts: Vec<_> = cols
        .into_iter()
        .filter(|(_, ty)| {
            let ty = ty.to_ascii_uppercase();
            ty.contains("TEXT") || ty.contains("BLOB")
        })
        .map(|(name, _)| format!("COALESCE(length(CAST(\"{}\" AS BLOB)),0)", name.replace('"', "\"\"")))
        .collect();
    Ok(if parts.is_empty() { "0".into() } else { parts.join("+") })
}

fn measure(c: &Connection, table: &str, candidate: Option<&Candidate>) -> Result<(u64, u64), String> {
    valid(table)?;
    let payload = payload_expr(c, table)?;
    let (predicate, values) = candidate.map(|x| (x.where_sql, x.values.as_slice())).unwrap_or(("1=1", &[]));
    let query = format!("SELECT COUNT(*),COALESCE(SUM({payload}),0) FROM \"{table}\" WHERE {predicate}");
    let (rows, bytes): (i64, i64) = sql(c.query_row(&query, params_from_iter(values.iter()), |r| Ok((r.get(0)?, r.get(1)?))), &format!("Mesure table {table}"))?;
    Ok((rows.max(0) as u64, bytes.max(0) as u64))
}

fn table_reports(c: &Connection, list: &[Candidate]) -> Result<Vec<CompactStorageTableReport>, String> {
    list.iter()
        .map(|candidate| {
            let (eligible_rows, estimated_payload_bytes) = measure(c, candidate.table, Some(candidate))?;
            Ok(CompactStorageTableReport { table_name: candidate.table.into(), eligible_rows, deleted_rows: 0, estimated_payload_bytes })
        })
        .collect()
}

fn dbstat(c: &Connection) -> Result<(bool, HashMap<String, u64>), String> {
    let mut s = match c.prepare(
        "SELECT COALESCE(i.tbl_name,d.name),SUM(d.pgsize) FROM dbstat d
         LEFT JOIN sqlite_master i ON i.type='index' AND i.name=d.name
         GROUP BY COALESCE(i.tbl_name,d.name)",
    ) {
        Ok(s) => s,
        Err(e) if e.to_string().contains("no such table: dbstat") || e.to_string().contains("no such module: dbstat") => return Ok((false, HashMap::new())),
        Err(e) => return Err(format!("dbstat : {e}")),
    };
    let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map_err(|e| format!("dbstat : {e}"))?;
    let result = rows.map(|row| row.map(|(name, size)| (name, size.max(0) as u64))).collect::<Result<HashMap<_, _>, _>>().map_err(|e| format!("dbstat : {e}"))?;
    Ok((true, result))
}

fn file_sizes(path: Option<&Path>) -> Result<FileSizes, String> {
    let Some(db) = path else {
        return Ok(FileSizes { db: 0, wal: 0, shm: 0 });
    };
    let size = |path: &Path| match fs::metadata(path) {
        Ok(m) => Ok(m.len()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(format!("Taille {} : {e}", path.display())),
    };
    let name = db.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("Chemin SQLite invalide : {}", db.display()))?;
    Ok(FileSizes { db: size(db)?, wal: size(&db.with_file_name(format!("{name}-wal")))?, shm: size(&db.with_file_name(format!("{name}-shm")))? })
}

fn add(out: &mut Vec<Candidate>, table: &'static str, where_sql: &'static str, values: Vec<Value>) {
    out.push(Candidate { table, where_sql, values });
}

fn candidates(c: &Connection, options: &CompactStorageOptions) -> Result<Vec<Candidate>, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| format!("Horloge système invalide : {e}"))?.as_millis().min(i64::MAX as u128) as i64;
    let days = options.retention_days.saturating_mul(86_400_000).min(i64::MAX as u64) as i64;
    let cutoff = now.saturating_sub(days);
    let mut out = Vec::new();
    if has_columns(c, "projects", &["project_id", "current_revision"])? && has_columns(c, "project_revisions", &["project_id", "revision"])? {
        add(&mut out, "project_revisions", "NOT EXISTS(SELECT 1 FROM projects p WHERE p.project_id=project_revisions.project_id AND p.current_revision=project_revisions.revision) AND rowid NOT IN(SELECT rowid FROM(SELECT rowid,ROW_NUMBER() OVER(PARTITION BY project_id ORDER BY revision DESC) rn FROM project_revisions) WHERE rn<=?1)", vec![Value::Integer(options.keep_revisions as i64)]);
    }
    if has_columns(c, "studio_events", &["event_id", "project_id"])? {
        add(&mut out, "studio_events", "rowid NOT IN(SELECT rowid FROM(SELECT rowid,ROW_NUMBER() OVER(PARTITION BY project_id ORDER BY event_id DESC) rn FROM studio_events) WHERE rn<=?1)", vec![Value::Integer(options.keep_events_per_project as i64)]);
    }
    if has_columns(c, "operations", &["operation_id", "project_id", "status", "created_at_ms"])? {
        add(&mut out, "operations", "status IN('completed','failed','cancelled') AND created_at_ms<?1 AND rowid NOT IN(SELECT rowid FROM(SELECT rowid,ROW_NUMBER() OVER(PARTITION BY project_id ORDER BY created_at_ms DESC,operation_id DESC) rn FROM operations) WHERE rn<=?2)", vec![Value::Integer(cutoff), Value::Integer(options.keep_operations_per_project as i64)]);
    }
    if has_columns(c, "agent_action_history", &["created_at_ms"])? {
        add(&mut out, "agent_action_history", "created_at_ms<?1", vec![Value::Integer(cutoff)]);
    }
    if has_columns(c, "desktop_agent_events", &["event_id", "created_at_ms"])? {
        add(&mut out, "desktop_agent_events", "created_at_ms<?1 AND rowid NOT IN(SELECT rowid FROM(SELECT rowid,ROW_NUMBER() OVER(ORDER BY event_id DESC) rn FROM desktop_agent_events) WHERE rn<=200)", vec![Value::Integer(cutoff)]);
    }
    if has_columns(c, "desktop_agent_commands", &["status", "requested_at_ms"])? {
        add(&mut out, "desktop_agent_commands", "requested_at_ms<?1 AND status NOT IN('pending','running','queued')", vec![Value::Integer(cutoff)]);
    }
    if table_exists(c, "browser_storage_entries")? {
        add(&mut out, "browser_storage_entries", if options.prune_browser_storage { "1=1" } else { "1=0" }, Vec::new());
    }
    Ok(out)
}

fn integrity_check(c: &Connection) -> Result<String, String> {
    sql(c.query_row("PRAGMA integrity_check", [], |r| r.get(0)), "PRAGMA integrity_check")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("track-content-{name}-{}", uuid::Uuid::new_v4()))
    }

    fn finish(db: Database, root: PathBuf) {
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }

    fn project(db: &Database, id: &str, current_revision: i64) {
        db.connection.execute("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,'Project',?2,'native',1,1)", rusqlite::params![id, current_revision]).unwrap();
    }

    fn browser_entry(db: &Database, value: &str) {
        db.connection.execute("INSERT INTO browser_storage_entries(entry_id,source_fingerprint,storage_kind,database_name,store_name,key_fingerprint,key_json,value_json,imported_at_ms) VALUES('e','f','indexedDB','db','store','key','\"key\"',?1,1)", [value]).unwrap();
    }

    fn count(db: &Database, query: &str) -> i64 {
        db.connection.query_row(query, [], |r| r.get(0)).unwrap()
    }

    fn table<'a>(report: &'a CompactStorageReport, name: &str) -> &'a CompactStorageTableReport {
        report.tables.iter().find(|t| t.table_name == name).unwrap()
    }

    #[test]
    fn runtime_pragmas_enable_wal_normal_sync_cache_and_incremental_auto_vacuum() {
        let root = root("pragmas");
        let db = Database::open_at(&root).unwrap();
        assert_eq!(pragma_text(&db.connection, "journal_mode"), "wal");
        assert_eq!(pragma(&db.connection, "synchronous").unwrap(), 1);
        assert_eq!(pragma(&db.connection, "auto_vacuum").unwrap(), 2);
        assert_eq!(pragma_i64(&db.connection, "cache_size").unwrap(), -16000);
        finish(db, root);
    }

    #[test]
    fn storage_stats_reports_pages_freelist_and_table_payload_bytes() {
        let root = root("stats");
        let db = Database::open_at(&root).unwrap();
        project(&db, "p", 1);
        db.connection.execute("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('p',1,'Title','{\"text\":\"payload\"}','native',1)", []).unwrap();
        browser_entry(&db, "{\"value\":\"payload\"}");
        let report = db.storage_stats().unwrap();
        let stat = |name| report.tables.iter().find(|t| t.table_name == name).unwrap();
        assert!(report.page_size > 0 && report.page_count > 0 && report.db_file_bytes > 0);
        for name in ["projects", "project_revisions", "browser_storage_entries"] {
            assert_eq!(stat(name).row_count, 1);
            assert!(stat(name).payload_bytes > 0);
        }
        assert!(report.retention_preview.browser_storage_bytes > 0);
        finish(db, root);
    }

    #[test]
    fn compact_dry_run_never_mutates_and_apply_preserves_current_revision() {
        let root = root("revisions");
        let mut db = Database::open_at(&root).unwrap();
        project(&db, "p", 1);
        for revision in 1..=15 {
            db.connection.execute("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('p',?1,?2,'{}','native',?1)", rusqlite::params![revision, format!("Revision {revision}")]).unwrap();
        }
        let opts = CompactStorageOptions { keep_revisions: 3, ..Default::default() };
        let dry = db.compact_storage(opts.clone()).unwrap();
        assert!(!dry.applied);
        assert_eq!(dry.tables[0].eligible_rows, 11);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM project_revisions"), 15);
        let done = db.compact_storage(CompactStorageOptions { apply: true, ..opts }).unwrap();
        assert_eq!(done.tables[0].deleted_rows, 11);
        let kept = db.connection.prepare("SELECT revision FROM project_revisions ORDER BY revision").unwrap().query_map([], |r| r.get::<_, i64>(0)).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(kept, vec![1, 13, 14, 15]);
        finish(db, root);
    }

    #[test]
    fn compact_respects_browser_storage_opt_in_and_retention_rules() {
        let root = root("retention");
        let mut db = Database::open_at(&root).unwrap();
        project(&db, "p", 1);
        browser_entry(&db, "{\"value\":1}");
        db.connection.execute("INSERT INTO operations(operation_id,project_id,tool_id,status,settings_json,inputs_json,outputs_json,created_at_ms) VALUES('running','p','tool','running','{}','{}','{}',1)", []).unwrap();
        let opts = CompactStorageOptions { retention_days: 1, ..Default::default() };
        let dry = db.compact_storage(opts.clone()).unwrap();
        assert_eq!(table(&dry, "browser_storage_entries").eligible_rows, 0);
        assert_eq!(table(&dry, "operations").eligible_rows, 0);
        let done = db.compact_storage(CompactStorageOptions { apply: true, prune_browser_storage: true, ..opts }).unwrap();
        assert_eq!(table(&done, "browser_storage_entries").deleted_rows, 1);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM operations WHERE status='running'"), 1);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM browser_storage_entries"), 0);
        finish(db, root);
    }

    #[test]
    fn compact_with_vacuum_creates_wal_backup_reclaims_disk_space_and_passes_integrity_check() {
        let root = root("vacuum");
        let mut db = Database::open_at(&root).unwrap();
        project(&db, "p", 1);
        let payload = "x".repeat(128 * 1024);
        for revision in 1..=18 {
            db.connection.execute("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('p',?1,'Title',?2,'native',?1)", rusqlite::params![revision, payload]).unwrap();
        }
        db.connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
        let report = db.compact_storage(CompactStorageOptions { apply: true, vacuum: true, keep_revisions: 2, ..Default::default() }).unwrap();
        let path = report.backup_path.as_ref().unwrap();
        assert!(Path::new(path).is_file());
        let backup = Connection::open(path).unwrap();
        assert_eq!(integrity_check(&backup).unwrap(), "ok");
        assert_eq!(report.integrity_ok, Some(true));
        assert_eq!(report.after.freelist_count, 0);
        assert!(report.after.db_file_bytes < report.before.db_file_bytes);
        assert_eq!(count(&db, "SELECT COUNT(*) FROM project_revisions"), 3);
        drop(backup);
        finish(db, root);
    }

    fn pragma_text(c: &Connection, name: &str) -> String {
        c.pragma_query_value(None, name, |r| r.get(0)).unwrap()
    }
}
