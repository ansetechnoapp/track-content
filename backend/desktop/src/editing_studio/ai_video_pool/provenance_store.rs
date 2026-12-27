//! Persistance SQLite idempotente de la provenance SHA-256 et des specs de beats IA.
//!
//! Utilise `CREATE TABLE IF NOT EXISTS` sans incrémenter `CURRENT_SCHEMA_VERSION`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use super::{AiVideoBeatSpec, CommercialStatus, MediaProvenanceV1, WatermarkStatus};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub fn ensure_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_provenance_by_sha256 (
            sha256 TEXT PRIMARY KEY,
            provenance_json TEXT NOT NULL,
            first_project_id TEXT NOT NULL DEFAULT '',
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS script_visual_ai_video_specs (
            project_id TEXT NOT NULL,
            passage_id TEXT NOT NULL,
            spec_json TEXT NOT NULL,
            updated_at_ms INTEGER NOT NULL,
            PRIMARY KEY (project_id, passage_id)
        );",
    )
    .map_err(|err| format!("Initialisation tables provenance IA impossible : {err}"))
}

fn normalize_sha256(sha256: &str) -> Result<String, String> {
    let trimmed = sha256.trim().to_ascii_lowercase();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Empreinte SHA-256 invalide (64 hex attendus) : '{sha256}'."));
    }
    Ok(trimmed)
}

pub fn upsert_provenance(
    conn: &Connection,
    sha256: &str,
    project_id: &str,
    provenance: &MediaProvenanceV1,
) -> Result<MediaProvenanceV1, String> {
    ensure_schema(conn)?;
    let key = normalize_sha256(sha256)?;
    let mut stored = provenance.clone();
    stored.schema_version = 1;
    if stored.output_sha256.is_none() {
        stored.output_sha256 = Some(key.clone());
    }
    let json_text = serde_json::to_string(&stored)
        .map_err(|err| format!("Sérialisation MediaProvenanceV1 impossible : {err}"))?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO media_provenance_by_sha256
            (sha256, provenance_json, first_project_id, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(sha256) DO UPDATE SET
            provenance_json = excluded.provenance_json,
            updated_at_ms = excluded.updated_at_ms",
        params![key, json_text, project_id.trim(), now],
    )
    .map_err(|err| format!("Enregistrement provenance SHA-256 impossible : {err}"))?;
    Ok(stored)
}

pub fn get_provenance(conn: &Connection, sha256: &str) -> Result<Option<MediaProvenanceV1>, String> {
    ensure_schema(conn)?;
    let trimmed = sha256.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let raw: Option<String> = conn
        .query_row(
            "SELECT provenance_json FROM media_provenance_by_sha256 WHERE sha256 = ?1",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("Lecture provenance SHA-256 impossible : {err}"))?;
    raw.map(|text| {
        serde_json::from_str::<MediaProvenanceV1>(&text)
            .map_err(|err| format!("Provenance SHA-256 corrompue : {err}"))
    })
    .transpose()
}

pub fn load_provenance_map_for_hashes(
    conn: &Connection,
    hashes: &[String],
) -> Result<BTreeMap<String, MediaProvenanceV1>, String> {
    ensure_schema(conn)?;
    let mut out = BTreeMap::new();
    for hash in hashes {
        let key = hash.trim().to_ascii_lowercase();
        if key.is_empty() || out.contains_key(&key) {
            continue;
        }
        if let Some(prov) = get_provenance(conn, &key)? {
            out.insert(key, prov);
        }
    }
    Ok(out)
}

/// Règle anti-blanchiment : un upscale ou retraitement hérite toujours du statut
/// commercial et de filigrane le plus restrictif de son entrée `input_sha256`.
pub fn merge_upscale_provenance(
    input: Option<&MediaProvenanceV1>,
    mut output: MediaProvenanceV1,
) -> MediaProvenanceV1 {
    if let Some(src) = input {
        output.commercial_status = src.commercial_status.most_restrictive(output.commercial_status);
        if src.commercial_status == CommercialStatus::NonCommercial {
            output.license_spdx = "NON_COMMERCIAL_INHERITED".to_owned();
            if !output.notes.contains("anti-blanchiment") {
                if !output.notes.is_empty() {
                    output.notes.push_str(" | ");
                }
                output.notes.push_str(&format!(
                    "Garde anti-blanchiment : hérite du statut non commercial de {}.",
                    src.provider_id
                ));
            }
        }
        if src.watermark_status == WatermarkStatus::VisibleBurned {
            output.watermark_status = WatermarkStatus::VisibleBurned;
        } else if src.watermark_status == WatermarkStatus::VisibleEndcard
            && output.watermark_status == WatermarkStatus::Clean
        {
            output.watermark_status = WatermarkStatus::VisibleEndcard;
            output.needs_endcard_trim_ms = output.needs_endcard_trim_ms.max(src.needs_endcard_trim_ms);
        }
        output.has_embedded_ai_audio = output.has_embedded_ai_audio || src.has_embedded_ai_audio;
    }
    output
}

pub fn upsert_beat_spec(
    conn: &Connection,
    project_id: &str,
    passage_id: &str,
    spec: &AiVideoBeatSpec,
) -> Result<AiVideoBeatSpec, String> {
    ensure_schema(conn)?;
    let pid = project_id.trim();
    let pass_id = passage_id.trim();
    if pid.is_empty() || pass_id.is_empty() {
        return Err("project_id et passage_id sont requis pour enregistrer une spec vidéo IA.".to_owned());
    }
    if spec.motion_prompt.chars().count() > 1_000 {
        return Err("motion_prompt ne peut pas dépasser 1 000 caractères.".to_owned());
    }
    let json_text = serde_json::to_string(spec)
        .map_err(|err| format!("Sérialisation AiVideoBeatSpec impossible : {err}"))?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO script_visual_ai_video_specs (project_id, passage_id, spec_json, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(project_id, passage_id) DO UPDATE SET
            spec_json = excluded.spec_json,
            updated_at_ms = excluded.updated_at_ms",
        params![pid, pass_id, json_text, now],
    )
    .map_err(|err| format!("Enregistrement AiVideoBeatSpec impossible : {err}"))?;
    Ok(spec.clone())
}

pub fn list_beat_specs(
    conn: &Connection,
    project_id: &str,
) -> Result<BTreeMap<String, AiVideoBeatSpec>, String> {
    ensure_schema(conn)?;
    let mut stmt = conn
        .prepare(
            "SELECT passage_id, spec_json FROM script_visual_ai_video_specs WHERE project_id = ?1",
        )
        .map_err(|err| format!("Lecture specs vidéo IA impossible : {err}"))?;
    let rows = stmt
        .query_map(params![project_id.trim()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| format!("Requête specs vidéo IA impossible : {err}"))?;
    let mut map = BTreeMap::new();
    for item in rows {
        let (passage_id, raw) = item.map_err(|err| err.to_string())?;
        if let Ok(spec) = serde_json::from_str::<AiVideoBeatSpec>(&raw) {
            map.insert(passage_id, spec);
        }
    }
    Ok(map)
}
