//! Chromium owns bookmark CRUD. This module only caches its persisted tree,
//! diagnoses reads, and migrates the retired Sites list through the CEF API.
use crate::storage::Database;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
#[cfg(not(test))]
use std::thread;
#[cfg(not(test))]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{
    fs,
    path::Path,
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
};

const LEGACY_KEY: &str = "sites_favorites_v1";
const ARCHIVE_KEY: &str = "sites_favorites_v1_archive";
const MIGRATION_KEY: &str = "sites_browser_bookmarks_migration_v1";
pub const SITE_CONTENT_FOLDER_TITLE: &str = "site content";
const RETIRED_SITE_CONTENT_FOLDER_TITLE: &str = "Track Content";
#[cfg(not(test))]
const CACHE_KEY: &str = "sites_browser_bookmarks_cache_v1";
const STATUS_KEY: &str = "sites_browser_bookmarks_sync_status_v1";
#[cfg(not(test))]
const PROFILE_BOOKMARKS_PENDING: &str = "Favoris de la session d’origine : le fichier Chromium n’existe pas encore; ouvre le Navigateur pour initialiser ce profil.";
const MAX_FAVORITES: usize = 100;
const MAX_BOOKMARKS_FILE_BYTES: u64 = 16 * 1024 * 1024;
#[cfg(not(test))]
const READ_INTERVAL: Duration = Duration::from_secs(3);

static BOOKMARK_SNAPSHOT: OnceLock<Arc<RwLock<SyncSnapshot>>> = OnceLock::new();

fn shared_snapshot() -> Arc<RwLock<SyncSnapshot>> {
    Arc::clone(BOOKMARK_SNAPSHOT.get_or_init(|| {
        Arc::new(RwLock::new(SyncSnapshot {
            state: "unavailable",
            ..SyncSnapshot::default()
        }))
    }))
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct LegacyFavorite {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LegacySettings {
    schema_version: u32,
    favorites: Vec<LegacyFavorite>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg(not(test))]
struct PersistedCache {
    schema_version: u32,
    tree: Value,
    last_success_ms: i64,
}

#[derive(Clone, Debug, Default)]
pub struct SyncSnapshot {
    pub state: &'static str,
    pub tree: Option<Value>,
    pub last_success_ms: Option<i64>,
    pub last_error: Option<String>,
    pub node_count: usize,
}

#[derive(Debug)]
enum BookmarkReadError {
    ProfileInitializationPending,
    Recoverable(String),
}

impl SyncSnapshot {
    pub fn diagnostic_value(&self) -> Value {
        json!({
            "state": self.state,
            "last_success_ms": self.last_success_ms,
            "last_error": self.last_error,
            "node_count": self.node_count,
        })
    }
}

enum WorkerCommand {
    Retry,
    Stop,
}

/// Reads Chromium's delayed-on-disk bookmark model off the UI thread.
pub struct SyncController {
    shared: Arc<RwLock<SyncSnapshot>>,
    revision: Arc<AtomicU64>,
    commands: mpsc::Sender<WorkerCommand>,
}

impl Default for SyncController {
    fn default() -> Self {
        let shared = shared_snapshot();
        let revision = Arc::new(AtomicU64::new(0));
        let (commands, receiver) = mpsc::channel();

        #[cfg(not(test))]
        {
            let state = Arc::clone(&shared);
            let rev = Arc::clone(&revision);
            if let Err(error) = thread::Builder::new()
                .name("sites-bookmarks-sync".to_owned())
                .spawn(move || bookmark_reader(state, rev, receiver))
                && let Ok(mut snapshot) = shared.write() {
                    snapshot.last_error = Some(format!(
                        "Le lecteur des favoris du navigateur n’a pas démarré : {error}"
                    ));
                    revision.fetch_add(1, Ordering::Release);
                }
        }

        #[cfg(test)]
        drop(receiver);

        Self {
            shared,
            revision,
            commands,
        }
    }
}

impl SyncController {
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> SyncSnapshot {
        self.shared
            .read()
            .map(|state| state.clone())
            .unwrap_or_else(|_| SyncSnapshot {
                state: "stale",
                last_error: Some("Le cache des favoris est momentanément verrouillé.".into()),
                ..SyncSnapshot::default()
            })
    }

    pub fn retry(&self) {
        let _ = self.commands.send(WorkerCommand::Retry);
    }
}

impl Drop for SyncController {
    fn drop(&mut self) {
        let _ = self.commands.send(WorkerCommand::Stop);
    }
}

pub fn diagnostic_status() -> Value {
    let in_process = shared_snapshot()
        .read()
        .map(|snapshot| snapshot.diagnostic_value())
        .unwrap_or_else(|_| json!({"state":"stale","last_error":"Cache verrouillé"}));
    // `browser cdp` is also called by short-lived CLI processes while Desktop
    // owns the database. Opening the normal writable Database here runs schema
    // setup and can wait behind unrelated transactions. Read just these two
    // diagnostics without taking ownership of or modifying the database.
    let settings = crate::desktop_data::root()
        .map(|root| root.join("track-content.db"))
        .and_then(|path| {
            Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .map_err(|error| {
                format!("Ouverture en lecture seule des diagnostics impossible : {error}")
            })
        })
        .and_then(|connection| {
            connection
                .busy_timeout(std::time::Duration::from_millis(250))
                .map_err(|error| format!("Délai SQLite des diagnostics impossible : {error}"))?;
            let sync = read_diagnostic_setting(&connection, STATUS_KEY)?;
            let migration = read_diagnostic_setting(&connection, MIGRATION_KEY)?;
            Ok((sync, migration))
        });
    let (sync, migration) = match settings {
        Ok((sync, migration)) => {
            let sync = sync.unwrap_or(in_process);
            let migration = migration
                .and_then(|journal| serde_json::from_value::<MigrationJournal>(journal).ok())
                .map(|parsed| {
                    json!({
                        "state": parsed.state,
                        "transferred": parsed.next_index,
                        "total": parsed.total,
                        "error": parsed.error,
                    })
                })
                .unwrap_or_else(
                    || json!({"state":"not_started","transferred":0,"total":0,"error":null}),
                );
            (sync, migration)
        }
        Err(error) => (
            in_process,
            json!({"state":"unavailable","transferred":0,"total":0,"error":error}),
        ),
    };
    json!({"owner":"cef","manager_url":"chrome://bookmarks/","sync":sync,"migration":migration})
}

fn read_diagnostic_setting(connection: &Connection, key: &str) -> Result<Option<Value>, String> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value_json FROM app_settings WHERE setting_key=?1",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Lecture du diagnostic SQLite {key} impossible : {error}"))?;
    value
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|error| format!("Le diagnostic SQLite {key} est illisible : {error}"))
        })
        .transpose()
}

