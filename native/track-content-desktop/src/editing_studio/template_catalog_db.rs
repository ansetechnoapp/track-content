//! Index SQLite FTS5 dédié aux milliers de templates, briques, playbooks et skills liés.
//!
//! Stocké hors Git dans `<templates-hub>/templates_catalog.db` afin de permettre
//! recherche instantanée (< 5 ms), pagination agent-first et rattachement Skill + Pêle-mêle
//! sans saturer le thread UI egui ni la fenêtre de contexte des agents.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{TemplateCatalog, TemplateManifest, load_template_catalog};

pub const TEMPLATE_CATALOG_DB_VERSION: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TemplateCatalogHit {
    pub id: String,
    pub version: u32,
    pub kind: String,
    pub category: String,
    pub name: String,
    pub description: String,
    pub duration_seconds_default: u32,
    pub duration_seconds_range: [u32; 2],
    pub duration_us_default: i64,
    pub duration_us_range: [i64; 2],
    pub supported_aspect_ratios: Vec<String>,
    pub skill_id: Option<String>,
    pub skill_sha256: Option<String>,
    pub tone_tags: Vec<String>,
    pub intent_tags: Vec<String>,
    pub board_sha256: Option<String>,
    pub board_urls: Vec<String>,
    pub board_local_path: Option<String>,
    pub has_media_slots: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TemplateLinkedSkill {
    pub skill_id: String,
    pub title: String,
    pub summary: String,
    pub markdown: String,
    pub rules: Value,
    pub version: Option<String>,
    pub sha256: String,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TemplateSearchResponse {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub next_offset: Option<usize>,
    pub items: Vec<TemplateCatalogHit>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn templates_catalog_db_path() -> Result<PathBuf, String> {
    Ok(crate::worktree_runtime::templates_hub_dir()?.join("templates_catalog.db"))
}

pub fn local_board_path_for_sha256(sha256: &str) -> Option<PathBuf> {
    if sha256.len() < 8 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let hub = crate::worktree_runtime::templates_hub_dir().ok()?;
    let lower = sha256.to_ascii_lowercase();
    let candidate = hub
        .join("boards")
        .join(&lower[0..2])
        .join(&lower[2..4])
        .join(format!("{lower}.webp"));
    candidate.is_file().then_some(candidate)
}

fn open_catalog_db_at(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Impossible de créer le hub templates : {error}"))?;
    }
    let conn = Connection::open(path)
        .map_err(|error| format!("Impossible d’ouvrir templates_catalog.db : {error}"))?;
    let user_version: u32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| format!("Lecture version SQLite templates impossible : {error}"))?;
    if user_version > TEMPLATE_CATALOG_DB_VERSION {
        return Err(format!(
            "Version future de templates_catalog.db ({user_version}) non prise en charge."
        ));
    }
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
        .map_err(|error| format!("Configuration SQLite templates échouée : {error}"))?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|error| format!("Transaction SQLite templates échouée : {error}"))?;
    if user_version < TEMPLATE_CATALOG_DB_VERSION {
        tx.execute_batch(
            "DROP TABLE IF EXISTS templates_fts;
             DROP TABLE IF EXISTS templates;
             DROP TABLE IF EXISTS skills;",
        )
        .map_err(|error| format!("Migration du catalogue templates v{user_version} échouée : {error}"))?;
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS templates (
             id TEXT PRIMARY KEY,
             version INTEGER NOT NULL,
             kind TEXT NOT NULL,
             category TEXT NOT NULL,
             name TEXT NOT NULL,
             description TEXT NOT NULL,
             duration_default INTEGER NOT NULL,
             duration_min INTEGER NOT NULL,
             duration_max INTEGER NOT NULL,
             duration_us_default INTEGER NOT NULL,
             duration_us_min INTEGER NOT NULL,
             duration_us_max INTEGER NOT NULL,
             supported_ratios_json TEXT NOT NULL,
             tone_tags_json TEXT NOT NULL,
             intent_tags_json TEXT NOT NULL,
             skill_id TEXT,
             skill_sha256 TEXT,
             board_sha256 TEXT,
             board_urls_json TEXT NOT NULL,
             manifest_sha256 TEXT NOT NULL,
             has_media_slots INTEGER NOT NULL,
             is_playbook_member INTEGER NOT NULL DEFAULT 0,
             updated_at_ms INTEGER NOT NULL
         );
         CREATE VIRTUAL TABLE IF NOT EXISTS templates_fts USING fts5(
             id UNINDEXED,
             name,
             description,
             tone_tags,
             intent_tags,
             skill_summary
         );
         CREATE TABLE IF NOT EXISTS skills (
             skill_id TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             summary TEXT NOT NULL,
             markdown TEXT NOT NULL,
             rules_json TEXT NOT NULL,
             sha256 TEXT NOT NULL,
             updated_at_ms INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS catalog_meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )
    .map_err(|error| format!("Initialisation du schéma templates_catalog.db échouée : {error}"))?;
    if user_version < TEMPLATE_CATALOG_DB_VERSION {
        tx.execute_batch(&format!(
            "PRAGMA user_version = {TEMPLATE_CATALOG_DB_VERSION};"
        ))
        .map_err(|error| format!("Mise à jour version templates_catalog.db échouée : {error}"))?;
    }
    tx.commit()
        .map_err(|error| format!("Validation du schéma templates_catalog.db échouée : {error}"))?;
    Ok(conn)
}

fn skill_version(rules: &Value) -> Option<String> {
    rules
        .get("version")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            rules
                .get("version")
                .and_then(Value::as_u64)
                .map(|value| value.to_string())
        })
}

