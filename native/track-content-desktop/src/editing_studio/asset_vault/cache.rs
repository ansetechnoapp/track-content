//! Cache local partagé par tous les projets, adressé par empreinte SHA-256.
//!
//! Un actif est rangé sous `cache/<sha256>.<ext>`. Il peut être supprimé à tout moment : le
//! prochain usage le retélécharge. Les actifs utilisés par un projet sont épargnés par la purge.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::manifest::{is_valid_extension, is_valid_sha256, write_json_atomic};

pub const DEFAULT_MAX_CACHE_BYTES: u64 = 2_147_483_648;
const ORPHAN_PART_MAX_AGE_SEC: i64 = 24 * 3_600;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheIndexEntry {
    pub sha256: String,
    pub slug: String,
    pub extension: String,
    pub size_bytes: u64,
    pub downloaded_at_epoch_sec: i64,
    pub last_accessed_epoch_sec: i64,
}

impl CacheIndexEntry {
    fn file_name(&self) -> String {
        cache_file_name(&self.sha256, &self.extension)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CacheIndexFile {
    schema_version: u32,
    entries: Vec<CacheIndexEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultPruneResult {
    pub dry_run: bool,
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub freed_bytes: u64,
    pub evicted_count: usize,
    pub pinned_skipped_count: usize,
    pub orphans_removed: usize,
}

pub fn cache_file_name(sha256: &str, extension: &str) -> String {
    format!("{sha256}.{}", extension.to_ascii_lowercase())
}

/// `<sha256>.<ext>` valide, sinon `None` (fichiers `.part` compris).
fn parse_cache_file_name(name: &str) -> Option<(&str, &str)> {
    let (sha256, extension) = name.split_once('.')?;
    (is_valid_sha256(sha256) && is_valid_extension(extension) && extension != "part")
        .then_some((sha256, extension))
}

fn epoch_sec(time: std::io::Result<std::time::SystemTime>) -> i64 {
    time.ok()
        .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

/// Noms des actifs présents, sans rien créer ni modifier : utilisé par la recherche catalogue.
pub fn cached_file_names(root: &Path) -> HashSet<String> {
    std::fs::read_dir(root.join("cache"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| parse_cache_file_name(name).is_some())
        .collect()
}

pub struct VaultCacheStore {
    dir: PathBuf,
    index_path: PathBuf,
    entries: BTreeMap<String, CacheIndexEntry>,
}

impl VaultCacheStore {
    /// `root` est le dossier `asset-vault`. Un index absent ou abîmé est reconstruit depuis le disque.
    pub fn open_at(root: &Path) -> Self {
        let index_path = root.join("cache-index.json");
        let index: CacheIndexFile = std::fs::read(&index_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let entries = index
            .entries
            .into_iter()
            .filter(|entry| is_valid_sha256(&entry.sha256) && is_valid_extension(&entry.extension))
            .map(|entry| (entry.file_name(), entry))
            .collect();
        let mut store = Self {
            dir: root.join("cache"),
            index_path,
            entries,
        };
        store.reconcile();
        store
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries.values().map(|entry| entry.size_bytes).sum()
    }

    pub fn entries(&self) -> impl Iterator<Item = &CacheIndexEntry> {
        self.entries.values()
    }

    pub fn contains_sha256(&self, sha256: &str) -> bool {
        self.entries.values().any(|entry| entry.sha256 == sha256)
    }

    /// Aligne l'index sur le disque : oublie les fichiers disparus, adopte ceux qu'il ignore.
    fn reconcile(&mut self) {
        let mut on_disk = BTreeMap::new();
        for file in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let (Ok(name), Ok(metadata)) = (file.file_name().into_string(), file.metadata()) else {
                continue;
            };
            if metadata.is_file() && parse_cache_file_name(&name).is_some() {
                on_disk.insert(name, (metadata.len(), epoch_sec(metadata.modified())));
            }
        }
        self.entries.retain(|name, _| on_disk.contains_key(name));
        for (name, (size_bytes, modified)) in on_disk {
            if let Some(entry) = self.entries.get_mut(&name) {
                entry.size_bytes = size_bytes;
            } else if let Some((sha256, extension)) = parse_cache_file_name(&name) {
                let entry = CacheIndexEntry {
                    sha256: sha256.to_owned(),
                    slug: String::new(),
                    extension: extension.to_owned(),
                    size_bytes,
                    downloaded_at_epoch_sec: modified,
                    last_accessed_epoch_sec: modified,
                };
                self.entries.insert(name, entry);
            }
        }
    }

    fn save(&self) -> Result<(), String> {
        write_json_atomic(
            &self.index_path,
            &CacheIndexFile {
                schema_version: 1,
                entries: self.entries.values().cloned().collect(),
            },
        )
    }

    /// Chemin local si le fichier existe encore. Sinon l'entrée obsolète est retirée et l'appelant
    /// retélécharge l'actif.
    pub fn get_cached_path(
        &mut self,
        sha256: &str,
        extension: &str,
        now_epoch_sec: i64,
    ) -> Result<Option<PathBuf>, String> {
        let name = cache_file_name(sha256, extension);
        let path = self.dir.join(&name);
        if path.is_file() {
            self.touch(&name, now_epoch_sec);
            // La date d'accès n'est qu'un indice de purge : son échec ne bloque pas l'usage.
            let _ = self.save();
            return Ok(Some(path));
        }
        if self.entries.remove(&name).is_some() {
            self.save()?;
        }
        Ok(None)
    }

    fn touch(&mut self, name: &str, now_epoch_sec: i64) {
        if let Some(entry) = self.entries.get_mut(name) {
            entry.last_accessed_epoch_sec = entry.last_accessed_epoch_sec.max(now_epoch_sec);
        }
    }

    /// Enregistre un fichier déjà publié dans le dossier du cache.
    pub fn register(
        &mut self,
        sha256: &str,
        extension: &str,
        slug: &str,
        now_epoch_sec: i64,
    ) -> Result<(), String> {
        let name = cache_file_name(sha256, extension);
        let size_bytes = std::fs::metadata(self.dir.join(&name))
            .map_err(|error| format!("Actif absent du cache : {error}"))?
            .len();
        self.entries.insert(
            name,
            CacheIndexEntry {
                sha256: sha256.to_owned(),
                slug: slug.to_owned(),
                extension: extension.to_ascii_lowercase(),
                size_bytes,
                downloaded_at_epoch_sec: now_epoch_sec,
                last_accessed_epoch_sec: now_epoch_sec,
            },
        );
        self.save()
    }

    /// Évince les actifs les moins récemment utilisés jusqu'à repasser sous `max_bytes`.
    pub fn prune(
        &mut self,
        max_bytes: u64,
        pinned: &BTreeSet<String>,
        include_pinned: bool,
        dry_run: bool,
        now_epoch_sec: i64,
    ) -> Result<VaultPruneResult, String> {
        self.reconcile();
        let before_bytes = self.total_bytes();
        let mut result = VaultPruneResult {
            dry_run,
            before_bytes,
            after_bytes: before_bytes,
            orphans_removed: self.remove_orphan_parts(dry_run, now_epoch_sec),
            ..VaultPruneResult::default()
        };
        if before_bytes > max_bytes {
            let mut candidates: Vec<(i64, String, String)> = Vec::new();
            for (name, entry) in &self.entries {
                if include_pinned || !pinned.contains(&entry.sha256) {
                    let key = (entry.last_accessed_epoch_sec, entry.sha256.clone());
                    candidates.push((key.0, key.1, name.clone()));
                } else {
                    result.pinned_skipped_count += 1;
                }
            }
            candidates.sort();
            for (_, _, name) in candidates {
                if result.after_bytes <= max_bytes {
                    break;
                }
                // Un fichier ouvert (lecture en cours) refuse la suppression : il reste en place.
                if !dry_run && std::fs::remove_file(self.dir.join(&name)).is_err() {
                    continue;
                }
                let size = self.entries.get(&name).map_or(0, |entry| entry.size_bytes);
                if !dry_run {
                    self.entries.remove(&name);
                }
                result.after_bytes -= size;
                result.freed_bytes += size;
                result.evicted_count += 1;
            }
        }
        if !dry_run {
            self.save()?;
        }
        Ok(result)
    }

    fn remove_orphan_parts(&self, dry_run: bool, now_epoch_sec: i64) -> usize {
        std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|file| {
                let is_part = file.path().extension().is_some_and(|ext| ext == "part");
                let modified = epoch_sec(file.metadata().and_then(|meta| meta.modified()));
                is_part && now_epoch_sec - modified > ORPHAN_PART_MAX_AGE_SEC
            })
            .filter(|file| dry_run || std::fs::remove_file(file.path()).is_ok())
            .count()
    }
}

/// Empreintes citées par un contenu JSON à travers un chemin `asset-vault/cache/<sha256>`.
fn pinned_in_payload(payload: &str, out: &mut BTreeSet<String>) {
    let separators = ['\\', '/'];
    for (position, marker) in payload.match_indices("asset-vault") {
        let sha256 = payload[position + marker.len()..]
            .trim_start_matches(separators)
            .strip_prefix("cache")
            .map(|rest| rest.trim_start_matches(separators))
            .and_then(|rest| rest.get(..64))
            .filter(|value| is_valid_sha256(value));
        out.extend(sha256.map(str::to_owned));
    }
}

/// Empreintes utilisées par les compositions et sous-projets enregistrés, projets archivés compris.
/// Une erreur de lecture remonte : la purge doit alors s'abstenir plutôt que tout évincer.
pub fn collect_pinned_sha256s(
    conn: &Connection,
    project_id: Option<&str>,
) -> Result<BTreeSet<String>, String> {
    let fail = |error: rusqlite::Error| format!("Lecture des actifs épinglés impossible : {error}");
    let mut pinned = BTreeSet::new();
    for table in ["studio_compositions", "studio_subprojects"] {
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                [table],
                |row| row.get(0),
            )
            .map_err(fail)?;
        if !exists {
            continue;
        }
        let mut statement = conn
            .prepare(&format!(
                "SELECT payload_json FROM {table}
                 WHERE instr(payload_json, 'asset-vault') > 0
                   AND (?1 IS NULL OR project_id = ?1)"
            ))
            .map_err(fail)?;
        let rows = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(fail)?;
        for payload in rows {
            pinned_in_payload(&payload.map_err(fail)?, &mut pinned);
        }
    }
    Ok(pinned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn pinned_assets_are_read_from_compositions_and_subprojects() {
        let (used, nested) = ("a".repeat(64), "b".repeat(64));
        let conn = Connection::open_in_memory().unwrap();
        assert!(collect_pinned_sha256s(&conn, None).unwrap().is_empty());
        conn.execute_batch(
            "CREATE TABLE studio_compositions (project_id TEXT, payload_json TEXT NOT NULL);
             CREATE TABLE studio_subprojects (project_id TEXT, payload_json TEXT NOT NULL);",
        )
        .unwrap();
        let windows =
            json!({ "path": format!("C:\\d\\asset-vault\\cache\\{used}.wav") }).to_string();
        let unix = json!({ "path": format!("/d/asset-vault/cache/{nested}.png") }).to_string();
        conn.execute(
            "INSERT INTO studio_compositions VALUES ('p1', ?1)",
            [windows],
        )
        .unwrap();
        conn.execute("INSERT INTO studio_subprojects VALUES ('p2', ?1)", [unix])
            .unwrap();
        conn.execute(
            "INSERT INTO studio_compositions VALUES ('p3', '{\"path\":\"asset-vault/cache/é\"}')",
            [],
        )
        .unwrap();
        assert_eq!(
            collect_pinned_sha256s(&conn, None).unwrap(),
            BTreeSet::from([used.clone(), nested])
        );
        assert_eq!(
            collect_pinned_sha256s(&conn, Some("p1")).unwrap(),
            BTreeSet::from([used])
        );
    }
}
