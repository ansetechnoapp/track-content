//! Index SQLite FTS5 dédié aux milliers de templates, briques, playbooks et skills liés.
//!
//! Stocké hors Git dans `<templates-hub>/templates_catalog.db` afin de permettre
//! recherche instantanée (< 5 ms), pagination agent-first et rattachement Skill + Pêle-mêle
//! sans saturer le thread UI egui ni la fenêtre de contexte des agents.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{TemplateManifest, load_template_catalog};

pub const TEMPLATE_CATALOG_DB_VERSION: u32 = 1;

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
    pub supported_aspect_ratios: Vec<String>,
    pub skill_id: Option<String>,
    pub tone_tags: Vec<String>,
    pub intent_tags: Vec<String>,
    pub board_sha256: Option<String>,
    pub board_urls: Vec<String>,
    pub board_local_path: Option<String>,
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
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         CREATE TABLE IF NOT EXISTS templates (
             id TEXT PRIMARY KEY,
             version INTEGER NOT NULL,
             kind TEXT NOT NULL,
             category TEXT NOT NULL,
             name TEXT NOT NULL,
             description TEXT NOT NULL,
             duration_default INTEGER NOT NULL,
             duration_min INTEGER NOT NULL,
             duration_max INTEGER NOT NULL,
             supported_ratios_json TEXT NOT NULL,
             tone_tags_json TEXT NOT NULL,
             intent_tags_json TEXT NOT NULL,
             skill_id TEXT,
             board_sha256 TEXT,
             board_urls_json TEXT NOT NULL,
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
             updated_at_ms INTEGER NOT NULL
         );",
    )
    .map_err(|error| format!("Initialisation du schéma templates_catalog.db échouée : {error}"))?;
    if user_version < TEMPLATE_CATALOG_DB_VERSION {
        conn.execute_batch(&format!(
            "PRAGMA user_version = {TEMPLATE_CATALOG_DB_VERSION};"
        ))
        .map_err(|error| format!("Mise à jour version templates_catalog.db échouée : {error}"))?;
    }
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
    let db_path = hub.join("templates_catalog.db");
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
    let db_path = hub.join("templates_catalog.db");
    let manifests = load_template_catalog()?.visible_manifests();
    sync_manifests_into_db(&db_path, &hub, &manifests)
}

pub fn sync_manifests_into_db(
    db_path: &Path,
    hub_dir: &Path,
    manifests: &[TemplateManifest],
) -> Result<usize, String> {
    let mut conn = open_catalog_db_at(db_path)?;
    let tx = conn
        .transaction()
        .map_err(|error| format!("Transaction SQLite templates échouée : {error}"))?;
    tx.execute("DELETE FROM templates", [])
        .map_err(|error| format!("Nettoyage index templates échoué : {error}"))?;
    tx.execute("DELETE FROM templates_fts", [])
        .map_err(|error| format!("Nettoyage FTS5 templates échoué : {error}"))?;

    let skills_dir = hub_dir.join("skills");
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
                    "INSERT OR REPLACE INTO skills (skill_id, title, summary, markdown, rules_json, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![skill.skill_id, skill.title, skill.summary, skill.markdown, rules_json, ts],
                )
                .map_err(|error| format!("Indexation skill échouée : {error}"))?;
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
        let skill_summary = manifest
            .skill_id
            .as_deref()
            .and_then(|id| read_skill_from_hub_dir(hub_dir, id))
            .map(|skill| skill.summary)
            .unwrap_or_default();

        tx.execute(
            "INSERT INTO templates (
                id, version, kind, category, name, description,
                duration_default, duration_min, duration_max,
                supported_ratios_json, tone_tags_json, intent_tags_json,
                skill_id, board_sha256, board_urls_json, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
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
                ratios_json,
                tone_json,
                intent_json,
                manifest.skill_id,
                manifest.board_sha256,
                board_urls_json,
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

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens = raw
        .split(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"*", token.replace('"', "")))
        .collect::<Vec<_>>();
    (!tokens.is_empty()).then(|| tokens.join(" AND "))
}