/// Stable SHA-256 over both linked-skill files: UTF-8 Markdown followed by canonical rules JSON.
/// Length framing keeps the two byte streams unambiguous; JSON whitespace/key order do not affect it.
fn linked_skill_sha256(markdown: &str, rules: &Value) -> String {
    let rules_bytes = serde_json::to_vec(rules).unwrap_or_else(|_| b"null".to_vec());
    let markdown_bytes = markdown.as_bytes();
    let mut hasher = Sha256::new();
    hasher.update(b"track-content-linked-skill-v1\0");
    hasher.update((markdown_bytes.len() as u64).to_be_bytes());
    hasher.update(markdown_bytes);
    hasher.update((rules_bytes.len() as u64).to_be_bytes());
    hasher.update(&rules_bytes);
    format!("{:x}", hasher.finalize())
}

fn canonical_manifest_sha256(manifest: &TemplateManifest) -> Result<String, String> {
    let bytes = serde_json::to_vec(manifest)
        .map_err(|error| format!("Sérialisation canonique du manifeste impossible : {error}"))?;
    let mut hasher = Sha256::new();
    hasher.update(b"track-content-template-manifest-v2\0");
    hasher.update(&bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

fn manifest_has_media_slots(manifest: &TemplateManifest) -> bool {
    manifest.timeline_recipe.clips.iter().any(|clip| {
        matches!(
            clip.kind,
            super::template_manifest::TemplateRecipeClipKind::Image
                | super::template_manifest::TemplateRecipeClipKind::Video
                | super::template_manifest::TemplateRecipeClipKind::Audio
        )
    })
}

fn read_skill_from_hub_dir(hub_dir: &Path, skill_id: &str) -> Option<TemplateLinkedSkill> {
    if skill_id.is_empty()
        || !skill_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return None;
    }
    let skills_dir = hub_dir.join("skills");
    let md_path = skills_dir.join(format!("{skill_id}.md"));
    let markdown = fs::read_to_string(&md_path).ok()?;
    let rules_path = skills_dir.join(format!("{skill_id}.rules.json"));
    let rules: Value = fs::read_to_string(&rules_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let title = markdown
        .lines()
        .find_map(|line| line.strip_prefix("# ").map(str::trim))
        .filter(|s| !s.is_empty())
        .unwrap_or(skill_id)
        .to_owned();
    let summary = rules
        .get("summary")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            markdown
                .lines()
                .find(|line| {
                    let trimmed = line.trim();
                    !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with("---")
                })
                .unwrap_or("")
                .chars()
                .take(240)
                .collect()
        });
    let version = skill_version(&rules);
    let sha256 = linked_skill_sha256(&markdown, &rules);
    Some(TemplateLinkedSkill {
        skill_id: skill_id.to_owned(),
        title,
        summary,
        markdown,
        rules,
        version,
        sha256,
        source: "hub_files".to_owned(),
    })
}