#[cfg(not(test))]
fn bookmark_reader(
    shared: Arc<RwLock<SyncSnapshot>>,
    revision: Arc<AtomicU64>,
    commands: mpsc::Receiver<WorkerCommand>,
) {
    let profile = crate::desktop_data::root().map(|root| root.join("cef-browser/profile"));
    let mut previous_tree: Option<Value> = match restore_cache() {
        Ok(Some(cache)) => {
            if let Ok(mut state) = shared.write() {
                state.state = "stale";
                state.node_count = bookmark_node_count(&cache.tree);
                state.tree = Some(cache.tree.clone());
                state.last_success_ms = Some(cache.last_success_ms);
                state.last_error = Some(
                    "Le cache local est conservé pendant la nouvelle lecture du profil CEF.".into(),
                );
                revision.fetch_add(1, Ordering::Release);
            }
            Some(cache.tree)
        }
        Ok(None) => None,
        Err(error) => {
            if let Ok(mut state) = shared.write() {
                state.last_error = Some(error);
                revision.fetch_add(1, Ordering::Release);
            }
            None
        }
    };
    let mut first = true;
    let mut stopped = false;
    let mut last_saved_status = String::new();
    let mut last_saved_at = Instant::now();

    while !stopped {
        let mut requested = first;
        let mut explicit_trigger = first;
        if !first {
            match commands.recv_timeout(READ_INTERVAL) {
                Ok(WorkerCommand::Retry) => {
                    requested = true;
                    explicit_trigger = true;
                }
                Ok(WorkerCommand::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    stopped = true;
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => requested = true,
            }
        }
        first = false;
        if !requested {
            continue;
        }

        if explicit_trigger
            && let Ok(mut state) = shared.write()
            && state.tree.is_none()
        {
            state.state = "reading";
            state.last_error = None;
            revision.fetch_add(1, Ordering::Release);
        }

        let result = profile
            .as_ref()
            .map_err(|error| BookmarkReadError::Recoverable(error.clone()))
            .and_then(|path| read_bookmarks_file(&path.join("Default/Bookmarks")));
        match result {
            Ok(tree) => {
                let now = unix_time_ms();
                let changed = previous_tree.as_ref() != Some(&tree);
                let should_persist = changed || previous_tree.is_none();
                if should_persist
                    && let Err(error) = persist_cache(&tree, now) {
                        if let Ok(mut state) = shared.write() {
                            state.state = if state.tree.is_some() {
                                "stale"
                            } else {
                                "unavailable"
                            };
                            state.last_error = Some(error);
                            revision.fetch_add(1, Ordering::Release);
                        }
                        continue;
                    }
                previous_tree = Some(tree.clone());
                if let Ok(mut state) = shared.write() {
                    let next_count = bookmark_node_count(&tree);
                    let content_changed = changed
                        || state.state != "synchronized"
                        || state.node_count != next_count
                        || state.last_error.is_some();
                    state.state = "synchronized";
                    state.node_count = next_count;
                    state.tree = Some(tree);
                    state.last_success_ms = Some(now);
                    state.last_error = None;
                    if content_changed {
                        revision.fetch_add(1, Ordering::Release);
                    }
                }
            }
            Err(error) => {
                if let Ok(mut state) = shared.write() {
                    let has_valid_snapshot = state.tree.is_some();
                    let next_state = if has_valid_snapshot {
                        "stale"
                    } else {
                        "unavailable"
                    };
                    let message = match error {
                        BookmarkReadError::ProfileInitializationPending => {
                            PROFILE_BOOKMARKS_PENDING.to_owned()
                        }
                        BookmarkReadError::Recoverable(message) => message,
                    };
                    let content_changed = state.state != next_state
                        || state.last_error.as_deref() != Some(message.as_str());
                    state.state = next_state;
                    state.last_error = Some(message);
                    if content_changed {
                        revision.fetch_add(1, Ordering::Release);
                    }
                }
            }
        }
        if let Ok(state) = shared.read() {
            let status_json = state.diagnostic_value();
            let signature = serde_json::to_string(&json!({
                "state": status_json["state"],
                "last_error": status_json["last_error"],
                "node_count": status_json["node_count"],
            }))
            .unwrap_or_default();
            if (signature != last_saved_status || last_saved_at.elapsed() >= Duration::from_secs(30))
                && let Ok(mut database) = Database::open()
                    && database.set_setting_value(STATUS_KEY, &status_json).is_ok()
                {
                    last_saved_status = signature;
                    last_saved_at = Instant::now();
                }
        }
    }
}

#[cfg(not(test))]
fn persist_cache(tree: &Value, last_success_ms: i64) -> Result<(), String> {
    let mut database = Database::open()?;
    database.set_setting_value(
        CACHE_KEY,
        &serde_json::to_value(PersistedCache {
            schema_version: 1,
            tree: tree.clone(),
            last_success_ms,
        })
        .map_err(|error| format!("Cache favoris illisible : {error}"))?,
    )
}

#[cfg(not(test))]
fn restore_cache() -> Result<Option<PersistedCache>, String> {
    let database = Database::open()?;
    let Some(value) = database.setting_value(CACHE_KEY)? else {
        return Ok(None);
    };
    let cache: PersistedCache = serde_json::from_value(value)
        .map_err(|error| format!("Cache des favoris Chromium illisible : {error}"))?;
    if cache.schema_version != 1 {
        return Err("Version du cache des favoris Chromium non prise en charge.".into());
    }
    validate_bookmarks_tree(&cache.tree)?;
    Ok(Some(cache))
}

fn read_bookmarks_file(path: &Path) -> Result<Value, BookmarkReadError> {
    let metadata = fs::metadata(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => BookmarkReadError::ProfileInitializationPending,
        _ => BookmarkReadError::Recoverable(format!(
            "Fichier des favoris CEF inaccessible : {error}"
        )),
    })?;
    if metadata.len() > MAX_BOOKMARKS_FILE_BYTES {
        return Err(BookmarkReadError::Recoverable(
            "Le fichier des favoris CEF dépasse 16 Mio; le dernier état valide est conservé."
                .into(),
        ));
    }
    let bytes = fs::read(path).map_err(|error| {
        BookmarkReadError::Recoverable(format!("Lecture des favoris CEF impossible : {error}"))
    })?;
    let document: Value = serde_json::from_slice(&bytes).map_err(|error| {
        BookmarkReadError::Recoverable(format!(
            "Le fichier des favoris CEF est illisible : {error}"
        ))
    })?;
    validate_bookmarks_tree(&document).map_err(BookmarkReadError::Recoverable)?;
    Ok(document)
}

