//! Store SQLite dédié des missions Vision (file transverse multi-projets / multi-niches,
//! pièces locales réutilisables, tranches, journal d'ingestion et automate anti-course).

use super::contract::{
    AssembledVisionReport, DEFAULT_API_LEASE_MS, DEFAULT_CHAT_RESERVE_MS, MAX_PARTIAL_RETRIES,
    MissionKind, MissionState, MissionVideoRef, SourceKind, TargetKind, VisionReportPartPayload,
};
use super::facts::{LocalVideoFacts, default_closed_tool_list, facts_for_video};
use super::rubric::build_mission_rubric;
use super::validate::{ValidationOutcome, ValidationReport, validate_report_part};
use super::{VisionError, VisionResult, database_error, now_ms, serialization_error, sha256_hex};
use crate::storage::Database;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS vision_missions (
    mission_id TEXT PRIMARY KEY,
    dedup_key TEXT NOT NULL UNIQUE,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project_id TEXT NOT NULL DEFAULT '',
    project_folder_id TEXT NOT NULL DEFAULT '',
    target_kind TEXT NOT NULL,
    mission_kind TEXT NOT NULL,
    title TEXT NOT NULL,
    state TEXT NOT NULL,
    attempt INTEGER NOT NULL DEFAULT 0,
    retry_count INTEGER NOT NULL DEFAULT 0,
    engine_used TEXT NOT NULL DEFAULT '',
    rubric_sha256 TEXT NOT NULL DEFAULT '',
    source_fingerprint TEXT NOT NULL DEFAULT '',
    videos_json TEXT NOT NULL DEFAULT '[]',
    facts_json TEXT NOT NULL DEFAULT '{}',
    last_validation_json TEXT NOT NULL DEFAULT '{}',
    last_error TEXT NOT NULL DEFAULT '',
    assembled_report_sha256 TEXT NOT NULL DEFAULT '',
    assembled_report_path TEXT NOT NULL DEFAULT '',
    lease_until_ms INTEGER,
    chat_reserved_until_ms INTEGER,
    previously_copied INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_vision_missions_state
    ON vision_missions(state, updated_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_vision_missions_project
    ON vision_missions(project_id, mission_kind);
CREATE INDEX IF NOT EXISTS idx_vision_missions_channel
    ON vision_missions(channel_id, mission_kind);

CREATE TABLE IF NOT EXISTS vision_mission_assets (
    asset_id TEXT PRIMARY KEY,
    source_url TEXT NOT NULL UNIQUE,
    local_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS vision_mission_parts (
    part_id TEXT PRIMARY KEY,
    mission_id TEXT NOT NULL,
    video_ref TEXT NOT NULL,
    part_key TEXT NOT NULL,
    part_kind TEXT NOT NULL,
    part_sha256 TEXT NOT NULL,
    status TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    validation_json TEXT NOT NULL DEFAULT '{}',
    created_at_ms INTEGER NOT NULL,
    UNIQUE(mission_id, video_ref, part_key, part_sha256)
);
CREATE INDEX IF NOT EXISTS idx_vision_parts_mission
    ON vision_mission_parts(mission_id, video_ref, created_at_ms ASC);

CREATE TABLE IF NOT EXISTS vision_mission_attempts (
    attempt_id TEXT PRIMARY KEY,
    mission_id TEXT NOT NULL,
    attempt_number INTEGER NOT NULL,
    engine TEXT NOT NULL,
    outcome TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS vision_inbox_ledger (
    file_sha256 TEXT PRIMARY KEY,
    file_name TEXT NOT NULL,
    mission_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    processed_at_ms INTEGER NOT NULL
);
";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionMissionRecord {
    pub mission_id: String,
    pub dedup_key: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub project_folder_id: String,
    pub target_kind: TargetKind,
    pub mission_kind: MissionKind,
    pub title: String,
    pub state: MissionState,
    pub attempt: u32,
    pub retry_count: u32,
    pub engine_used: String,
    pub rubric_sha256: String,
    pub source_fingerprint: String,
    pub videos: Vec<MissionVideoRef>,
    pub facts: LocalVideoFacts,
    pub last_validation: Value,
    pub last_error: String,
    pub assembled_report_sha256: String,
    pub assembled_report_path: String,
    pub lease_until_ms: Option<i64>,
    pub chat_reserved_until_ms: Option<i64>,
    pub previously_copied: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionMissionAssetRecord {
    pub asset_id: String,
    pub source_url: String,
    pub local_path: String,
    pub sha256: String,
    pub duration_ms: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnsureMissionRequest {
    /// Vide : le CLI et l’interface mettent le compte actif.
    #[serde(default)]
    pub account_id: String,
    pub channel_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_folder_id: String,
    pub target_kind: TargetKind,
    pub mission_kind: MissionKind,
    pub title: String,
    #[serde(default)]
    pub source_fingerprint: String,
    pub videos: Vec<MissionVideoRef>,
    #[serde(default)]
    pub facts: Option<LocalVideoFacts>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestPartOutcome {
    pub mission: VisionMissionRecord,
    pub part_status: String,
    pub superseded: bool,
    pub validation: Option<ValidationReport>,
    pub assembled_report: Option<AssembledVisionReport>,
}

pub struct VisionMissionStore {
    pub database: Database,
}

impl VisionMissionStore {
    pub fn open() -> VisionResult<Self> {
        let database = Database::open().map_err(database_error)?;
        Self::from_database(database)
    }

    pub fn open_at(path: &Path) -> VisionResult<Self> {
        let database = Database::open_at(path).map_err(database_error)?;
        Self::from_database(database)
    }

    pub fn from_database(database: Database) -> VisionResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        database
            .connection
            .execute_batch(SCHEMA_SQL)
            .map_err(database_error)?;
        Ok(Self { database })
    }

    /// Commande idempotente : retourne la mission existante pour la même clé ou la crée.
    pub fn ensure_mission(&mut self, mut req: EnsureMissionRequest) -> VisionResult<VisionMissionRecord> {
        if req.channel_id.trim().is_empty() {
            return Err(VisionError::invalid("channelId est requis."));
        }
        if req.videos.is_empty() {
            return Err(VisionError::invalid(
                "Une mission Vision exige au moins une vidéo.",
            ));
        }

        // Raccordement automatique des MP4 déjà associés dans `vision_mission_assets`
        for video in &mut req.videos {
            if video.local_path.as_deref().is_none_or(|p| p.trim().is_empty())
                && let Some(url) = video.url.as_deref()
                && let Some(asset) = self.find_asset_by_url(url)?
            {
                video.local_path = Some(asset.local_path);
                if video.duration_ms <= 0 && asset.duration_ms > 0 {
                    video.duration_ms = asset.duration_ms;
                }
            }
        }

        let refs_sig = req
            .videos
            .iter()
            .map(|v| v.video_ref.trim())
            .collect::<Vec<_>>()
            .join(",");
        let dedup_key = sha256_hex(
            format!(
                "{}|{}|{}|{}|{}|{}",
                req.account_id.trim(),
                req.channel_id.trim(),
                req.project_id.trim(),
                req.mission_kind.as_str(),
                req.source_fingerprint.trim(),
                refs_sig
            )
            .as_bytes(),
        );

        if let Some(existing) = self.get_by_dedup_key(&dedup_key)? {
            return Ok(existing);
        }

        let needs_media = req.videos.iter().any(|v| {
            matches!(v.source_kind, SourceKind::TiktokUrl | SourceKind::LocalMp4)
                && v.local_path.as_deref().is_none_or(|p| p.trim().is_empty())
        });
        let initial_state = if needs_media {
            MissionState::NeedsMedia
        } else {
            MissionState::Queued
        };

        let mut facts = req.facts.unwrap_or_default();
        if facts.allowed_tools.is_empty() {
            facts.allowed_tools = default_closed_tool_list();
        }
        if facts.expected_duration_ms <= 0 {
            facts.expected_duration_ms = req
                .videos
                .first()
                .map(|v| v.duration_ms.max(0))
                .unwrap_or(0);
        }
        let distinct_creators: BTreeSet<&str> = req
            .videos
            .iter()
            .filter(|v| !v.is_our_video)
            .filter_map(|v| v.creator_id.as_deref().or(v.creator_title.as_deref()))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        facts.distinct_reference_creators = distinct_creators.len();
        facts.is_vertical_short = req.videos.iter().any(|v| v.is_vertical_short);

        let mission_id = format!("vm_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let rubric = build_mission_rubric(&mission_id, req.mission_kind, &req.videos, &facts);
        let now = now_ms();

        let videos_json = serde_json::to_string(&req.videos).map_err(serialization_error)?;
        let facts_json = serde_json::to_string(&facts).map_err(serialization_error)?;

        self.database
            .connection
            .execute(
                "INSERT INTO vision_missions (
                    mission_id, dedup_key, account_id, channel_id, project_id, project_folder_id,
                    target_kind, mission_kind, title, state, attempt, retry_count, engine_used,
                    rubric_sha256, source_fingerprint, videos_json, facts_json,
                    last_validation_json, last_error, assembled_report_sha256, assembled_report_path,
                    lease_until_ms, chat_reserved_until_ms, previously_copied, created_at_ms, updated_at_ms
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0,0,'',?11,?12,?13,?14,'{}','','','',NULL,NULL,0,?15,?15)",
                params![
                    mission_id,
                    dedup_key,
                    req.account_id.trim(),
                    req.channel_id.trim(),
                    req.project_id.trim(),
                    req.project_folder_id.trim(),
                    req.target_kind.as_str(),
                    req.mission_kind.as_str(),
                    req.title.trim(),
                    initial_state.as_str(),
                    rubric.sha256,
                    req.source_fingerprint.trim(),
                    videos_json,
                    facts_json,
                    now
                ],
            )
            .map_err(database_error)?;

        self.get_mission(&mission_id)?
            .ok_or_else(|| VisionError::not_found("Mission créée introuvable."))
    }

    pub fn get_mission(&self, mission_id: &str) -> VisionResult<Option<VisionMissionRecord>> {
        self.database
            .connection
            .query_row(
                "SELECT * FROM vision_missions WHERE mission_id = ?1",
                params![mission_id],
                row_to_mission,
            )
            .optional()
            .map_err(database_error)
    }

    fn get_by_dedup_key(&self, dedup_key: &str) -> VisionResult<Option<VisionMissionRecord>> {
        self.database
            .connection
            .query_row(
                "SELECT * FROM vision_missions WHERE dedup_key = ?1",
                params![dedup_key],
                row_to_mission,
            )
            .optional()
            .map_err(database_error)
    }

    pub fn list_missions(
        &self,
        state_filter: Option<MissionState>,
        project_id: Option<&str>,
        channel_id: Option<&str>,
    ) -> VisionResult<Vec<VisionMissionRecord>> {
        let mut stmt = self
            .database
            .connection
            .prepare("SELECT * FROM vision_missions ORDER BY updated_at_ms DESC LIMIT 200")
            .map_err(database_error)?;
        let rows = stmt
            .query_map([], row_to_mission)
            .map_err(database_error)?;
        let mut out = Vec::new();
        for row in rows {
            let item = row.map_err(database_error)?;
            if let Some(st) = state_filter
                && item.state != st
            {
                continue;
            }
            if let Some(pid) = project_id.filter(|p| !p.trim().is_empty())
                && item.project_id != pid
            {
                continue;
            }
            if let Some(cid) = channel_id.filter(|c| !c.trim().is_empty())
                && item.channel_id != cid
            {
                continue;
            }
            out.push(item);
        }
        Ok(out)
    }

    /// Réservation atomique par l'API gratuite (`queued`, `ready_chat`, `partial` ou `rejected` -> `running_api`).
    /// Ne touche JAMAIS une mission `in_chat`.
    pub fn reserve_for_api(
        &mut self,
        mission_id: &str,
        lease_ms: Option<i64>,
    ) -> VisionResult<bool> {
        let now = now_ms();
        let lease_until = now.saturating_add(lease_ms.unwrap_or(DEFAULT_API_LEASE_MS).max(60_000));
        let changed = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = 'running_api',
                     attempt = attempt + 1,
                     engine_used = 'gemini_api_free',
                     lease_until_ms = ?1,
                     updated_at_ms = ?2
                 WHERE mission_id = ?3
                   AND state IN ('queued', 'ready_chat', 'partial', 'rejected')",
                params![lease_until, now, mission_id],
            )
            .map_err(database_error)?;
        Ok(changed == 1)
    }

    /// Prolonge le bail entre deux passes. `false` : la mission n'appartient plus à l'API.
    pub fn renew_api_lease(&mut self, mission_id: &str) -> VisionResult<bool> {
        let now = now_ms();
        let changed = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions SET lease_until_ms = ?1, updated_at_ms = ?2
                 WHERE mission_id = ?3 AND state = 'running_api'",
                params![now.saturating_add(DEFAULT_API_LEASE_MS), now, mission_id],
            )
            .map_err(database_error)?;
        Ok(changed == 1)
    }

    /// Bascule une mission API en file Chat Cloud (ex. sur 429 ou choix utilisateur).
    pub fn move_to_ready_chat(&mut self, mission_id: &str, reason: &str) -> VisionResult<bool> {
        let now = now_ms();
        let changed = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = 'ready_chat',
                     lease_until_ms = NULL,
                     last_error = ?1,
                     updated_at_ms = ?2
                 WHERE mission_id = ?3
                   AND state IN ('queued', 'running_api', 'partial', 'rejected')",
                params![reason, now, mission_id],
            )
            .map_err(database_error)?;
        Ok(changed == 1)
    }

    /// Réservation atomique transactionnelle d'un lot de missions lors du clic « Copier ».
    /// Toutes les missions du lot passent de `ready_chat` (ou `partial` / `rejected`, pour
    /// demander le complément) -> `in_chat` (verrouillées 24 h),
    /// retirées aussitôt de « À copier ».
    pub fn reserve_for_chat_batch(
        &mut self,
        mission_ids: &[String],
        reserve_ms: Option<i64>,
    ) -> VisionResult<Vec<VisionMissionRecord>> {
        if mission_ids.is_empty() {
            return Err(VisionError::invalid("Aucune mission à réserver."));
        }
        let now = now_ms();
        let until = now.saturating_add(reserve_ms.unwrap_or(DEFAULT_CHAT_RESERVE_MS));
        let tx = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        for id in mission_ids {
            let changed = tx
                .execute(
                    "UPDATE vision_missions
                     SET state = 'in_chat',
                         attempt = attempt + 1,
                         engine_used = 'cloud_chat_drive_auto',
                         chat_reserved_until_ms = ?1,
                         lease_until_ms = NULL,
                         previously_copied = 1,
                         updated_at_ms = ?2
                     WHERE mission_id = ?3
                       AND (state IN ('ready_chat', 'partial', 'rejected')
                            OR (state = 'waiting_human' AND assembled_report_sha256 = ''))",
                    params![until, now, id],
                )
                .map_err(database_error)?;
            if changed != 1 {
                let _ = tx.rollback();
                return Err(VisionError::conflict(format!(
                    "Mission `{id}` déjà réservée ou indisponible pour la copie."
                )));
            }
        }
        tx.commit().map_err(database_error)?;

        let mut reserved = Vec::with_capacity(mission_ids.len());
        for id in mission_ids {
            if let Some(m) = self.get_mission(id)? {
                reserved.push(m);
            }
        }
        Ok(reserved)
    }

    /// Restitue une réservation Chat (ex. si la copie presse-papiers échoue ou clic « Rendre à l'API »).
    pub fn release_chat_reservation(
        &mut self,
        mission_id: &str,
        return_to_api: bool,
    ) -> VisionResult<bool> {
        let now = now_ms();
        let next = if return_to_api { "queued" } else { "ready_chat" };
        let changed = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = ?1,
                     chat_reserved_until_ms = NULL,
                     updated_at_ms = ?2
                 WHERE mission_id = ?3
                   AND state = 'in_chat'",
                params![next, now, mission_id],
            )
            .map_err(database_error)?;
        Ok(changed == 1)
    }

    /// Libère les baux API expirés (10 min) et les réservations Chat expirées (24 h).
    pub fn expire_stale_reservations(&mut self, current_ms: i64) -> VisionResult<(usize, usize)> {
        let api_expired = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = 'queued', lease_until_ms = NULL, updated_at_ms = ?1
                 WHERE state = 'running_api' AND lease_until_ms IS NOT NULL AND lease_until_ms <= ?1",
                params![current_ms],
            )
            .map_err(database_error)?;
        let chat_expired = self
            .database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = 'ready_chat', chat_reserved_until_ms = NULL, updated_at_ms = ?1
                 WHERE state = 'in_chat' AND chat_reserved_until_ms IS NOT NULL AND chat_reserved_until_ms <= ?1",
                params![current_ms],
            )
            .map_err(database_error)?;
        Ok((api_expired, chat_expired))
    }

    /// Associe un MP4 local à une URL (ex. TikTok) dans `vision_mission_assets`
    /// et promeut automatiquement les missions `needs_media` concernées vers `queued`.
    pub fn attach_asset(
        &mut self,
        source_url: &str,
        local_path: &str,
        duration_ms: i64,
        sha256: &str,
    ) -> VisionResult<(VisionMissionAssetRecord, usize)> {
        let url = source_url.trim();
        let path = local_path.trim();
        if url.is_empty() || path.is_empty() {
            return Err(VisionError::invalid(
                "sourceUrl et localPath sont requis pour associer un MP4.",
            ));
        }
        let now = now_ms();
        let asset_id = format!("va_{}", &Uuid::new_v4().simple().to_string()[..12]);
        self.database
            .connection
            .execute(
                "INSERT INTO vision_mission_assets (asset_id, source_url, local_path, sha256, duration_ms, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                 ON CONFLICT(source_url) DO UPDATE SET
                   local_path = excluded.local_path,
                   sha256 = excluded.sha256,
                   duration_ms = excluded.duration_ms,
                   updated_at_ms = excluded.updated_at_ms",
                params![asset_id, url, path, sha256.trim(), duration_ms.max(0), now],
            )
            .map_err(database_error)?;

        let asset = self
            .find_asset_by_url(url)?
            .ok_or_else(|| VisionError::not_found("Asset enregistré introuvable."))?;

        let pending = self.list_missions(Some(MissionState::NeedsMedia), None, None)?;
        let mut promoted = 0usize;
        for mut mission in pending {
            let mut touched = false;
            for v in &mut mission.videos {
                if v.url.as_deref().map(str::trim) == Some(url) {
                    v.local_path = Some(asset.local_path.clone());
                    if v.duration_ms <= 0 && asset.duration_ms > 0 {
                        v.duration_ms = asset.duration_ms;
                    }
                    touched = true;
                }
            }
            if !touched {
                continue;
            }
            let still_missing = mission.videos.iter().any(|v| {
                matches!(v.source_kind, SourceKind::TiktokUrl | SourceKind::LocalMp4)
                    && v.local_path.as_deref().is_none_or(|p| p.trim().is_empty())
            });
            let next_state = if still_missing {
                MissionState::NeedsMedia
            } else {
                MissionState::Queued
            };
            let videos_json = serde_json::to_string(&mission.videos).map_err(serialization_error)?;
            self.database
                .connection
                .execute(
                    "UPDATE vision_missions SET videos_json = ?1, state = ?2, updated_at_ms = ?3 WHERE mission_id = ?4",
                    params![videos_json, next_state.as_str(), now, mission.mission_id],
                )
                .map_err(database_error)?;
            if next_state == MissionState::Queued {
                promoted += 1;
            }
        }
        Ok((asset, promoted))
    }

    pub fn find_asset_by_url(&self, source_url: &str) -> VisionResult<Option<VisionMissionAssetRecord>> {
        self.database
            .connection
            .query_row(
                "SELECT asset_id, source_url, local_path, sha256, duration_ms, created_at_ms, updated_at_ms
                 FROM vision_mission_assets WHERE source_url = ?1",
                params![source_url.trim()],
                |row| {
                    Ok(VisionMissionAssetRecord {
                        asset_id: row.get(0)?,
                        source_url: row.get(1)?,
                        local_path: row.get(2)?,
                        sha256: row.get(3)?,
                        duration_ms: row.get(4)?,
                        created_at_ms: row.get(5)?,
                        updated_at_ms: row.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(database_error)
    }

    /// Vrai si ce fichier de `_vision_inbox` a déjà reçu un verdict définitif.
    pub fn inbox_file_is_settled(&self, file_sha256: &str) -> VisionResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM vision_inbox_ledger
                 WHERE file_sha256 = ?1 AND status IN ('ingested', 'malformed'))",
                params![file_sha256],
                |row| row.get::<_, bool>(0),
            )
            .map_err(database_error)
    }

    /// Réserve un fichier LISIBLE pour ce lecteur seul (guetteur et bouton peuvent se croiser).
    /// `false` : déjà réglé ou en cours ailleurs. Une réserve de plus de 10 min est reprise.
    pub fn claim_inbox_file(&mut self, file_sha256: &str, file_name: &str) -> VisionResult<bool> {
        let now = now_ms();
        let changed = self
            .database
            .connection
            .execute(
                "INSERT INTO vision_inbox_ledger
                 (file_sha256, file_name, mission_id, status, detail, processed_at_ms)
                 VALUES (?1, ?2, '', 'processing', '', ?3)
                 ON CONFLICT(file_sha256) DO UPDATE SET processed_at_ms = excluded.processed_at_ms
                 WHERE status = 'processing' AND processed_at_ms < ?4",
                params![file_sha256, file_name, now, now - 600_000],
            )
            .map_err(database_error)?;
        Ok(changed == 1)
    }

    /// Inscrit le verdict définitif d'un fichier : `ingested` ou `malformed`.
    pub fn settle_inbox_file(
        &mut self,
        file_sha256: &str,
        file_name: &str,
        mission_id: &str,
        status: &str,
        detail: &str,
    ) -> VisionResult<()> {
        self.database
            .connection
            .execute(
                "INSERT INTO vision_inbox_ledger
                 (file_sha256, file_name, mission_id, status, detail, processed_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(file_sha256) DO UPDATE SET
                   mission_id = excluded.mission_id, status = excluded.status,
                   detail = excluded.detail, processed_at_ms = excluded.processed_at_ms",
                params![file_sha256, file_name, mission_id, status, detail, now_ms()],
            )
            .map_err(database_error)?;
        Ok(())
    }

    /// Rend un fichier réservé après une panne passagère : il sera relu au prochain passage.
    pub fn release_inbox_claim(&mut self, file_sha256: &str) -> VisionResult<()> {
        self.database
            .connection
            .execute(
                "DELETE FROM vision_inbox_ledger WHERE file_sha256 = ?1 AND status = 'processing'",
                params![file_sha256],
            )
            .map_err(database_error)?;
        Ok(())
    }

    /// Ingère et valide une tranche JSON.
    /// - Le projet provient TOUJOURS de la ligne SQL `missionId`, jamais du JSON (rejet si divergence).
    /// - La mission ne passe en `accepted` que lorsque TOUTES ses vidéos sont validées par
    ///   `validate_assembled_report` ; avant cela, chaque tranche reçue est gardée.
    /// - Si la mission est déjà close ou si `sourceFingerprint` diffère, archive la tranche en
    ///   `superseded` sans jamais écraser le rapport actif.
    ///
    /// Tout se fait sous un seul verrou d'écriture : le guetteur et l'API peuvent recevoir deux
    /// tranches de la même mission en même temps, et chacun doit voir celle de l'autre.
    pub fn ingest_report_part(
        &mut self,
        raw_json: &str,
        output_dir: Option<&Path>,
    ) -> VisionResult<IngestPartOutcome> {
        self.database
            .connection
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(database_error)?;
        let result = self.ingest_report_part_locked(raw_json, output_dir);
        let closing = if result.is_ok() { "COMMIT" } else { "ROLLBACK" };
        let closed = self
            .database
            .connection
            .execute_batch(closing)
            .map_err(database_error);
        let outcome = result?;
        closed?;
        Ok(outcome)
    }

    fn ingest_report_part_locked(
        &mut self,
        raw_json: &str,
        output_dir: Option<&Path>,
    ) -> VisionResult<IngestPartOutcome> {
        let part_sha = sha256_hex(raw_json.as_bytes());
        let part: VisionReportPartPayload = serde_json::from_str(raw_json.trim_start_matches('\u{feff}'))
            .map_err(|e| VisionError::invalid(format!("JSON de tranche invalide : {e}")))?;

        let mission = self
            .get_mission(&part.mission_id)?
            .ok_or_else(|| VisionError::not_found(format!("Mission `{}` inconnue.", part.mission_id)))?;

        let video = mission
            .videos
            .iter()
            .find(|video| video.video_ref == part.video_ref)
            .ok_or_else(|| {
                VisionError::invalid(format!(
                    "Vidéo `{}` absente de la mission `{}`.",
                    part.video_ref, part.mission_id
                ))
            })?;

        if let Some(ref declared_folder) = part.project_folder_id
            && !declared_folder.trim().is_empty()
            && !mission.project_folder_id.is_empty()
            && declared_folder.trim() != mission.project_folder_id
        {
            return Err(VisionError::conflict(format!(
                "Divergence projectFolderId : attendu `{}`, reçu `{}`.",
                mission.project_folder_id,
                declared_folder.trim()
            )));
        }

        let fingerprint_mismatch = part
            .source_fingerprint
            .as_deref()
            .map(str::trim)
            .filter(|fp| !fp.is_empty())
            .is_some_and(|fp| !mission.source_fingerprint.is_empty() && fp != mission.source_fingerprint);

        let already_final = matches!(
            mission.state,
            MissionState::Accepted | MissionState::Applied | MissionState::Cancelled
        ) || (mission.state == MissionState::WaitingHuman
            && !mission.assembled_report_sha256.is_empty());

        let now = now_ms();
        let part_id = format!("vp_{}", &Uuid::new_v4().simple().to_string()[..12]);

        if already_final || fingerprint_mismatch {
            self.database
                .connection
                .execute(
                    "INSERT OR IGNORE INTO vision_mission_parts
                     (part_id, mission_id, video_ref, part_key, part_kind, part_sha256, status, payload_json, validation_json, created_at_ms)
                     VALUES (?1,?2,?3,?4,?5,?6,'superseded',?7,'{}',?8)",
                    params![
                        part_id,
                        mission.mission_id,
                        part.video_ref,
                        part.part_key,
                        part.part_kind.as_str(),
                        part_sha,
                        raw_json,
                        now
                    ],
                )
                .map_err(database_error)?;
            return Ok(IngestPartOutcome {
                mission,
                part_status: "superseded".to_owned(),
                superseded: true,
                validation: None,
                assembled_report: None,
            });
        }

        let video_facts = facts_for_video(&mission.facts, video);
        let validation = validate_report_part(&part, &video_facts, mission.mission_kind);
        let part_status = match validation.outcome {
            ValidationOutcome::Accepted => "accepted",
            ValidationOutcome::Partial => "partial",
            ValidationOutcome::Rejected => "rejected",
        };
        let validation_json = serde_json::to_string(&validation).map_err(serialization_error)?;

        self.database
            .connection
            .execute(
                "INSERT OR IGNORE INTO vision_mission_parts
                 (part_id, mission_id, video_ref, part_key, part_kind, part_sha256, status, payload_json, validation_json, created_at_ms)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    part_id,
                    mission.mission_id,
                    part.video_ref,
                    part.part_key,
                    part.part_kind.as_str(),
                    part_sha,
                    part_status,
                    raw_json,
                    validation_json,
                    now
                ],
            )
            .map_err(database_error)?;

        let progress = self.mission_progress(&mission)?;
        let (assembled_sha, assembled_path) =
            self.write_completed_reports(&mission, &progress, output_dir)?;
        let assembled_report = if progress
            .videos
            .iter()
            .any(|video| video.complete && video.video_ref == part.video_ref)
        {
            Some(self.assemble_video_report(&mission, &part.video_ref)?)
        } else {
            None
        };

        let mut next_retry = mission.retry_count;
        let next_state = if progress.complete {
            MissionState::Accepted
        } else if mission.state == MissionState::RunningApi {
            // Le lanceur API enchaîne lui-même les passes suivantes.
            MissionState::RunningApi
        } else if validation.outcome == ValidationOutcome::Accepted {
            if mission.state == MissionState::InChat {
                MissionState::InChat
            } else {
                MissionState::Partial
            }
        } else {
            next_retry = next_retry.saturating_add(1);
            let allowed = MAX_PARTIAL_RETRIES.saturating_mul(mission.videos.len().max(1) as u32);
            if next_retry > allowed {
                MissionState::WaitingHuman
            } else if validation.outcome == ValidationOutcome::Partial {
                MissionState::Partial
            } else {
                MissionState::Rejected
            }
        };
        // L'empreinte n'existe que pour un rapport complet : elle sert de preuve de clôture.
        let (assembled_sha, assembled_path) = if progress.complete {
            (assembled_sha, assembled_path)
        } else {
            (String::new(), String::new())
        };
        let lease_until =
            (next_state == MissionState::RunningApi).then(|| now + DEFAULT_API_LEASE_MS);
        let chat_reserved_until = if next_state == MissionState::InChat {
            mission.chat_reserved_until_ms
        } else {
            None
        };

        let mut notes: Vec<String> = validation
            .issues
            .iter()
            .map(|issue| format!("[{}] {}", issue.code, issue.message))
            .collect();
        if !progress.complete {
            notes.insert(0, progress.summary_fr());
        }
        let last_error = notes.join(" ; ");

        self.database
            .connection
            .execute(
                "UPDATE vision_missions
                 SET state = ?1,
                     retry_count = ?2,
                     last_validation_json = ?3,
                     last_error = ?4,
                     assembled_report_sha256 = ?5,
                     assembled_report_path = ?6,
                     lease_until_ms = ?7,
                     chat_reserved_until_ms = ?8,
                     updated_at_ms = ?9
                 WHERE mission_id = ?10",
                params![
                    next_state.as_str(),
                    i64::from(next_retry),
                    validation_json,
                    last_error,
                    assembled_sha,
                    assembled_path,
                    lease_until,
                    chat_reserved_until,
                    now,
                    mission.mission_id
                ],
            )
            .map_err(database_error)?;

        self.database
            .connection
            .execute(
                "INSERT INTO vision_mission_attempts
                 (attempt_id, mission_id, attempt_number, engine, outcome, detail, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    format!("att_{}", &Uuid::new_v4().simple().to_string()[..10]),
                    mission.mission_id,
                    i64::from(mission.attempt.max(1)),
                    if mission.engine_used.is_empty() {
                        "ingest"
                    } else {
                        mission.engine_used.as_str()
                    },
                    part_status,
                    last_error,
                    now
                ],
            )
            .map_err(database_error)?;

        let updated = self
            .get_mission(&mission.mission_id)?
            .ok_or_else(|| VisionError::not_found("Mission mise à jour introuvable."))?;

        Ok(IngestPartOutcome {
            mission: updated,
            part_status: part_status.to_owned(),
            superseded: false,
            validation: Some(validation),
            assembled_report,
        })
    }

    /// Lecture bornée par section pour petits agents locaux (`vision show --section ...`),
    /// afin de ne jamais dépasser le budget de 6 000 o.
    pub fn show_section(
        &self,
        mission_id: &str,
        video_ref: Option<&str>,
        section: &str,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    ) -> VisionResult<Value> {
        let mission = self
            .get_mission(mission_id)?
            .ok_or_else(|| VisionError::not_found(format!("Mission `{mission_id}` inconnue.")))?;
        let target_ref = video_ref
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .or_else(|| mission.videos.first().map(|v| v.video_ref.as_str()))
            .ok_or_else(|| VisionError::invalid("Aucune vidéo référencée dans cette mission."))?;

        if !mission.videos.iter().any(|video| video.video_ref == target_ref) {
            return Err(VisionError::not_found(format!(
                "Vidéo `{target_ref}` absente de la mission `{mission_id}`."
            )));
        }
        let report = self.assemble_video_report(&mission, target_ref)?;
        let in_window = |start: i64, end: i64| -> bool {
            let after_from = from_ms.is_none_or(|f| end >= f);
            let before_to = to_ms.is_none_or(|t| start <= t);
            after_from && before_to
        };

        let payload = match section.trim() {
            "hook" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "hook",
                "hookSeconds": report.hook_seconds.into_iter().filter(|h| {
                    let s = i64::from(h.second) * 1_000;
                    in_window(s, s + 1_000)
                }).collect::<Vec<_>>(),
            }),
            "plans" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "plans",
                "shots": report.shots.into_iter().filter(|s| in_window(s.start_ms, s.end_ms)).collect::<Vec<_>>(),
            }),
            "son" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "son",
                "audio": report.audio,
            }),
            "corrections" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "corrections",
                "corrections": report.corrections.into_iter().filter(|c| in_window(c.start_ms, c.end_ms)).collect::<Vec<_>>(),
            }),
            "surpass" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "surpass",
                "surpassEntries": report.surpass_entries,
            }),
            "summary" => json!({
                "missionId": mission.mission_id,
                "videoRef": target_ref,
                "section": "summary",
                "state": mission.state,
                "progress": self.mission_progress(&mission)?.videos.iter().map(|video| json!({
                    "videoRef": video.video_ref,
                    "complete": video.complete,
                    "missingParts": video.missing_passes.iter().map(|p| p.part_key.as_str()).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "viewing": report.viewing,
                "narrative": report.narrative,
                "style": report.style,
                "retention": report.retention,
                "verticalNotes": report.vertical_notes,
                "unknowns": report.unknowns,
                "shotsCount": report.shots.len(),
                "correctionsCount": report.corrections.len(),
                "surpassCount": report.surpass_entries.len(),
                "unknownsCount": report.unknowns.len(),
            }),
            other => {
                return Err(VisionError::invalid(format!(
                    "Section inconnue `{other}` (attendu: summary | hook | plans | son | corrections | surpass)."
                )));
            }
        };
        Ok(payload)
    }
}