pub fn load_linked_skill(skill_id: &str) -> Result<Option<TemplateLinkedSkill>, String> {
    let hub = crate::worktree_runtime::templates_hub_dir()?;
    if let Some(skill) = read_skill_from_hub_dir(&hub, skill_id) {
        return Ok(Some(skill));
    }
    let db_path = templates_catalog_db_path()?;
    if !db_path.is_file() {
        return Ok(None);
    }
    let conn = open_catalog_db_at(&db_path)?;
    let row = conn
        .query_row(
            "SELECT skill_id, title, summary, markdown, rules_json FROM skills WHERE skill_id = ?1",
            params![skill_id],
            |row| {
                let rules_raw: String = row.get(4)?;
                let rules = serde_json::from_str(&rules_raw).unwrap_or(Value::Null);
                let markdown: String = row.get(3)?;
                let version = skill_version(&rules);
                let sha256 = linked_skill_sha256(&markdown, &rules);
                Ok(TemplateLinkedSkill {
                    skill_id: row.get(0)?,
                    title: row.get(1)?,
                    summary: row.get(2)?,
                    markdown,
                    version,
                    sha256,
                    rules,
                    source: "catalog_db".to_owned(),
                })
            },
        )
        .optional()
        .map_err(|error| format!("Lecture skill SQLite impossible : {error}"))?;
    Ok(row)
}

pub fn sync_catalog_index() -> Result<usize, String> {
    let hub = crate::worktree_runtime::templates_hub_dir()?;
    let db_path = templates_catalog_db_path()?;
    let catalog = load_template_catalog()?;
    let count = sync_manifests_into_db(&db_path, &hub, &catalog.manifests, &catalog.playbook_members)?;
    write_catalog_source_stamp(&db_path, &hub)?;
    Ok(count)
}