fn validate_bookmarks_tree(document: &Value) -> Result<(), String> {
    let roots = document
        .get("roots")
        .and_then(Value::as_object)
        .ok_or_else(|| "Les favoris CEF ne contiennent pas de racines valides.".to_owned())?;
    for root_name in ["bookmark_bar", "other"] {
        let root = roots
            .get(root_name)
            .ok_or_else(|| format!("La racine CEF {root_name} est absente."))?;
        validate_node(root, true)?;
    }
    for root_name in ["synced", "mobile"] {
        if let Some(root) = roots.get(root_name) {
            validate_node(root, true)?;
        }
    }
    Ok(())
}

fn validate_node(node: &Value, root: bool) -> Result<(), String> {
    if node.get("id").and_then(Value::as_str).is_none()
        || node.get("name").and_then(Value::as_str).is_none()
    {
        return Err("Un favori CEF ne contient pas son identifiant ou son nom.".into());
    }
    if root || node.get("type").and_then(Value::as_str) == Some("folder") {
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .ok_or_else(|| "Un dossier de favoris CEF ne contient pas de liste.".to_owned())?;
        for child in children {
            validate_node(child, false)?;
        }
    } else if node.get("type").and_then(Value::as_str) == Some("url")
        && node.get("url").and_then(Value::as_str).is_some()
    {
    } else {
        return Err("Un élément du fichier des favoris CEF a un type invalide.".into());
    }
    Ok(())
}

fn bookmark_node_count(document: &Value) -> usize {
    fn count(node: &Value) -> usize {
        1 + node
            .get("children")
            .and_then(Value::as_array)
            .map(|children| children.iter().map(count).sum())
            .unwrap_or(0)
    }
    document
        .get("roots")
        .and_then(Value::as_object)
        .map(|roots| roots.values().map(count).sum())
        .unwrap_or(0)
}