fn row_to_mission(row: &Row<'_>) -> rusqlite::Result<VisionMissionRecord> {
    let target_raw: String = row.get("target_kind")?;
    let kind_raw: String = row.get("mission_kind")?;
    let state_raw: String = row.get("state")?;
    let videos_raw: String = row.get("videos_json")?;
    let facts_raw: String = row.get("facts_json")?;
    let validation_raw: String = row.get("last_validation_json")?;

    Ok(VisionMissionRecord {
        mission_id: row.get("mission_id")?,
        dedup_key: row.get("dedup_key")?,
        account_id: row.get("account_id")?,
        channel_id: row.get("channel_id")?,
        project_id: row.get("project_id")?,
        project_folder_id: row.get("project_folder_id")?,
        target_kind: TargetKind::parse(&target_raw).unwrap_or(TargetKind::Project),
        mission_kind: MissionKind::parse(&kind_raw).unwrap_or(MissionKind::FinalAbAudit),
        title: row.get("title")?,
        state: MissionState::parse(&state_raw).unwrap_or(MissionState::Queued),
        attempt: row.get::<_, i64>("attempt")?.max(0) as u32,
        retry_count: row.get::<_, i64>("retry_count")?.max(0) as u32,
        engine_used: row.get("engine_used")?,
        rubric_sha256: row.get("rubric_sha256")?,
        source_fingerprint: row.get("source_fingerprint")?,
        videos: serde_json::from_str(&videos_raw).unwrap_or_default(),
        facts: serde_json::from_str(&facts_raw).unwrap_or_default(),
        last_validation: serde_json::from_str(&validation_raw).unwrap_or_else(|_| json!({})),
        last_error: row.get("last_error")?,
        assembled_report_sha256: row.get("assembled_report_sha256")?,
        assembled_report_path: row.get("assembled_report_path")?,
        lease_until_ms: row.get("lease_until_ms")?,
        chat_reserved_until_ms: row.get("chat_reserved_until_ms")?,
        previously_copied: row.get::<_, i64>("previously_copied")? != 0,
        created_at_ms: row.get("created_at_ms")?,
        updated_at_ms: row.get("updated_at_ms")?,
    })
}