pub fn sync_manifests_into_db(
    db_path: &Path,
    hub_dir: &Path,
    manifests: &[TemplateManifest],
    playbook_members: &std::collections::HashSet<String>,
) -> Result<usize, String> {
    let mut conn = open_catalog_db_at(db_path)?;
    let tx = conn
        .transaction()
        .map_err(|error| format!("Transaction SQLite templates échouée : {error}"))?;
    tx.execute("DELETE FROM templates", [])
        .map_err(|error| format!("Nettoyage index templates échoué : {error}"))?;
    tx.execute("DELETE FROM templates_fts", [])
        .map_err(|error| format!("Nettoyage FTS5 templates échoué : {error}"))?;
    tx.execute("DELETE FROM skills", [])
        .map_err(|error| format!("Nettoyage des skills liés échoué : {error}"))?;

    let skills_dir = hub_dir.join("skills");
    let mut linked_skills = HashMap::new();
    if let Ok(entries) = fs::read_dir(&skills_dir) {
        let ts = now_ms();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("md")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && let Some(skill) = read_skill_from_hub_dir(hub_dir, stem)
            {
                let rules_json =
                    serde_json::to_string(&skill.rules).unwrap_or_else(|_| "{}".into());
                tx.execute(
                    "INSERT OR REPLACE INTO skills (skill_id, title, summary, markdown, rules_json, sha256, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        skill.skill_id,
                        skill.title,
                        skill.summary,
                        skill.markdown,
                        rules_json,
                        skill.sha256,
                        ts
                    ],
                )
                .map_err(|error| format!("Indexation skill échouée : {error}"))?;
                linked_skills.insert(skill.skill_id.clone(), skill);
            }
        }
    }

    let ts = now_ms();
    for manifest in manifests {
        let kind = manifest.kind.as_deref().unwrap_or("scene");
        let ratios_json =
            serde_json::to_string(&manifest.supported_aspect_ratios).unwrap_or_default();
        let tone_json = serde_json::to_string(&manifest.tone_tags).unwrap_or_default();
        let intent_json = serde_json::to_string(&manifest.intent_tags).unwrap_or_default();
        let mut searchable_intents = manifest.intent_tags.clone();
        for beat in &manifest.beat_markers {
            searchable_intents.push(beat.id.clone());
            searchable_intents.push(beat.label.clone());
        }
        let board_urls_json = serde_json::to_string(&manifest.board_urls).unwrap_or_default();
        let manifest_sha256 = canonical_manifest_sha256(manifest)?;
        let linked_skill = manifest
            .skill_id
            .as_deref()
            .and_then(|id| linked_skills.get(id));
        let skill_sha256 = linked_skill
            .map(|skill| skill.sha256.clone())
            .or_else(|| manifest.skill_sha256.clone());
        let skill_summary = linked_skill
            .map(|skill| skill.summary.clone())
            .unwrap_or_default();
        let has_media_slots = manifest_has_media_slots(manifest);
        let is_playbook_member = playbook_members.contains(&manifest.id);

        tx.execute(
            "INSERT INTO templates (
                id, version, kind, category, name, description,
                duration_default, duration_min, duration_max,
                duration_us_default, duration_us_min, duration_us_max,
                supported_ratios_json, tone_tags_json, intent_tags_json,
                skill_id, skill_sha256, board_sha256, board_urls_json,
                manifest_sha256, has_media_slots, is_playbook_member, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            params![
                manifest.id,
                manifest.version,
                kind,
                manifest.category,
                manifest.name,
                manifest.description,
                manifest.duration_seconds_default,
                manifest.duration_seconds_range[0],
                manifest.duration_seconds_range[1],
                manifest.default_duration_us(),
                manifest.duration_range_us()[0],
                manifest.duration_range_us()[1],
                ratios_json,
                tone_json,
                intent_json,
                manifest.skill_id,
                skill_sha256,
                manifest.board_sha256,
                board_urls_json,
                manifest_sha256,
                has_media_slots,
                is_playbook_member,
                ts,
            ],
        )
        .map_err(|error| format!("Insertion index template échouée : {error}"))?;

        tx.execute(
            "INSERT INTO templates_fts (id, name, description, tone_tags, intent_tags, skill_summary)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                manifest.id,
                manifest.name,
                manifest.description,
                manifest.tone_tags.join(" "),
                searchable_intents.join(" "),
                skill_summary,
            ],
        )
        .map_err(|error| format!("Insertion FTS5 template échouée : {error}"))?;
    }
    tx.commit()
        .map_err(|error| format!("Validation transaction SQLite templates échouée : {error}"))?;
    Ok(manifests.len())
}

fn fts_tokens(raw: &str) -> Vec<String> {
    raw.split(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"*", token.replace('"', "")))
        .collect()
}

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens = fts_tokens(raw);
    (!tokens.is_empty()).then(|| tokens.join(" AND "))
}

fn build_fts_or_query(raw: &str) -> Option<String> {
    let tokens = fts_tokens(raw);
    (!tokens.is_empty()).then(|| tokens.join(" OR "))
}

fn expected_fingerprints(
    hub_dir: &Path,
    manifests: &[TemplateManifest],
) -> Result<HashMap<String, (u32, String, Option<String>)>, String> {
    let mut expected = HashMap::with_capacity(manifests.len());
    for manifest in manifests {
        let skill_sha256 = manifest
            .skill_id
            .as_deref()
            .and_then(|id| read_skill_from_hub_dir(hub_dir, id))
            .map(|skill| skill.sha256)
            .or_else(|| manifest.skill_sha256.clone());
        expected.insert(
            manifest.id.clone(),
            (
                manifest.version,
                canonical_manifest_sha256(manifest)?,
                skill_sha256,
            ),
        );
    }
    Ok(expected)
}