/// Flattens Chromium's persisted bookmark tree into lightweight rail entries
/// (`{ id, title, url, folder }`), capped at `limit`, read-only and safe.
pub fn flatten_items(document: &Value, limit: usize) -> Vec<Value> {
    fn walk(node: &Value, folder: &str, out: &mut Vec<Value>, limit: usize) {
        if out.len() >= limit {
            return;
        }
        let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "url" {
            let Some(url) = node.get("url").and_then(Value::as_str).map(str::trim) else {
                return;
            };
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return;
            }
            let id = node
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("bm-{}", out.len()));
            let title = node
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(url);
            let mut item = json!({
                "id": id,
                "title": title,
                "url": url,
            });
            if !folder.is_empty() {
                item["folder"] = Value::String(folder.to_owned());
            }
            out.push(item);
            return;
        }
        let next_folder = node
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(folder);
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                walk(child, next_folder, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
    }

    let mut out = Vec::new();
    let Some(roots) = document.get("roots").and_then(Value::as_object) else {
        return out;
    };
    for root_name in ["bookmark_bar", "other", "synced", "mobile"] {
        if let Some(root) = roots.get(root_name) {
            walk(root, "", &mut out, limit);
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

#[cfg(not(test))]
fn unix_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct MigrationJournal {
    schema_version: u32,
    source_sha256: String,
    state: String,
    next_index: usize,
    total: usize,
    in_flight_index: Option<usize>,
    error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ImportRequest {
    pub request_id: String,
    pub title: String,
    pub url: String,
    pub occurrence: usize,
    pub folder_title: String,
}

#[derive(Default)]
pub struct LegacyMigration {
    checked: bool,
    favorites: Vec<LegacyFavorite>,
    source_sha256: String,
    journal: Option<MigrationJournal>,
    load_error: Option<String>,
}

#[derive(Debug)]
enum LegacyMigrationCommand {
    #[cfg(test)]
    Retry,
    NextImport,
    AcceptResult {
        command_id: u64,
        request_id: String,
        bookmark_id: Option<String>,
        error: Option<String>,
    },
    VerifyTree(Value),
    Stop,
}

fn try_send_legacy_command(
    sender: &mpsc::SyncSender<LegacyMigrationCommand>,
    command: LegacyMigrationCommand,
) -> Result<(), String> {
    sender.try_send(command).map_err(|error| match error {
        mpsc::TrySendError::Full(_) => {
            "La file de migration des favoris est pleine; réessaie au prochain cycle.".to_owned()
        }
        mpsc::TrySendError::Disconnected(_) => {
            "Le worker de migration des favoris s’est arrêté.".to_owned()
        }
    })
}

struct LegacyMigrationView {
    summary: Value,
    last_error: Option<String>,
}

pub struct LegacyMigrationController {
    shared: Arc<RwLock<LegacyMigrationView>>,
    revision: Arc<AtomicU64>,
    commands: Option<mpsc::SyncSender<LegacyMigrationCommand>>,
    import_results: mpsc::Receiver<Result<Option<ImportRequest>, String>>,
    accept_acks: mpsc::Receiver<(u64, Result<(), String>)>,
    worker: Option<std::thread::JoinHandle<()>>,
    next_command_id: u64,
    worker_restarted: bool,
}

impl Default for LegacyMigrationController {
    fn default() -> Self {
        let (result_sender, import_results) = mpsc::sync_channel(1);
        drop(result_sender);
        let (ack_sender, accept_acks) = mpsc::sync_channel(1);
        drop(ack_sender);
        Self {
            shared: Arc::new(RwLock::new(LegacyMigrationView {
                summary: json!({
                    "state":"not_started",
                    "transferred":0,
                    "total":0,
                    "error":null,
                }),
                last_error: None,
            })),
            revision: Arc::new(AtomicU64::new(0)),
            commands: None,
            import_results,
            accept_acks,
            worker: None,
            next_command_id: 1,
            worker_restarted: false,
        }
    }
}

impl LegacyMigrationController {
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn ensure_started(&mut self) -> Result<(), String> {
        if let Some(worker) = self.worker.as_ref()
            && !worker.is_finished()
        {
            return Ok(());
        }
        if let Some(worker) = self.worker.take() {
            self.worker_restarted = true;
            if worker.join().is_err() {
                self.set_last_error(
                    "Le worker de migration des favoris s’est arrêté de façon inattendue; redémarrage en cours.".to_owned(),
                );
            }
        }
        self.commands = None;
        let (commands, receiver) = mpsc::sync_channel(16);
        let (result_sender, import_results) = mpsc::sync_channel(1);
        let (ack_sender, accept_acks) = mpsc::sync_channel(1);
        let shared = Arc::clone(&self.shared);
        let revision = Arc::clone(&self.revision);
        let worker = std::thread::Builder::new()
            .name("sites-bookmark-migration".to_owned())
            .spawn(move || {
                legacy_migration_worker(shared, revision, receiver, result_sender, ack_sender)
            });
        match worker {
            Ok(handle) => {
                self.commands = Some(commands);
                self.import_results = import_results;
                self.accept_acks = accept_acks;
                self.worker = Some(handle);
                Ok(())
            }
            Err(error) => {
                self.set_last_error(format!(
                    "Le worker de migration des favoris n’a pas démarré : {error}"
                ));
                Err(error.to_string())
            }
        }
    }

    fn send(&self, command: LegacyMigrationCommand) -> Result<(), String> {
        let sender = self
            .commands
            .as_ref()
            .ok_or_else(|| "Le worker de migration des favoris n’est pas démarré.".to_owned())?;
        try_send_legacy_command(sender, command)
    }

    pub fn request_next_import(&self) -> Result<(), String> {
        self.send(LegacyMigrationCommand::NextImport)
    }

    pub fn accept_result(
        &mut self,
        request_id: &str,
        bookmark_id: Option<&str>,
        error: Option<&str>,
    ) -> Result<u64, String> {
        let command_id = self.next_command_id;
        self.send(LegacyMigrationCommand::AcceptResult {
            command_id,
            request_id: request_id.to_owned(),
            bookmark_id: bookmark_id.map(str::to_owned),
            error: error.map(str::to_owned),
        })
        .map(|()| {
            self.next_command_id = self.next_command_id.wrapping_add(1).max(1);
            command_id
        })
    }

    pub fn verify_persisted_tree(&self, tree: &Value) -> Result<(), String> {
        self.send(LegacyMigrationCommand::VerifyTree(tree.clone()))
    }

    pub fn take_import_result(
        &mut self,
    ) -> Result<Option<Result<Option<ImportRequest>, String>>, String> {
        match self.import_results.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Le worker de migration des favoris a fermé son canal de résultat.".to_owned())
            }
        }
    }

    #[allow(clippy::type_complexity)]
    pub fn take_accept_ack(&mut self) -> Result<Option<(u64, Result<(), String>)>, String> {
        match self.accept_acks.try_recv() {
            Ok(ack) => Ok(Some(ack)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(
                "Le worker de migration des favoris a fermé son canal de confirmation.".to_owned(),
            ),
        }
    }

    pub fn take_worker_restart_notice(&mut self) -> bool {
        std::mem::take(&mut self.worker_restarted)
    }

    pub fn summary(&self) -> Value {
        self.shared
            .read()
            .map(|view| view.summary.clone())
            .unwrap_or_else(|_| {
                json!({
                    "state":"needs_attention",
                    "transferred":0,
                    "total":0,
                    "error":"Le cache du transfert des favoris est momentanément verrouillé.",
                })
            })
    }

    fn set_last_error(&self, error: String) {
        if let Ok(mut view) = self.shared.write() {
            view.last_error = Some(error.clone());
            view.summary["error"] = Value::String(error);
            view.summary["state"] = Value::String("needs_attention".to_owned());
            self.revision.fetch_add(1, Ordering::Release);
        }
    }
}

impl Drop for LegacyMigrationController {
    fn drop(&mut self) {
        if let Some(commands) = &self.commands {
            let _ = commands.try_send(LegacyMigrationCommand::Stop);
        }
    }
}

fn publish_legacy_migration_view(
    shared: &RwLock<LegacyMigrationView>,
    revision: &AtomicU64,
    migration: &LegacyMigration,
    last_error: Option<String>,
) {
    if let Ok(mut view) = shared.write() {
        view.summary = migration.summary();
        if let Some(error) = last_error.as_ref() {
            view.summary["error"] = Value::String(error.clone());
        }
        view.last_error = last_error;
        revision.fetch_add(1, Ordering::Release);
    }
}

fn legacy_migration_worker(
    shared: Arc<RwLock<LegacyMigrationView>>,
    revision: Arc<AtomicU64>,
    commands: mpsc::Receiver<LegacyMigrationCommand>,
    import_results: mpsc::SyncSender<Result<Option<ImportRequest>, String>>,
    accept_acks: mpsc::SyncSender<(u64, Result<(), String>)>,
) {
    let mut migration = LegacyMigration::default();
    migration.ensure_loaded();
    publish_legacy_migration_view(&shared, &revision, &migration, None);

    while let Ok(command) = commands.recv() {
        let mut last_error = None;
        match command {
            #[cfg(test)]
            LegacyMigrationCommand::Retry => {
                if let Err(error) = migration.retry_checked() {
                    last_error = Some(error);
                }
                publish_legacy_migration_view(&shared, &revision, &migration, last_error);
            }
            LegacyMigrationCommand::NextImport => {
                let result = migration.next_import();
                last_error = result.as_ref().err().cloned();
                publish_legacy_migration_view(&shared, &revision, &migration, last_error);
                if let Err(error) = import_results.try_send(result) {
                    let error = match error {
                        mpsc::TrySendError::Full(_) => {
                            "Le résultat de migration n’a pas été pris; redemande le même request_id.".to_owned()
                        }
                        mpsc::TrySendError::Disconnected(_) => {
                            "Le canal de résultat de migration est fermé.".to_owned()
                        }
                    };
                    publish_legacy_migration_view(&shared, &revision, &migration, Some(error));
                }
            }
            LegacyMigrationCommand::AcceptResult {
                command_id,
                request_id,
                bookmark_id,
                error,
            } => {
                let result = migration.accept_result_checked(
                    &request_id,
                    bookmark_id.as_deref(),
                    error.as_deref(),
                );
                last_error = result.as_ref().err().cloned();
                publish_legacy_migration_view(&shared, &revision, &migration, last_error);
                let _ = accept_acks.send((command_id, result));
            }
            LegacyMigrationCommand::VerifyTree(tree) => {
                if let Err(error) = migration.verify_persisted_tree_checked(&tree) {
                    last_error = Some(error);
                }
                publish_legacy_migration_view(&shared, &revision, &migration, last_error);
            }
            LegacyMigrationCommand::Stop => break,
        }
    }
}

impl LegacyMigration {
    pub fn ensure_loaded(&mut self) {
        if self.checked {
            return;
        }
        self.checked = true;
        if let Err(error) = self.load_and_archive() {
            self.load_error = Some(error);
        }
    }

    fn load_and_archive(&mut self) -> Result<(), String> {
        let mut database = Database::open()?;
        let legacy = database.setting_value(LEGACY_KEY)?;
        let archived = database.setting_value(ARCHIVE_KEY)?;
        let has_archive = archived.is_some();
        let Some(value) = archived.clone().or(legacy) else {
            self.journal = Some(MigrationJournal {
                schema_version: 1,
                source_sha256: String::new(),
                state: "not_needed".into(),
                next_index: 0,
                total: 0,
                in_flight_index: None,
                error: None,
            });
            return Ok(());
        };

        if !has_archive {
            database.set_setting_value(ARCHIVE_KEY, &value)?;
        }
        let settings: LegacySettings = serde_json::from_value(value.clone())
            .map_err(|error| format!("L’ancienne liste des favoris est illisible : {error}"))?;
        if settings.schema_version != 1 {
            return Err(format!(
                "Version de l’ancienne liste des favoris non prise en charge : {}.",
                settings.schema_version
            ));
        }
        validate_legacy_favorites(&settings.favorites)?;
        self.favorites = settings.favorites;
        self.source_sha256 = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&value).unwrap_or_default())
        );
        if let Some(saved) = database.setting_value(MIGRATION_KEY)? {
            let journal: MigrationJournal = serde_json::from_value(saved)
                .map_err(|error| format!("Journal du transfert des favoris illisible : {error}"))?;
            if journal.schema_version != 1 || journal.source_sha256 != self.source_sha256 {
                return Err("Le journal de transfert ne correspond plus à la liste archivée; les données sont conservées pour intervention.".into());
            }
            validate_migration_journal(&journal, self.favorites.len())?;
            self.journal = Some(journal);
        } else {
            let journal = MigrationJournal {
                schema_version: 1,
                source_sha256: self.source_sha256.clone(),
                state: if self.favorites.is_empty() {
                    "complete"
                } else {
                    "running"
                }
                .into(),
                next_index: 0,
                total: self.favorites.len(),
                in_flight_index: None,
                error: None,
            };
            persist_journal(&mut database, &journal)?;
            self.journal = Some(journal);
        }
        Ok(())
    }

    pub fn state(&self) -> &'static str {
        if self.load_error.is_some() {
            return "needs_attention";
        }
        self.journal
            .as_ref()
            .map(|journal| match journal.state.as_str() {
                "not_needed" => "not_needed",
                "complete" => "complete",
                "verifying" => "verifying",
                "needs_attention" => "needs_attention",
                "running" => "running",
                _ => "needs_attention",
            })
            .unwrap_or("not_started")
    }

    pub fn summary(&self) -> Value {
        let journal = self.journal.as_ref();
        json!({
            "state": self.state(),
            "transferred": journal.map(|value| value.next_index).unwrap_or(0),
            "total": journal.map(|value| value.total).unwrap_or(self.favorites.len()),
            "error": self.load_error.clone().or_else(|| journal.and_then(|value| value.error.clone())),
        })
    }

    #[cfg(test)]
    fn retry_checked(&mut self) -> Result<(), String> {
        if self.load_error.is_some() {
            self.checked = false;
            self.load_error = None;
            self.journal = None;
            self.favorites.clear();
            self.source_sha256.clear();
        }
        if !self.checked {
            self.checked = true;
            if let Err(error) = self.load_and_archive() {
                self.load_error = Some(error.clone());
                return Err(error);
            }
        }
        if let Some(error) = &self.load_error {
            return Err(error.clone());
        }
        let Some(mut journal) = self.journal.clone() else {
            return Ok(());
        };
        if journal.state != "needs_attention" {
            return Ok(());
        }
        journal.state = "running".into();
        journal.error = None;
        self.save_journal(&journal)?;
        self.journal = Some(journal);
        self.load_error = None;
        Ok(())
    }

    pub fn next_import(&mut self) -> Result<Option<ImportRequest>, String> {
        self.ensure_loaded();
        if let Some(error) = &self.load_error {
            return Err(error.clone());
        }
        let Some(mut journal) = self.journal.clone() else {
            return Ok(None);
        };
        if journal.state != "running" {
            return Ok(None);
        }
        if journal.next_index >= self.favorites.len() {
            journal.state = "verifying".into();
            journal.in_flight_index = None;
            self.save_journal(&journal)?;
            self.journal = Some(journal);
            return Ok(None);
        }
        let index = journal.in_flight_index.unwrap_or(journal.next_index);
        if journal.in_flight_index.is_none() {
            journal.in_flight_index = Some(index);
            self.save_journal(&journal)?;
            self.journal = Some(journal.clone());
        }
        let favorite = &self.favorites[index];
        let occurrence = self.favorites[..index]
            .iter()
            .filter(|previous| previous.title == favorite.title && previous.url == favorite.url)
            .count();
        Ok(Some(ImportRequest {
            request_id: format!(
                "{}-{index}",
                &self.source_sha256[..24.min(self.source_sha256.len())]
            ),
            title: favorite.title.clone(),
            url: favorite.url.clone(),
            occurrence,
            folder_title: SITE_CONTENT_FOLDER_TITLE.to_owned(),
        }))
    }

    fn accept_result_checked(
        &mut self,
        request_id: &str,
        bookmark_id: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(error.clone());
        }
        let mut journal = self.journal.clone().ok_or_else(|| {
            "Le résultat Chromium ne peut pas être confirmé : le journal du transfert est indisponible."
                .to_owned()
        })?;
        let disposition = import_result_disposition(
            &journal,
            &self.source_sha256,
            self.favorites.len(),
            request_id,
        )?;
        let index = match disposition {
            ImportResultDisposition::AlreadyPersisted => return Ok(()),
            ImportResultDisposition::InFlight(index) => index,
        };
        if let Some(error) = error {
            journal.state = "needs_attention".into();
            journal.error = Some(format!("Transfert Chromium suspendu ({error})."));
        } else if bookmark_id.is_some_and(|id| !id.is_empty()) {
            journal.next_index = index.saturating_add(1);
            journal.in_flight_index = None;
            journal.error = None;
            if journal.next_index >= self.favorites.len() {
                journal.state = "verifying".into();
            }
        } else {
            journal.state = "needs_attention".into();
            journal.error = Some("Le navigateur n’a pas confirmé la création du favori.".into());
        }
        self.save_journal(&journal)?;
        self.journal = Some(journal);
        Ok(())
    }

    fn verify_persisted_tree_checked(&mut self, tree: &Value) -> Result<(), String> {
        let Some(mut journal) = self.journal.clone() else {
            return Ok(());
        };
        if journal.state != "verifying" || !contains_imported_sequence(tree, &self.favorites) {
            return Ok(());
        }
        journal.state = "complete".into();
        journal.error = None;
        self.save_journal(&journal)?;
        self.journal = Some(journal);
        Ok(())
    }

    fn save_journal(&self, journal: &MigrationJournal) -> Result<(), String> {
        let mut database = Database::open()?;
        persist_journal(&mut database, journal)
    }
}