pub fn search_catalog(
    query: Option<&str>,
    kind: Option<&str>,
    ratio: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<TemplateSearchResponse, String> {
    let hub = crate::worktree_runtime::templates_hub_dir()?;
    let db_path = hub.join("templates_catalog.db");
    let manifests = load_template_catalog()?.visible_manifests();
    let expected_ids = manifests
        .iter()
        .map(|manifest| manifest.id.clone())
        .collect::<std::collections::HashSet<_>>();
    // Réindexe aussi si le nombre reste identique mais que les membres visibles changent.
    let needs_sync = !db_path.is_file()
        || indexed_template_ids(&db_path).is_none_or(|indexed_ids| indexed_ids != expected_ids);
    if needs_sync {
        sync_manifests_into_db(&db_path, &hub, &manifests)?;
    }
    search_catalog_at(&db_path, query, kind, ratio, offset, limit)
}

fn indexed_template_ids(path: &Path) -> Option<std::collections::HashSet<String>> {
    let conn = open_catalog_db_at(path).ok()?;
    let mut statement = conn.prepare("SELECT id FROM templates").ok()?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .ok()?;
    rows.collect::<Result<std::collections::HashSet<_>, _>>()
        .ok()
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
    let fts_match = query.and_then(build_fts_query);

    let mut rows_out = Vec::new();
    let sql = if fts_match.is_some() {
        "SELECT t.id, t.version, t.kind, t.category, t.name, t.description,
                t.duration_default, t.duration_min, t.duration_max,
                t.supported_ratios_json, t.tone_tags_json, t.intent_tags_json,
                t.skill_id, t.board_sha256, t.board_urls_json
         FROM templates t
         JOIN templates_fts f ON t.id = f.id
         WHERE templates_fts MATCH ?1
         ORDER BY bm25(templates_fts), t.name ASC"
    } else {
        "SELECT id, version, kind, category, name, description,
                duration_default, duration_min, duration_max,
                supported_ratios_json, tone_tags_json, intent_tags_json,
                skill_id, board_sha256, board_urls_json
         FROM templates
         ORDER BY name ASC"
    };

    let mut stmt = conn
        .prepare(sql)
        .map_err(|error| format!("Préparation recherche templates échouée : {error}"))?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<TemplateCatalogHit> {
        let ratios_raw: String = row.get(9)?;
        let tone_raw: String = row.get(10)?;
        let intent_raw: String = row.get(11)?;
        let board_sha256: Option<String> = row.get(13)?;
        let board_urls_raw: String = row.get(14)?;
        let board_local_path = board_sha256
            .as_deref()
            .and_then(local_board_path_for_sha256)
            .map(|p| p.to_string_lossy().into_owned());
        Ok(TemplateCatalogHit {
            id: row.get(0)?,
            version: row.get(1)?,
            kind: row.get(2)?,
            category: row.get(3)?,
            name: row.get(4)?,
            description: row.get(5)?,
            duration_seconds_default: row.get(6)?,
            duration_seconds_range: [row.get(7)?, row.get(8)?],
            supported_aspect_ratios: serde_json::from_str(&ratios_raw).unwrap_or_default(),
            tone_tags: serde_json::from_str(&tone_raw).unwrap_or_default(),
            intent_tags: serde_json::from_str(&intent_raw).unwrap_or_default(),
            skill_id: row.get(12)?,
            board_sha256,
            board_urls: serde_json::from_str(&board_urls_raw).unwrap_or_default(),
            board_local_path,
        })
    };

    let iter = if let Some(fts) = fts_match.as_deref() {
        stmt.query_map(params![fts], map_row)
    } else {
        stmt.query_map([], map_row)
    }
    .map_err(|error| format!("Exécution recherche templates échouée : {error}"))?;

    for hit in iter {
        let hit = hit.map_err(|error| format!("Lecture résultat templates échouée : {error}"))?;
        if let Some(expected_kind) = kind.filter(|k| !k.trim().is_empty())
            && hit.kind != expected_kind
        {
            continue;
        }
        if let Some(expected_ratio) = ratio.filter(|r| !r.trim().is_empty())
            && !hit
                .supported_aspect_ratios
                .iter()
                .any(|r| r == expected_ratio)
        {
            continue;
        }
        rows_out.push(hit);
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

        let indexed = sync_manifests_into_db(&db_path, &hub_dir, &manifests).unwrap();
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