fn indexed_fingerprints(
    path: &Path,
) -> Result<HashMap<String, (u32, String, Option<String>)>, String> {
    let conn = open_catalog_db_at(path)?;
    let mut statement = conn
        .prepare("SELECT id, version, manifest_sha256, skill_sha256 FROM templates")
        .map_err(|error| format!("Lecture des empreintes templates impossible : {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (
                    row.get::<_, u32>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ),
            ))
        })
        .map_err(|error| format!("Lecture des empreintes templates impossible : {error}"))?;
    rows.collect::<Result<HashMap<_, _>, _>>()
        .map_err(|error| format!("Collecte des empreintes templates impossible : {error}"))
}

fn ensure_manifests_indexed_at(
    db_path: &Path,
    hub_dir: &Path,
    manifests: &[TemplateManifest],
    playbook_members: &std::collections::HashSet<String>,
) -> Result<bool, String> {
    let expected = expected_fingerprints(hub_dir, manifests)?;
    let current = if db_path.is_file() {
        Some(indexed_fingerprints(db_path)?)
    } else {
        None
    };
    if current.as_ref() == Some(&expected) {
        return Ok(false);
    }
    sync_manifests_into_db(db_path, hub_dir, manifests, playbook_members)?;
    Ok(true)
}

fn stamp_directory(hasher: &mut Sha256, dir: &Path, prefix: &str, depth: usize) {
    if depth > 5 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths = entries
        .flatten()
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        let relative = path
            .strip_prefix(dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            stamp_directory(hasher, &path, &format!("{prefix}/{relative}"), depth + 1);
            continue;
        }
        let Ok(metadata) = path.metadata() else {
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos());
        hasher.update(format!("{prefix}/{relative}\0{}\0{modified}\0", metadata.len()).as_bytes());
    }
}

fn catalog_source_stamp(hub_dir: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"track-content-template-catalog-source-v2\0");
    for directory in ["manifests", "bricks", "playbooks", "skills"] {
        stamp_directory(&mut hasher, &hub_dir.join(directory), directory, 0);
    }
    if let Some(custom_dir) = super::template_manifest::custom_templates_dir() {
        stamp_directory(&mut hasher, &custom_dir, "custom-templates", 0);
    }
    format!("{:x}", hasher.finalize())
}

fn write_catalog_source_stamp(db_path: &Path, hub_dir: &Path) -> Result<(), String> {
    let conn = open_catalog_db_at(db_path)?;
    conn.execute(
        "INSERT OR REPLACE INTO catalog_meta (key, value) VALUES ('source_stamp', ?1)",
        params![catalog_source_stamp(hub_dir)],
    )
    .map_err(|error| format!("Écriture de l’empreinte source du catalogue échouée : {error}"))?;
    Ok(())
}

pub(crate) fn refresh_catalog_if_needed(force: bool) -> Result<Option<TemplateCatalog>, String> {
    let hub = crate::worktree_runtime::templates_hub_dir()?;
    let db_path = templates_catalog_db_path()?;
    if !force && db_path.is_file() {
        let conn = open_catalog_db_at(&db_path)?;
        let stored_stamp = conn
            .query_row(
                "SELECT value FROM catalog_meta WHERE key = 'source_stamp'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| {
                format!("Lecture de l’empreinte source du catalogue échouée : {error}")
            })?;
        if stored_stamp.as_deref() == Some(catalog_source_stamp(&hub).as_str()) {
            return Ok(None);
        }
    }
    let catalog = load_template_catalog()?;
    ensure_manifests_indexed_at(&db_path, &hub, &catalog.manifests, &catalog.playbook_members)?;
    write_catalog_source_stamp(&db_path, &hub)?;
    Ok(Some(catalog))
}