fn persist_journal(database: &mut Database, journal: &MigrationJournal) -> Result<(), String> {
    database.set_setting_value(
        MIGRATION_KEY,
        &serde_json::to_value(journal)
            .map_err(|error| format!("Journal de transfert illisible : {error}"))?,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImportResultDisposition {
    AlreadyPersisted,
    InFlight(usize),
}

fn import_result_disposition(
    journal: &MigrationJournal,
    source_sha256: &str,
    favorites_len: usize,
    request_id: &str,
) -> Result<ImportResultDisposition, String> {
    validate_migration_journal(journal, favorites_len)?;
    if journal.source_sha256 != source_sha256 {
        return Err("Le journal du transfert ne correspond plus à la liste archivée.".into());
    }
    let index =
        import_request_index(request_id, source_sha256, favorites_len).ok_or_else(|| {
            "Le résultat Chromium référence une demande inconnue ou invalide.".to_owned()
        })?;
    if index < journal.next_index {
        return Ok(ImportResultDisposition::AlreadyPersisted);
    }
    if journal.in_flight_index == Some(index) {
        return Ok(ImportResultDisposition::InFlight(index));
    }
    Err("Le résultat Chromium ne correspond pas au favori actuellement en attente.".into())
}

fn import_request_index(
    request_id: &str,
    source_sha256: &str,
    favorites_len: usize,
) -> Option<usize> {
    let source_prefix = source_sha256.get(..24.min(source_sha256.len()))?;
    let index_text = request_id.strip_prefix(source_prefix)?.strip_prefix('-')?;
    let index = index_text.parse::<usize>().ok()?;
    if index_text != index.to_string() || index >= favorites_len {
        return None;
    }
    Some(index)
}

fn validate_migration_journal(
    journal: &MigrationJournal,
    favorites_len: usize,
) -> Result<(), String> {
    if journal.total != favorites_len || journal.next_index > favorites_len {
        return Err(
            "Le journal de transfert a des compteurs incohérents avec la liste archivée.".into(),
        );
    }
    let valid_in_flight = journal
        .in_flight_index
        .is_none_or(|index| index == journal.next_index && index < favorites_len);
    if !valid_in_flight {
        return Err("Le journal de transfert désigne un favori en cours qui n’existe pas.".into());
    }
    let valid_state = match journal.state.as_str() {
        "not_needed" => {
            favorites_len == 0 && journal.next_index == 0 && journal.in_flight_index.is_none()
        }
        "running" | "needs_attention" => true,
        "verifying" | "complete" => {
            journal.next_index == favorites_len && journal.in_flight_index.is_none()
        }
        _ => false,
    };
    if !valid_state {
        return Err(
            "Le journal de transfert contient un état ou une progression incompatible.".into(),
        );
    }
    Ok(())
}

fn validate_legacy_favorites(favorites: &[LegacyFavorite]) -> Result<(), String> {
    if favorites.len() > MAX_FAVORITES {
        return Err(format!(
            "L’ancienne liste dépasse la limite de {MAX_FAVORITES} favoris."
        ));
    }
    let mut ids = std::collections::HashSet::new();
    for favorite in favorites {
        if favorite.id.trim().is_empty() || !ids.insert(favorite.id.as_str()) {
            return Err("L’ancienne liste contient un identifiant vide ou dupliqué.".into());
        }
        if favorite.title.trim().is_empty()
            || favorite.title.chars().count() > 80
            || favorite.title.chars().any(char::is_control)
        {
            return Err("L’ancienne liste contient un nom de favori invalide.".into());
        }
        let normalized = normalize_navigation_url(&favorite.url)?.to_string();
        if normalized != favorite.url {
            return Err("L’ancienne liste contient une adresse non canonique.".into());
        }
    }
    Ok(())
}

fn contains_imported_sequence(tree: &Value, favorites: &[LegacyFavorite]) -> bool {
    if favorites.is_empty() {
        return true;
    }
    let Some(roots) = tree.get("roots").and_then(Value::as_object) else {
        return false;
    };
    ["other", "bookmark_bar"].iter().any(|root_name| {
        roots
            .get(*root_name)
            .and_then(|root| root.get("children"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|node| {
                node.get("type").and_then(Value::as_str) == Some("folder")
                    && node
                        .get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|name| {
                            name.eq_ignore_ascii_case(SITE_CONTENT_FOLDER_TITLE)
                                || name == RETIRED_SITE_CONTENT_FOLDER_TITLE
                        })
            })
            .filter_map(|folder| folder.get("children").and_then(Value::as_array))
            .any(|children| {
                let mut next = 0;
                for node in children {
                    if next < favorites.len()
                        && node.get("name").and_then(Value::as_str) == Some(&favorites[next].title)
                        && node.get("url").and_then(Value::as_str) == Some(&favorites[next].url)
                    {
                        next += 1;
                    }
                }
                next == favorites.len()
            })
    })
}

pub fn normalize_navigation_url(raw: &str) -> Result<url::Url, String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().any(char::is_control) {
        return Err("Saisis une adresse web HTTP ou HTTPS valide.".to_owned());
    }
    if raw.len() > 4096 {
        return Err("L’adresse web ne peut pas dépasser 4 096 octets.".to_owned());
    }
    let candidate = match url::Url::parse(raw) {
        Ok(parsed) if matches!(parsed.scheme(), "https" | "http") => raw.to_owned(),
        Ok(parsed) => {
            let host_port_shorthand = raw
                .split_once(':')
                .is_some_and(|(_, port)| port.starts_with(|c: char| c.is_ascii_digit()));
            if host_port_shorthand && parsed.host_str().is_none() {
                format!("https://{raw}")
            } else {
                return Err(
                    "Seules les adresses web HTTP et HTTPS sans identifiants intégrés sont acceptées."
                        .to_owned(),
                );
            }
        }
        Err(_) => format!("https://{raw}"),
    };
    let parsed = url::Url::parse(&candidate).map_err(|_| "Adresse web invalide.".to_owned())?;
    if !matches!(parsed.scheme(), "https" | "http")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(
            "Seules les adresses web HTTP et HTTPS sans identifiants intégrés sont acceptées."
                .to_owned(),
        );
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        json!({
            "version": 1,
            "roots": {
                "bookmark_bar": {"id":"1","type":"folder","name":"Bookmarks bar","children":[]},
                "other": {"id":"2","type":"folder","name":"Other bookmarks","children":[]},
                "synced": {"id":"3","type":"folder","name":"Mobile bookmarks","children":[]}
            }
        })
    }

    #[test]
    fn migration_command_queue_reports_full_and_disconnected_without_waiting() {
        let (sender, receiver) = mpsc::sync_channel(1);
        sender.try_send(LegacyMigrationCommand::Retry).unwrap();
        let error =
            try_send_legacy_command(&sender, LegacyMigrationCommand::NextImport).unwrap_err();
        assert!(error.contains("file de migration des favoris est pleine"));

        drop(receiver);
        let error = try_send_legacy_command(&sender, LegacyMigrationCommand::Stop).unwrap_err();
        assert!(error.contains("worker de migration des favoris s’est arrêté"));
    }

    #[test]
    fn migration_journal_rejects_unknown_states_and_invalid_progress() {
        let journal = |state: &str, next_index, total, in_flight_index| MigrationJournal {
            schema_version: 1,
            source_sha256: "source".into(),
            state: state.into(),
            next_index,
            total,
            in_flight_index,
            error: None,
        };
        assert!(validate_migration_journal(&journal("running", 0, 2, Some(0)), 2).is_ok());
        assert!(validate_migration_journal(&journal("complete", 1, 2, None), 2).is_err());
        assert!(validate_migration_journal(&journal("future_state", 0, 2, None), 2).is_err());
        assert!(validate_migration_journal(&journal("running", 0, 2, Some(2)), 2).is_err());
        assert!(validate_migration_journal(&journal("running", 3, 2, None), 2).is_err());
    }

    #[test]
    fn migration_result_is_acknowledged_only_when_durable_progress_proves_it() {
        let source_sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let journal = MigrationJournal {
            schema_version: 1,
            source_sha256: source_sha256.into(),
            state: "running".into(),
            next_index: 1,
            total: 2,
            in_flight_index: Some(1),
            error: None,
        };

        assert_eq!(
            import_result_disposition(
                &journal,
                source_sha256,
                2,
                &format!("{}-0", &source_sha256[..24])
            )
            .unwrap(),
            ImportResultDisposition::AlreadyPersisted
        );
        assert_eq!(
            import_result_disposition(
                &journal,
                source_sha256,
                2,
                &format!("{}-1", &source_sha256[..24])
            )
            .unwrap(),
            ImportResultDisposition::InFlight(1)
        );
        assert!(
            import_result_disposition(
                &journal,
                source_sha256,
                2,
                &format!("{}-2", &source_sha256[..24])
            )
            .is_err()
        );
        assert!(import_result_disposition(&journal, source_sha256, 2, "foreign-source-1").is_err());

        let mut migration = LegacyMigration {
            checked: true,
            source_sha256: source_sha256.into(),
            ..LegacyMigration::default()
        };
        assert!(
            migration
                .accept_result_checked("unknown-0", Some("bookmark-id"), None)
                .is_err()
        );
        migration.load_error = Some("Échec temporaire de lecture SQLite.".into());
        assert_eq!(
            migration
                .accept_result_checked("unknown-0", Some("bookmark-id"), None)
                .unwrap_err(),
            "Échec temporaire de lecture SQLite."
        );
    }

    #[test]
    fn reads_the_chromium_bookmarks_file_format_with_ordered_names() {
        let path = std::env::temp_dir().join(format!(
            "track-content-bookmarks-read-{}.json",
            uuid::Uuid::new_v4()
        ));
        let mut tree = fixture();
        tree["roots"]["other"]["children"] = json!([{
            "id":"4","type":"folder","name":"Track Content","children":[
                {"id":"5","type":"url","name":"First","url":"https://example.org/first"},
                {"id":"6","type":"url","name":"Second","url":"https://example.org/second"}
            ]
        }]);
        fs::write(&path, serde_json::to_vec(&tree).unwrap()).unwrap();
        let read = read_bookmarks_file(&path).unwrap();
        assert_eq!(read, tree);
        assert_eq!(bookmark_node_count(&read), 6);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn corrupt_bookmarks_file_is_rejected_without_a_partial_tree() {
        let path = std::env::temp_dir().join(format!(
            "track-content-bookmarks-corrupt-{}.json",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"{\"roots\":").unwrap();
        assert!(matches!(
            read_bookmarks_file(&path),
            Err(BookmarkReadError::Recoverable(message))
                if message.contains("Le fichier des favoris CEF est illisible")
        ));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn accepts_a_valid_intentionally_empty_browser_tree() {
        let tree = fixture();
        validate_bookmarks_tree(&tree).unwrap();
        assert_eq!(bookmark_node_count(&tree), 3);
    }

    #[test]
    fn rejects_missing_roots_and_malformed_nodes() {
        assert!(validate_bookmarks_tree(&json!({"roots":{}})).is_err());
        let mut tree = fixture();
        tree["roots"]["other"]["children"] = json!([{"id":"4","type":"folder","name":"bad"}]);
        assert!(validate_bookmarks_tree(&tree).is_err());
    }

    #[test]
    fn migration_verification_requires_the_ordered_imported_sequence() {
        let favorites = vec![
            LegacyFavorite {
                id: "a".into(),
                title: "One".into(),
                url: "https://example.org/".into(),
            },
            LegacyFavorite {
                id: "b".into(),
                title: "Two".into(),
                url: "https://example.net/".into(),
            },
        ];
        let mut tree = fixture();
        tree["roots"]["other"]["children"] = json!([{
            "id":"4","type":"folder","name":"Track Content","children":[
                {"id":"5","type":"url","name":"One","url":"https://example.org/"},
                {"id":"6","type":"url","name":"Two","url":"https://example.net/"}
            ]
        }]);
        assert!(contains_imported_sequence(&tree, &favorites));
        tree["roots"]["other"]["children"][0]["children"]
            .as_array_mut()
            .unwrap()
            .reverse();
        assert!(!contains_imported_sequence(&tree, &favorites));
    }

    #[test]
    fn accepts_local_host_shortcuts_and_rejects_unsafe_schemes() {
        assert!(normalize_navigation_url("localhost:3000").is_ok());
        assert!(normalize_navigation_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn flatten_items_extracts_nested_urls_and_respects_limit() {
        let mut tree = fixture();
        tree["roots"]["other"]["children"] = json!([{
            "id": "10",
            "type": "folder",
            "name": "site content",
            "children": [
                {"id": "11", "type": "url", "name": "Flow", "url": "https://flow.google.com/"},
                {"id": "12", "type": "url", "name": "Bad", "url": "javascript:alert(1)"},
                {"id": "13", "type": "url", "name": "Pixabay", "url": "https://pixabay.com/fr/"}
            ]
        }]);
        let all = super::flatten_items(&tree, 128);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0]["title"], "Flow");
        assert_eq!(all[0]["folder"], "site content");
        assert_eq!(all[1]["url"], "https://pixabay.com/fr/");
        let capped = super::flatten_items(&tree, 1);
        assert_eq!(capped.len(), 1);
    }
}
