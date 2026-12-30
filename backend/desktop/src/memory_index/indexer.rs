//! Indexeur incrémental reconstructible sur les 4 SSOT réelles (+ `verified-facts.jsonl`).
//!
//! Ne lit que les sources canoniques existantes (tolérant aux tables absentes sur fixtures).

use super::store::{MemoryIndexStore, UpsertOutcome};
use super::verified_facts::read_verified_facts;
use super::{MemoryCollection, MemoryDocInput, MemoryRebuildReport};
use crate::editing_studio::StudioStore;
use crate::storage::Database;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Instant;

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get::<_, bool>(0),
    )
    .unwrap_or(false)
}

/// Reconstruit/met à jour incrémentalement `memory_index.db` depuis `track-content.db` + disque.
pub fn rebuild_incremental(mem_store: &mut MemoryIndexStore) -> Result<MemoryRebuildReport, String> {
    let started = Instant::now();
    let mut report = MemoryRebuildReport::default();

    let db = Database::open()?;
    let conn = &db.connection;

    // Carte `project_id -> (account_id, channel_id)` pour contextualiser chaque média/épisode.
    let mut project_channel_map: HashMap<String, (String, String)> = HashMap::new();
    if table_exists(conn, "workspace_channel_projects")
        && let Ok(mut stmt) =
            conn.prepare("SELECT project_id, account_id, channel_id FROM workspace_channel_projects")
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
    {
        for (pid, acc, ch) in rows.flatten() {
            project_channel_map.insert(pid, (acc, ch));
        }
    }

    // 1. Collection `media_assets` (compositions Studio + provenance SHA-256 + browser_media_artifacts).
    if let Ok(studio) = StudioStore::open()
        && let Ok(projects) = db.list_projects()
    {
        for project in projects {
            let (acc, ch) = project_channel_map
                .get(&project.project_id)
                .cloned()
                .unwrap_or_default();
            if let Ok(comps) = studio.list_compositions(&project.project_id) {
                for comp in comps {
                    for asset in &comp.assets {
                        let path_label = asset.source_path.as_deref().unwrap_or(&asset.path);
                        let title = if asset.name.trim().is_empty() {
                            asset.asset_id.clone()
                        } else {
                            asset.name.clone()
                        };
                        let doc = MemoryDocInput {
                            doc_id: format!("media:{}:{}:{}", project.project_id, comp.composition_id, asset.asset_id),
                            collection: MemoryCollection::MediaAssets,
                            account_id: acc.clone(),
                            channel_id: ch.clone(),
                            project_id: project.project_id.clone(),
                            entity_id: asset.asset_id.clone(),
                            title: title.clone(),
                            body: format!(
                                "[Média Studio | Projet: {} | Type: {:?}]\n{} — {}",
                                project.title, asset.kind, title, path_label
                            ),
                            tags: format!("{:?} {}", asset.kind, project.title),
                            commercial_safe: true,
                            media_sha256: None,
                            expires_at_ms: None,
                            metadata_json: json!({
                                "compositionId": comp.composition_id,
                                "assetKind": format!("{:?}", asset.kind),
                                "path": path_label,
                                "durationUs": asset.duration_us,
                            }),
                        };
                        record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| r.media_assets += 1);
                    }
                }
            }
        }
    }

    if table_exists(conn, "media_provenance_by_sha256")
        && let Ok(mut stmt) = conn.prepare(
            "SELECT sha256, provenance_json, first_project_id FROM media_provenance_by_sha256",
        )
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
    {
        for (sha, raw, pid) in rows.flatten() {
            let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
            let provider = parsed["providerId"].as_str().unwrap_or("unknown");
            let commercial = parsed["commercialStatus"].as_str().unwrap_or("unknown");
            let safe = !commercial.eq_ignore_ascii_case("non_commercial");
            let notes = parsed["notes"].as_str().unwrap_or("");
            let (acc, ch) = project_channel_map.get(&pid).cloned().unwrap_or_default();
            let doc = MemoryDocInput {
                doc_id: format!("prov:{sha}"),
                collection: MemoryCollection::MediaAssets,
                account_id: acc,
                channel_id: ch,
                project_id: pid,
                entity_id: sha.clone(),
                title: format!("Média sourcé ({provider})"),
                body: format!(
                    "[Provenance média | Fournisseur: {provider} | Statut commercial: {commercial}]\n{notes}"
                ),
                tags: format!("{provider} {commercial}"),
                commercial_safe: safe,
                media_sha256: Some(sha),
                expires_at_ms: None,
                metadata_json: parsed,
            };
            record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| r.media_assets += 1);
        }
    }

    // 2. Collection `editorial_episodes` (`channel_plan_items` + `project_registry`).
    if table_exists(conn, "channel_plan_items")
        && let Ok(mut stmt) = conn.prepare(
            "SELECT item_id, account_id, channel_id, COALESCE(linked_project_id, ''), title,
                    angle, hook_seed, target_audience_promise, thumbnail_concept, status
             FROM channel_plan_items",
        )
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
            ))
        })
    {
        for (item_id, acc, ch, pid, title, angle, hook, promise, thumb, status) in rows.flatten() {
            let doc = MemoryDocInput {
                doc_id: format!("episode:{item_id}"),
                collection: MemoryCollection::EditorialEpisodes,
                account_id: acc,
                channel_id: ch,
                project_id: pid,
                entity_id: item_id,
                title: title.clone(),
                body: format!(
                    "[Épisode | Statut: {status}]\nTitre: {title}\nAngle: {angle}\nHook: {hook}\nPromesse: {promise}\nMiniature: {thumb}"
                ),
                tags: format!("episode {status}"),
                commercial_safe: true,
                media_sha256: None,
                expires_at_ms: None,
                metadata_json: json!({ "status": status }),
            };
            record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| {
                r.editorial_episodes += 1
            });
        }
    }

    // 3. Collection `lessons_golden` (`project_skills` + `niche_style_profiles.golden_examples_json`).
    if table_exists(conn, "project_skills")
        && let Ok(mut stmt) = conn.prepare(
            "SELECT project_skill_id, account_id, channel_id, project_id, slug, title, objective, rules_add_json, origin
             FROM project_skills WHERE enabled = 1",
        )
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
            ))
        })
    {
        for (sid, acc, ch, pid, slug, title, objective, rules_json, origin) in rows.flatten() {
            let doc = MemoryDocInput {
                doc_id: format!("pskill:{sid}"),
                collection: MemoryCollection::LessonsGolden,
                account_id: acc,
                channel_id: ch,
                project_id: pid,
                entity_id: sid,
                title: title.clone(),
                body: format!(
                    "[Leçon / Skill projet | Origine: {origin} | Slug: {slug}]\n{objective}\nRègles: {rules_json}"
                ),
                tags: format!("{slug} {origin}"),
                commercial_safe: true,
                media_sha256: None,
                expires_at_ms: None,
                metadata_json: json!({ "slug": slug, "origin": origin }),
            };
            record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| {
                r.lessons_golden += 1
            });
        }
    }

    if table_exists(conn, "niche_style_profiles")
        && let Ok(mut stmt) = conn.prepare(
            "SELECT account_id, channel_id, COALESCE(golden_examples_json, '[]') FROM niche_style_profiles",
        )
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
    {
        for (acc, ch, raw) in rows.flatten() {
            if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&raw) {
                for item in arr {
                    let ex_id = item["exampleId"].as_str().unwrap_or("");
                    if ex_id.is_empty() {
                        continue;
                    }
                    let title = item["title"].as_str().unwrap_or(ex_id);
                    let comp = item["component"].as_str().unwrap_or("");
                    let intent = item["intentTag"].as_str().unwrap_or("");
                    let note = item["note"].as_str().unwrap_or("");
                    let doc = MemoryDocInput {
                        doc_id: format!("golden:{ch}:{ex_id}"),
                        collection: MemoryCollection::LessonsGolden,
                        account_id: acc.clone(),
                        channel_id: ch.clone(),
                        project_id: String::new(),
                        entity_id: ex_id.to_owned(),
                        title: title.to_owned(),
                        body: format!(
                            "[Golden Example | Composant: {comp} | Intention: {intent}]\n{title}\n{note}"
                        ),
                        tags: format!("golden {comp} {intent}"),
                        commercial_safe: true,
                        media_sha256: None,
                        expires_at_ms: None,
                        metadata_json: item,
                    };
                    record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| {
                        r.lessons_golden += 1
                    });
                }
            }
        }
    }

    // 4. Collection `reference_patterns` (`radar_video_patterns` + `radar_videos`).
    if table_exists(conn, "radar_video_patterns")
        && let Ok(mut stmt) = conn.prepare(
            "SELECT pattern_id, account_id, channel_id, video_id, category, title, technique_notes, start_sec, end_sec
             FROM radar_video_patterns",
        )
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
            ))
        })
    {
        for (pat_id, acc, ch, vid, cat, title, notes, start_s, end_s) in rows.flatten() {
            let doc = MemoryDocInput {
                doc_id: format!("rpat:{pat_id}"),
                collection: MemoryCollection::ReferencePatterns,
                account_id: acc,
                channel_id: ch,
                project_id: String::new(),
                entity_id: pat_id,
                title: title.clone(),
                body: format!(
                    "[Motif Créateur | Catégorie: {cat} | {start_s}s-{end_s}s]\n{title}\n{notes}"
                ),
                tags: format!("pattern {cat}"),
                commercial_safe: true,
                media_sha256: None,
                expires_at_ms: None,
                metadata_json: json!({ "videoId": vid, "category": cat, "startSec": start_s, "endSec": end_s }),
            };
            record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| {
                r.reference_patterns += 1
            });
        }
    }

    // 5. Collection `verified_facts` (Lot 3B — SSOT disque `project/<folderId>/production/verified-facts.jsonl`).
    if let Ok(proj_root) = crate::project_root::discover_canonical_project_root()
        && let Ok(entries) = std::fs::read_dir(&proj_root)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            for fact in read_verified_facts(&p) {
                if let Ok(doc) = fact.to_memory_doc() {
                    record_outcome(mem_store.upsert_doc(&doc)?, &mut report, |r| {
                        r.verified_facts += 1
                    });
                }
            }
        }
    }

    report.duration_ms = started.elapsed().as_millis() as u64;
    Ok(report)
}

fn record_outcome(
    outcome: UpsertOutcome,
    report: &mut MemoryRebuildReport,
    inc_collection: impl FnOnce(&mut MemoryRebuildReport),
) {
    inc_collection(report);
    match outcome {
        UpsertOutcome::InsertedOrUpdated => report.indexed += 1,
        UpsertOutcome::Unchanged => report.unchanged += 1,
    }
}