pub fn search_catalog(
    query: Option<&str>,
    kind: Option<&str>,
    ratio: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<TemplateSearchResponse, String> {
    refresh_catalog_if_needed(false)?;
    let db_path = templates_catalog_db_path()?;
    search_catalog_at(&db_path, query, kind, ratio, offset, limit)
}

pub fn search_catalog_at(
    db_path: &Path,
    query: Option<&str>,
    kind: Option<&str>,
    ratio: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<TemplateSearchResponse, String> {
    let conn = open_catalog_db_at(db_path)?;
    let clamped_limit = limit.clamp(1, 50);
    let collect_hits = |fts_match: Option<&str>| -> Result<Vec<TemplateCatalogHit>, String> {
        let sql = if fts_match.is_some() {
            "SELECT t.id, t.version, t.kind, t.category, t.name, t.description,
                    t.duration_default, t.duration_min, t.duration_max,
                    t.duration_us_default, t.duration_us_min, t.duration_us_max,
                    t.supported_ratios_json, t.tone_tags_json, t.intent_tags_json,
                    t.skill_id, t.skill_sha256, t.board_sha256, t.board_urls_json,
                    t.has_media_slots
             FROM templates t
             JOIN templates_fts f ON t.id = f.id
             WHERE templates_fts MATCH ?1
             ORDER BY bm25(templates_fts), t.name ASC"
        } else {
            "SELECT id, version, kind, category, name, description,
                    duration_default, duration_min, duration_max,
                    duration_us_default, duration_us_min, duration_us_max,
                    supported_ratios_json, tone_tags_json, intent_tags_json,
                    skill_id, skill_sha256, board_sha256, board_urls_json,
                    has_media_slots
             FROM templates
             WHERE is_playbook_member = 0
             ORDER BY name ASC"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|error| format!("Préparation recherche templates échouée : {error}"))?;
        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<TemplateCatalogHit> {
            let ratios_raw: String = row.get(12)?;
            let tone_raw: String = row.get(13)?;
            let intent_raw: String = row.get(14)?;
            let board_sha256: Option<String> = row.get(17)?;
            let board_urls_raw: String = row.get(18)?;
            let board_local_path = board_sha256
                .as_deref()
                .and_then(local_board_path_for_sha256)
                .map(|path| path.to_string_lossy().into_owned());
            Ok(TemplateCatalogHit {
                id: row.get(0)?,
                version: row.get(1)?,
                kind: row.get(2)?,
                category: row.get(3)?,
                name: row.get(4)?,
                description: row.get(5)?,
                duration_seconds_default: row.get(6)?,
                duration_seconds_range: [row.get(7)?, row.get(8)?],
                duration_us_default: row.get(9)?,
                duration_us_range: [row.get(10)?, row.get(11)?],
                supported_aspect_ratios: serde_json::from_str(&ratios_raw).unwrap_or_default(),
                skill_id: row.get(15)?,
                skill_sha256: row.get(16)?,
                tone_tags: serde_json::from_str(&tone_raw).unwrap_or_default(),
                intent_tags: serde_json::from_str(&intent_raw).unwrap_or_default(),
                board_sha256,
                board_urls: serde_json::from_str(&board_urls_raw).unwrap_or_default(),
                board_local_path,
                has_media_slots: row.get::<_, i64>(19)? != 0,
            })
        };
        let iter = if let Some(fts_match) = fts_match {
            stmt.query_map(params![fts_match], map_row)
        } else {
            stmt.query_map([], map_row)
        }
        .map_err(|error| format!("Exécution recherche templates échouée : {error}"))?;
        let mut hits = Vec::new();
        for hit in iter {
            let hit =
                hit.map_err(|error| format!("Lecture résultat templates échouée : {error}"))?;
            if let Some(expected_kind) = kind.filter(|value| !value.trim().is_empty())
                && hit.kind != expected_kind
            {
                continue;
            }
            if let Some(expected_ratio) = ratio.filter(|value| !value.trim().is_empty())
                && !hit
                    .supported_aspect_ratios
                    .iter()
                    .any(|value| value == expected_ratio)
            {
                continue;
            }
            hits.push(hit);
        }
        Ok(hits)
    };

    let strict_query = query.and_then(build_fts_query);
    let mut rows_out = collect_hits(strict_query.as_deref())?;
    if rows_out.is_empty()
        && query.is_some_and(|raw| fts_tokens(raw).len() >= 2)
        && let Some(or_query) = query.and_then(build_fts_or_query)
    {
        rows_out = collect_hits(Some(&or_query))?;
    }
    let total = rows_out.len();
    let page_items = rows_out
        .into_iter()
        .skip(offset)
        .take(clamped_limit)
        .collect::<Vec<_>>();
    let next_offset = (offset + page_items.len() < total).then_some(offset + page_items.len());
    Ok(TemplateSearchResponse {
        total,
        offset,
        limit: clamped_limit,
        next_offset,
        items: page_items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::bundled_manifests;

    #[test]
    fn linked_skill_digest_covers_markdown_and_canonical_rules() {
        let rules_a = serde_json::json!({ "version": "1.2.0", "summary": "Guide" });
        let rules_b: Value =
            serde_json::from_str(r#"{ "summary":"Guide", "version":"1.2.0" }"#).unwrap();
        let digest = linked_skill_sha256("# Skill\n", &rules_a);
        assert_eq!(digest, linked_skill_sha256("# Skill\n", &rules_b));
        assert_ne!(digest, linked_skill_sha256("# Skill changed\n", &rules_a));
        assert_ne!(
            digest,
            linked_skill_sha256("# Skill\n", &serde_json::json!({ "version": "1.2.1" }))
        );
        assert_eq!(skill_version(&rules_a).as_deref(), Some("1.2.0"));
    }

    #[test]
    fn migration_from_schema_v1_rebuilds_cleanly_to_v2() {
        let temp_dir =
            std::env::temp_dir().join(format!("track-content-tpl-v1-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("templates_catalog.db");
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE templates (id TEXT PRIMARY KEY);
             CREATE TABLE skills (skill_id TEXT PRIMARY KEY);
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(conn);

        let conn = open_catalog_db_at(&db_path).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, TEMPLATE_CATALOG_DB_VERSION);
        let mut statement = conn.prepare("PRAGMA table_info(templates)").unwrap();
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(columns.contains(&"manifest_sha256".to_owned()));
        assert!(columns.contains(&"duration_us_default".to_owned()));
        drop(statement);
        drop(conn);
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn sync_detects_version_bump_and_skill_edit_for_same_template_id() {
        let temp_dir =
            std::env::temp_dir().join(format!("track-content-tpl-sync-{}", uuid::Uuid::new_v4()));
        let hub_dir = temp_dir.join("hub");
        fs::create_dir_all(hub_dir.join("skills")).unwrap();
        let skill_path = hub_dir.join("skills").join("linked.md");
        fs::write(&skill_path, "# Linked skill\nVersion originale").unwrap();
        fs::write(
            hub_dir.join("skills").join("linked.rules.json"),
            r#"{ "version":"1", "summary":"Original" }"#,
        )
        .unwrap();
        let db_path = hub_dir.join("templates_catalog.db");
        let mut manifest = bundled_manifests().unwrap().remove(0);
        manifest.skill_id = Some("linked".into());
        let empty_members = std::collections::HashSet::new();
        assert!(
            ensure_manifests_indexed_at(&db_path, &hub_dir, std::slice::from_ref(&manifest), &empty_members)
                .unwrap()
        );
        let first = indexed_fingerprints(&db_path).unwrap();

        manifest.version += 1;
        assert!(
            ensure_manifests_indexed_at(&db_path, &hub_dir, std::slice::from_ref(&manifest), &empty_members)
                .unwrap()
        );
        let second = indexed_fingerprints(&db_path).unwrap();
        assert_ne!(first[&manifest.id].0, second[&manifest.id].0);

        fs::write(&skill_path, "# Linked skill\nVersion modifiée").unwrap();
        assert!(
            ensure_manifests_indexed_at(&db_path, &hub_dir, std::slice::from_ref(&manifest), &empty_members)
                .unwrap()
        );
        let third = indexed_fingerprints(&db_path).unwrap();
        assert_ne!(second[&manifest.id].2, third[&manifest.id].2);

        fs::write(
            hub_dir.join("skills").join("linked.rules.json"),
            r#"{ "summary":"Original", "version":"1" }"#,
        )
        .unwrap();
        assert!(
            !ensure_manifests_indexed_at(&db_path, &hub_dir, std::slice::from_ref(&manifest), &empty_members)
                .unwrap()
        );
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn fts5_falls_back_to_or_query_when_strict_and_returns_empty() {
        let temp_dir =
            std::env::temp_dir().join(format!("track-content-tpl-or-{}", uuid::Uuid::new_v4()));
        let hub_dir = temp_dir.join("hub");
        fs::create_dir_all(&hub_dir).unwrap();
        let db_path = hub_dir.join("templates_catalog.db");
        let mut manifests = bundled_manifests().unwrap();
        let mut alpha = manifests.remove(0);
        alpha.id = "or-alpha".into();
        alpha.name = "Alpha unique".into();
        alpha.description = "Premier résultat".into();
        let mut beta = manifests.remove(0);
        beta.id = "or-beta".into();
        beta.name = "Beta unique".into();
        beta.description = "Second résultat".into();
        let empty_members = std::collections::HashSet::new();
        sync_manifests_into_db(&db_path, &hub_dir, &[alpha, beta], &empty_members).unwrap();

        assert_eq!(
            build_fts_query("alpha beta").as_deref(),
            Some("\"alpha\"* AND \"beta\"*")
        );
        assert_eq!(
            build_fts_or_query("alpha beta").as_deref(),
            Some("\"alpha\"* OR \"beta\"*")
        );
        let fallback = search_catalog_at(&db_path, Some("alpha beta"), None, None, 0, 10).unwrap();
        assert_eq!(fallback.total, 2);
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn fts5_indexes_and_searches_thousands_style_templates_with_pagination() {
        let temp_dir =
            std::env::temp_dir().join(format!("track-content-tpl-fts-{}", uuid::Uuid::new_v4()));
        let hub_dir = temp_dir.join("hub");
        fs::create_dir_all(hub_dir.join("skills")).unwrap();
        fs::write(
            hub_dir.join("skills").join("fable-tech.md"),
            "# Fable Kinetic Tech\nRythme nerveux 1.8s par beat pour demos dev.",
        )
        .unwrap();
        let db_path = hub_dir.join("templates_catalog.db");

        let mut manifests = bundled_manifests().unwrap();
        if let Some(first) = manifests.first_mut() {
            first.skill_id = Some("fable-tech".to_owned());
            first.tone_tags = vec!["nervous".into(), "tech".into()];
            first.intent_tags = vec!["migration".into(), "benchmark".into()];
        }

        let empty_members = std::collections::HashSet::new();
        let indexed = sync_manifests_into_db(&db_path, &hub_dir, &manifests, &empty_members).unwrap();
        assert_eq!(indexed, manifests.len());

        let hit = search_catalog_at(&db_path, Some("nervous"), None, Some("16:9"), 0, 5).unwrap();
        assert_eq!(hit.total, 1);
        assert_eq!(hit.items[0].skill_id.as_deref(), Some("fable-tech"));

        let page1 = search_catalog_at(&db_path, None, None, None, 0, 3).unwrap();
        assert_eq!(page1.items.len(), 3);
        assert_eq!(page1.next_offset, Some(3));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
