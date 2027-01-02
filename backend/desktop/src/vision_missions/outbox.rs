//! Boîte d'envoi Cloud `_vision_outbox/` (Lot V6) :
//! - Publie un Cloud Review Pack autonome (`preview.mp4`, `storyboard.zip` optionnel,
//!   `INSTRUCTIONS.md`, `manifest.json`) dans `_vision_outbox/<projectId>/` et maintient
//!   `_vision_outbox/INDEX.json` en dernier (ordre atomique strict) ;
//! - Protège le quota Google Drive pour 10+ projets actifs simultanément :
//!   plafond de 4 projets avec binaires lourds et 180 Mio cumulés, éviction LRU déterministe
//!   et politique anti-corbeille (DELETE permanent en API v3, troncature 0 o en Drive Desktop) ;
//! - Déduplique les publications identiques (`dedupFingerprint`) sauf si `force == true`.

use super::contract::{MissionKind, MissionState};
use super::preview::{VISION_PREVIEW_SHORT_SIDE_PX, VISION_PREVIEW_ULTRA_LIGHT_SHORT_SIDE_PX};
use super::rubric::{build_mission_rubric, build_outbox_instructions_markdown};
use super::store::{VisionMissionRecord, VisionMissionStore};
use super::{VisionError, VisionResult, now_ms, sha256_hex};
use crate::editing_studio::storyboard::sheet::storyboard_cache_dir;
use crate::google_drive::api_v3::GoogleDriveApiV3Backend;
use crate::google_drive::backend::DriveSyncBackend;
use crate::google_drive::desktop_folder::DesktopFolderBackend;
use crate::google_drive::{DriveBackendKind, GoogleDriveConfig, load_config};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub const VISION_OUTBOX_FOLDER: &str = "_vision_outbox";
pub const OUTBOX_SCHEMA_VERSION: u32 = 1;
pub const MAX_OUTBOX_BINARY_PROJECTS: usize = 4;
pub const MAX_OUTBOX_TOTAL_BYTES: u64 = 180 * 1024 * 1024;
pub const OUTBOX_BINARY_TTL_MS: i64 = 48 * 60 * 60 * 1_000;

const INDEX_FILE_NAME: &str = "INDEX.json";
const MANIFEST_FILE_NAME: &str = "manifest.json";
const INSTRUCTIONS_FILE_NAME: &str = "INSTRUCTIONS.md";
const PREVIEW_FILE_NAME: &str = "preview.mp4";
const STORYBOARD_FILE_NAME: &str = "storyboard.zip";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxFileMeta {
    pub name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxManifest {
    pub schema_version: u32,
    pub status: String,
    pub project_id: String,
    pub project_slot: String,
    pub project_title: String,
    pub mission_id: String,
    pub mission_kind: MissionKind,
    pub composition_id: Option<String>,
    pub composition_revision: Option<u64>,
    pub rubric_sha256: String,
    pub dedup_fingerprint: String,
    pub resolution: u32,
    pub pushed_at_ms: i64,
    pub expires_at_ms: i64,
    pub binaries_present: bool,
    pub total_binary_bytes: u64,
    pub return_inbox_folder: String,
    pub files: Vec<OutboxFileMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxIndexEntry {
    pub project_id: String,
    pub project_slot: String,
    pub project_title: String,
    pub mission_id: String,
    pub mission_kind: MissionKind,
    pub status: String,
    pub resolution: u32,
    pub pushed_at_ms: i64,
    pub expires_at_ms: i64,
    pub binaries_present: bool,
    pub total_binary_bytes: u64,
    pub dedup_fingerprint: String,
    pub manifest_path: String,
    pub instructions_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxIndex {
    pub schema_version: u32,
    pub updated_at_ms: i64,
    pub max_binary_projects: usize,
    pub max_total_bytes: u64,
    pub active_binary_projects: usize,
    pub total_binary_bytes: u64,
    pub projects: Vec<OutboxIndexEntry>,
}

impl Default for OutboxIndex {
    fn default() -> Self {
        Self {
            schema_version: OUTBOX_SCHEMA_VERSION,
            updated_at_ms: 0,
            max_binary_projects: MAX_OUTBOX_BINARY_PROJECTS,
            max_total_bytes: MAX_OUTBOX_TOTAL_BYTES,
            active_binary_projects: 0,
            total_binary_bytes: 0,
            projects: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OutboxPushRequest {
    pub mission_id: Option<String>,
    pub project_id: Option<String>,
    pub composition_id: Option<String>,
    pub resolution: u32,
    pub include_storyboard: bool,
    pub force: bool,
    pub storyboard_zip_path: Option<String>,
}

impl Default for OutboxPushRequest {
    fn default() -> Self {
        Self {
            mission_id: None,
            project_id: None,
            composition_id: None,
            resolution: VISION_PREVIEW_SHORT_SIDE_PX,
            include_storyboard: true,
            force: false,
            storyboard_zip_path: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxPushReceipt {
    pub mission_id: String,
    pub project_id: String,
    pub project_slot: String,
    pub backend_used: String,
    pub deduplicated: bool,
    pub resolution: u32,
    pub preview_bytes: u64,
    pub storyboard_bytes: u64,
    pub total_binary_bytes: u64,
    pub evicted_projects: Vec<String>,
    pub warnings: Vec<String>,
    pub manifest: OutboxManifest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxStatusReport {
    pub backend_used: String,
    pub drive_disconnected: bool,
    pub active_binary_projects: usize,
    pub max_binary_projects: usize,
    pub total_binary_bytes: u64,
    pub max_total_bytes: u64,
    pub projects: Vec<OutboxIndexEntry>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxPurgeReport {
    pub backend_used: String,
    pub purged_projects: Vec<String>,
    pub freed_bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct OutboxQuotaLimits {
    pub max_binary_projects: usize,
    pub max_total_bytes: u64,
    pub binary_ttl_ms: i64,
}

impl Default for OutboxQuotaLimits {
    fn default() -> Self {
        Self {
            max_binary_projects: MAX_OUTBOX_BINARY_PROJECTS,
            max_total_bytes: MAX_OUTBOX_TOTAL_BYTES,
            binary_ttl_ms: OUTBOX_BINARY_TTL_MS,
        }
    }
}

/// Normalise un identifiant de projet en nom de sous-dossier sûr pour `_vision_outbox/<slot>/`.
pub fn sanitize_project_slot(project_id: &str) -> String {
    let cleaned: String = project_id
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "project".to_owned()
    } else {
        cleaned
    }
}

fn normalize_resolution(raw: u32) -> u32 {
    if raw == VISION_PREVIEW_ULTRA_LIGHT_SHORT_SIDE_PX {
        VISION_PREVIEW_ULTRA_LIGHT_SHORT_SIDE_PX
    } else {
        VISION_PREVIEW_SHORT_SIDE_PX
    }
}

fn open_outbox_backend(
    config: &GoogleDriveConfig,
) -> Result<(Box<dyn DriveSyncBackend>, String, Vec<String>), String> {
    let mut warnings = Vec::new();
    match config.backend {
        DriveBackendKind::ApiV3 => {
            if !config.api_v3_client_id.trim().is_empty() {
                let api = GoogleDriveApiV3Backend::new(
                    &config.api_v3_client_id,
                    &config.api_v3_root_folder_id,
                    config.api_v3_convert_google_docs,
                );
                match api.probe() {
                    Ok(_) => return Ok((Box::new(api), "api_v3".to_owned(), warnings)),
                    Err(api_err) => {
                        if config.fallback_to_desktop && !config.desktop_root_path.trim().is_empty()
                            && let Ok(desktop) = DesktopFolderBackend::new(&config.desktop_root_path)
                            && desktop.probe().is_ok()
                        {
                            warnings.push(format!(
                                "API Drive v3 indisponible ({api_err}) : bascule sur Drive Desktop."
                            ));
                            return Ok((Box::new(desktop), "desktop_folder".to_owned(), warnings));
                        }
                        return Err(format!("Google Drive API v3 inaccessible : {api_err}"));
                    }
                }
            }
            if !config.desktop_root_path.trim().is_empty() {
                let desktop = DesktopFolderBackend::new(&config.desktop_root_path)?;
                desktop.probe()?;
                return Ok((Box::new(desktop), "desktop_folder".to_owned(), warnings));
            }
            Err("Google Drive n'est pas configuré (ni API v3 ni Drive Desktop).".to_owned())
        }
        DriveBackendKind::DesktopFolder => {
            let desktop = DesktopFolderBackend::new(&config.desktop_root_path)?;
            desktop.probe()?;
            Ok((Box::new(desktop), "desktop_folder".to_owned(), warnings))
        }
    }
}

fn read_outbox_index(backend: &dyn DriveSyncBackend) -> VisionResult<OutboxIndex> {
    let raw = backend
        .read_mailbox_file(VISION_OUTBOX_FOLDER, INDEX_FILE_NAME)
        .map_err(|e| VisionError::new("drive_io_error", e))?;
    let Some(bytes) = raw else {
        return Ok(OutboxIndex::default());
    };
    Ok(serde_json::from_slice::<OutboxIndex>(&bytes).unwrap_or_default())
}

fn write_outbox_index(
    backend: &dyn DriveSyncBackend,
    index: &mut OutboxIndex,
    limits: OutboxQuotaLimits,
    current_ms: i64,
) -> VisionResult<()> {
    index.schema_version = OUTBOX_SCHEMA_VERSION;
    index.updated_at_ms = current_ms;
    index.max_binary_projects = limits.max_binary_projects;
    index.max_total_bytes = limits.max_total_bytes;
    index.active_binary_projects = index.projects.iter().filter(|p| p.binaries_present).count();
    index.total_binary_bytes = index
        .projects
        .iter()
        .filter(|p| p.binaries_present)
        .map(|p| p.total_binary_bytes)
        .sum();
    index
        .projects
        .sort_by(|a, b| b.pushed_at_ms.cmp(&a.pushed_at_ms).then_with(|| a.project_id.cmp(&b.project_id)));
    let bytes = serde_json::to_vec_pretty(index)
        .map_err(|e| VisionError::new("serialization_error", e.to_string()))?;
    backend
        .write_mailbox_file(VISION_OUTBOX_FOLDER, INDEX_FILE_NAME, &bytes)
        .map_err(|e| VisionError::new("drive_io_error", e))
}

fn find_latest_cached_storyboard_zip(project_id: &str) -> Option<PathBuf> {
    let dir = storyboard_cache_dir(project_id);
    let entries = fs::read_dir(&dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_zip = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        if !is_zip {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().is_none_or(|(prev, _)| modified > *prev) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, path)| path)
}

fn resolve_preview_path_from_mission(mission: &VisionMissionRecord) -> Option<PathBuf> {
    mission
        .videos
        .iter()
        .find(|v| v.is_our_video && v.local_path.as_deref().is_some_and(|p| !p.trim().is_empty()))
        .or_else(|| {
            mission
                .videos
                .iter()
                .find(|v| v.local_path.as_deref().is_some_and(|p| !p.trim().is_empty()))
        })
        .and_then(|v| v.local_path.as_deref())
        .map(PathBuf::from)
}

fn purge_slot_binaries(
    backend: &dyn DriveSyncBackend,
    entry: &mut OutboxIndexEntry,
    current_ms: i64,
    warnings: &mut Vec<String>,
) -> u64 {
    if !entry.binaries_present {
        return 0;
    }
    let freed = entry.total_binary_bytes;
    for bin_name in [PREVIEW_FILE_NAME, STORYBOARD_FILE_NAME] {
        let rel = format!("{}/{bin_name}", entry.project_slot);
        if let Err(err) = backend.delete_mailbox_file(VISION_OUTBOX_FOLDER, &rel) {
            warnings.push(format!("Suppression `{rel}` : {err}"));
        }
    }
    let manifest_rel = format!("{}/{MANIFEST_FILE_NAME}", entry.project_slot);
    if let Ok(Some(raw)) = backend.read_mailbox_file(VISION_OUTBOX_FOLDER, &manifest_rel)
        && let Ok(mut manifest) = serde_json::from_slice::<OutboxManifest>(&raw)
    {
        manifest.status = "purged".to_owned();
        manifest.binaries_present = false;
        manifest.total_binary_bytes = 0;
        for f in &mut manifest.files {
            if f.name == PREVIEW_FILE_NAME || f.name == STORYBOARD_FILE_NAME {
                f.present = false;
                f.size_bytes = 0;
            }
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&manifest) {
            let _ = backend.write_mailbox_file(VISION_OUTBOX_FOLDER, &manifest_rel, &bytes);
        }
    }
    entry.status = "purged".to_owned();
    entry.binaries_present = false;
    entry.total_binary_bytes = 0;
    if entry.expires_at_ms > current_ms {
        entry.expires_at_ms = current_ms;
    }
    freed
}

/// Applique la politique de quota multi-projets (LRU déterministe) avant/après publication.
/// Priorité d'éviction :
/// 1. Missions terminées (`accepted` / `applied` / `cancelled`) ;
/// 2. Packs expirés (`expires_at_ms <= current_ms`) ;
/// 3. Plus anciens `pushed_at_ms` hors projet courant.
pub fn enforce_outbox_quota_with_backend(
    backend: &dyn DriveSyncBackend,
    index: &mut OutboxIndex,
    protected_project_id: &str,
    completed_mission_ids: &HashSet<String>,
    limits: OutboxQuotaLimits,
    current_ms: i64,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let mut evicted = Vec::new();
    loop {
        let active_count = index.projects.iter().filter(|p| p.binaries_present).count();
        let active_bytes: u64 = index
            .projects
            .iter()
            .filter(|p| p.binaries_present)
            .map(|p| p.total_binary_bytes)
            .sum();
        if active_count <= limits.max_binary_projects && active_bytes <= limits.max_total_bytes {
            break;
        }
        let candidate_idx = index
            .projects
            .iter()
            .enumerate()
            .filter(|(_, p)| p.binaries_present && p.project_id != protected_project_id)
            .min_by_key(|(_, p)| {
                let tier = if completed_mission_ids.contains(&p.mission_id) {
                    0_u8
                } else if p.expires_at_ms <= current_ms {
                    1_u8
                } else {
                    2_u8
                };
                (tier, p.pushed_at_ms, p.project_id.clone())
            })
            .map(|(idx, _)| idx);

        let Some(idx) = candidate_idx else {
            break;
        };
        let pid = index.projects[idx].project_id.clone();
        let _ = purge_slot_binaries(backend, &mut index.projects[idx], current_ms, warnings);
        evicted.push(pid);
    }
    evicted
}

fn completed_mission_set(store: &VisionMissionStore) -> HashSet<String> {
    store
        .list_missions(None, None, None)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| {
            matches!(
                m.state,
                MissionState::Accepted | MissionState::Applied | MissionState::Cancelled
            )
        })
        .map(|m| m.mission_id)
        .collect()
}

/// Publie un Cloud Review Pack dans `_vision_outbox/<projectId>/` via un backend injecté
/// (utilisé en production et par les tests unitaires hors-ligne).
#[allow(clippy::too_many_arguments)]
pub fn push_mission_with_backend(
    backend: &dyn DriveSyncBackend,
    backend_name: &str,
    mission: &VisionMissionRecord,
    preview_bytes: &[u8],
    storyboard_bytes: Option<&[u8]>,
    resolution: u32,
    composition_id: Option<String>,
    composition_revision: Option<u64>,
    force: bool,
    completed_mission_ids: &HashSet<String>,
    limits: OutboxQuotaLimits,
    current_ms: i64,
    mut warnings: Vec<String>,
) -> VisionResult<OutboxPushReceipt> {
    let resolution = normalize_resolution(resolution);
    let project_id = if mission.project_id.trim().is_empty() {
        mission.mission_id.clone()
    } else {
        mission.project_id.clone()
    };
    let project_slot = sanitize_project_slot(&project_id);
    let preview_sha = sha256_hex(preview_bytes);
    let sb_sha = storyboard_bytes.map(sha256_hex).unwrap_or_default();
    let rubric = build_mission_rubric(
        &mission.mission_id,
        mission.mission_kind,
        &mission.videos,
        &mission.facts,
    );
    let dedup_raw = format!(
        "{}|{}|{}|{}|{}|{}",
        mission.mission_id,
        resolution,
        preview_sha,
        sb_sha,
        rubric.sha256,
        composition_revision.unwrap_or(0)
    );
    let dedup_fingerprint = sha256_hex(dedup_raw.as_bytes());

    let mut index = read_outbox_index(backend)?;
    let manifest_rel = format!("{project_slot}/{MANIFEST_FILE_NAME}");
    let instructions_rel = format!("{project_slot}/{INSTRUCTIONS_FILE_NAME}");

    if !force
        && let Some(existing_entry) = index
            .projects
            .iter()
            .find(|p| p.project_id == project_id && p.binaries_present)
        && existing_entry.dedup_fingerprint == dedup_fingerprint
        && let Ok(Some(raw_manifest)) = backend.read_mailbox_file(VISION_OUTBOX_FOLDER, &manifest_rel)
        && let Ok(existing_manifest) = serde_json::from_slice::<OutboxManifest>(&raw_manifest)
    {
        return Ok(OutboxPushReceipt {
            mission_id: mission.mission_id.clone(),
            project_id,
            project_slot,
            backend_used: backend_name.to_owned(),
            deduplicated: true,
            resolution,
            preview_bytes: preview_bytes.len() as u64,
            storyboard_bytes: storyboard_bytes.map_or(0, |b| b.len() as u64),
            total_binary_bytes: existing_manifest.total_binary_bytes,
            evicted_projects: Vec::new(),
            warnings,
            manifest: existing_manifest,
        });
    }

    // 1. Écrire les binaires lourds et INSTRUCTIONS.md AVANT manifest.json (ordre atomique).
    let preview_rel = format!("{project_slot}/{PREVIEW_FILE_NAME}");
    backend
        .write_mailbox_file(VISION_OUTBOX_FOLDER, &preview_rel, preview_bytes)
        .map_err(|e| VisionError::new("drive_io_error", e))?;

    let mut files = vec![OutboxFileMeta {
        name: PREVIEW_FILE_NAME.to_owned(),
        size_bytes: preview_bytes.len() as u64,
        sha256: preview_sha,
        present: true,
    }];

    let sb_size = if let Some(sb) = storyboard_bytes {
        let sb_rel = format!("{project_slot}/{STORYBOARD_FILE_NAME}");
        backend
            .write_mailbox_file(VISION_OUTBOX_FOLDER, &sb_rel, sb)
            .map_err(|e| VisionError::new("drive_io_error", e))?;
        files.push(OutboxFileMeta {
            name: STORYBOARD_FILE_NAME.to_owned(),
            size_bytes: sb.len() as u64,
            sha256: sb_sha,
            present: true,
        });
        sb.len() as u64
    } else {
        // S'assurer qu'un ancien storyboard.zip obsolète ne traîne pas dans ce slot.
        let sb_rel = format!("{project_slot}/{STORYBOARD_FILE_NAME}");
        let _ = backend.delete_mailbox_file(VISION_OUTBOX_FOLDER, &sb_rel);
        0
    };

    let instructions_md = build_outbox_instructions_markdown(
        &mission.mission_id,
        &project_id,
        &mission.title,
        mission.mission_kind,
        resolution,
        storyboard_bytes.is_some(),
        &rubric,
    );
    let instructions_bytes = instructions_md.as_bytes();
    backend
        .write_mailbox_file(VISION_OUTBOX_FOLDER, &instructions_rel, instructions_bytes)
        .map_err(|e| VisionError::new("drive_io_error", e))?;
    files.push(OutboxFileMeta {
        name: INSTRUCTIONS_FILE_NAME.to_owned(),
        size_bytes: instructions_bytes.len() as u64,
        sha256: sha256_hex(instructions_bytes),
        present: true,
    });

    // 2. Écrire manifest.json (status = "ready") une fois tous les fichiers présents.
    let total_binary_bytes = (preview_bytes.len() as u64).saturating_add(sb_size);
    let expires_at_ms = current_ms.saturating_add(limits.binary_ttl_ms);
    let manifest = OutboxManifest {
        schema_version: OUTBOX_SCHEMA_VERSION,
        status: "ready".to_owned(),
        project_id: project_id.clone(),
        project_slot: project_slot.clone(),
        project_title: mission.title.clone(),
        mission_id: mission.mission_id.clone(),
        mission_kind: mission.mission_kind,
        composition_id,
        composition_revision,
        rubric_sha256: rubric.sha256,
        dedup_fingerprint: dedup_fingerprint.clone(),
        resolution,
        pushed_at_ms: current_ms,
        expires_at_ms,
        binaries_present: true,
        total_binary_bytes,
        return_inbox_folder: super::inbox_watcher::VISION_INBOX_FOLDER.to_owned(),
        files,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| VisionError::new("serialization_error", e.to_string()))?;
    backend
        .write_mailbox_file(VISION_OUTBOX_FOLDER, &manifest_rel, &manifest_bytes)
        .map_err(|e| VisionError::new("drive_io_error", e))?;

    // 3. Mettre à jour INDEX.json + appliquer l'éviction LRU (cap 4 projets / 180 Mio).
    let entry = OutboxIndexEntry {
        project_id: project_id.clone(),
        project_slot: project_slot.clone(),
        project_title: mission.title.clone(),
        mission_id: mission.mission_id.clone(),
        mission_kind: mission.mission_kind,
        status: "ready".to_owned(),
        resolution,
        pushed_at_ms: current_ms,
        expires_at_ms,
        binaries_present: true,
        total_binary_bytes,
        dedup_fingerprint,
        manifest_path: manifest_rel,
        instructions_path: instructions_rel,
    };
    if let Some(existing) = index.projects.iter_mut().find(|p| p.project_id == project_id) {
        *existing = entry;
    } else {
        index.projects.push(entry);
    }

    let evicted_projects = enforce_outbox_quota_with_backend(
        backend,
        &mut index,
        &project_id,
        completed_mission_ids,
        limits,
        current_ms,
        &mut warnings,
    );
    write_outbox_index(backend, &mut index, limits, current_ms)?;

    Ok(OutboxPushReceipt {
        mission_id: mission.mission_id.clone(),
        project_id,
        project_slot,
        backend_used: backend_name.to_owned(),
        deduplicated: false,
        resolution,
        preview_bytes: preview_bytes.len() as u64,
        storyboard_bytes: sb_size,
        total_binary_bytes,
        evicted_projects,
        warnings,
        manifest,
    })
}

/// Point d'entrée production : publie une mission existante dans `_vision_outbox/<projectId>/`.
pub fn push_mission_to_outbox(
    store: &mut VisionMissionStore,
    req: &OutboxPushRequest,
) -> VisionResult<OutboxPushReceipt> {
    let mission = if let Some(mid) = req.mission_id.as_deref().filter(|s| !s.trim().is_empty()) {
        store
            .get_mission(mid)?
            .ok_or_else(|| VisionError::not_found(format!("Mission Vision `{mid}` introuvable.")))?
    } else if let Some(pid) = req.project_id.as_deref().filter(|s| !s.trim().is_empty()) {
        store
            .list_missions(None, Some(pid), None)?
            .into_iter()
            .next()
            .ok_or_else(|| {
                VisionError::not_found(format!(
                    "Aucune mission Vision trouvée pour le projet `{pid}`."
                ))
            })?
    } else {
        return Err(VisionError::invalid(
            "missionId ou projectId requis pour publier vers `_vision_outbox/`.",
        ));
    };

    let preview_path = resolve_preview_path_from_mission(&mission).ok_or_else(|| {
        VisionError::invalid(
            "Aucun aperçu MP4 local attaché à cette mission. Lance d'abord un rendu d'aperçu ou un audit projet.",
        )
    })?;
    let preview_bytes = fs::read(&preview_path).map_err(|e| {
        VisionError::new(
            "io_error",
            format!("Lecture aperçu `{}` impossible : {e}", preview_path.display()),
        )
    })?;

    let mut warnings = Vec::new();
    let storyboard_bytes = if req.include_storyboard {
        let candidate = req
            .storyboard_zip_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| find_latest_cached_storyboard_zip(&mission.project_id));
        match candidate {
            Some(path) => match fs::read(&path) {
                Ok(bytes) => Some(bytes),
                Err(err) => {
                    warnings.push(format!(
                        "Storyboard ZIP `{}` illisible ({err}) : envoi poursuivi sans storyboard.",
                        path.display()
                    ));
                    None
                }
            },
            None => {
                warnings.push(
                    "Aucun `storyboard.zip` déjà exporté pour ce projet : envoi de `preview.mp4` + `INSTRUCTIONS.md`."
                        .to_owned(),
                );
                None
            }
        }
    } else {
        None
    };

    let config = load_config(&store.database)
        .map_err(|e| VisionError::new("drive_config_error", e))?;
    let (backend, backend_name, backend_warnings) =
        open_outbox_backend(&config).map_err(|e| VisionError::new("drive_disconnected", e))?;
    warnings.extend(backend_warnings);

    let completed = completed_mission_set(store);
    push_mission_with_backend(
        backend.as_ref(),
        &backend_name,
        &mission,
        &preview_bytes,
        storyboard_bytes.as_deref(),
        req.resolution,
        req.composition_id.clone(),
        None,
        req.force,
        &completed,
        OutboxQuotaLimits::default(),
        now_ms(),
        warnings,
    )
}

/// Retourne l'état courant du pool `_vision_outbox/` (filtrable par `project_id`).
pub fn outbox_status(
    store: &VisionMissionStore,
    project_id: Option<&str>,
) -> VisionResult<OutboxStatusReport> {
    let config = load_config(&store.database)
        .map_err(|e| VisionError::new("drive_config_error", e))?;
    let (backend, backend_name, warnings) = match open_outbox_backend(&config) {
        Ok(res) => res,
        Err(err) => {
            return Ok(OutboxStatusReport {
                backend_used: "none".to_owned(),
                drive_disconnected: true,
                active_binary_projects: 0,
                max_binary_projects: MAX_OUTBOX_BINARY_PROJECTS,
                total_binary_bytes: 0,
                max_total_bytes: MAX_OUTBOX_TOTAL_BYTES,
                projects: Vec::new(),
                warnings: vec![err],
            });
        }
    };
    outbox_status_with_backend(backend.as_ref(), &backend_name, project_id, warnings)
}

pub fn outbox_status_with_backend(
    backend: &dyn DriveSyncBackend,
    backend_name: &str,
    project_id: Option<&str>,
    warnings: Vec<String>,
) -> VisionResult<OutboxStatusReport> {
    let index = read_outbox_index(backend)?;
    let filter_pid = project_id.map(str::trim).filter(|s| !s.is_empty());
    let projects: Vec<OutboxIndexEntry> = index
        .projects
        .into_iter()
        .filter(|p| filter_pid.is_none_or(|pid| p.project_id == pid))
        .collect();
    Ok(OutboxStatusReport {
        backend_used: backend_name.to_owned(),
        drive_disconnected: false,
        active_binary_projects: index.active_binary_projects,
        max_binary_projects: index.max_binary_projects,
        total_binary_bytes: index.total_binary_bytes,
        max_total_bytes: index.max_total_bytes,
        projects,
        warnings,
    })
}

/// Purge les binaires lourds (`preview.mp4`, `storyboard.zip`) d'un projet donné
/// tout en conservant son entrée légère (`INSTRUCTIONS.md`, `manifest.json` en statut `purged`).
pub fn purge_project_outbox_binaries(
    store: &VisionMissionStore,
    project_id: &str,
) -> VisionResult<OutboxPurgeReport> {
    let config = load_config(&store.database)
        .map_err(|e| VisionError::new("drive_config_error", e))?;
    let (backend, backend_name, warnings) =
        open_outbox_backend(&config).map_err(|e| VisionError::new("drive_disconnected", e))?;
    purge_outbox_with_backend(
        backend.as_ref(),
        &backend_name,
        Some(project_id),
        OutboxQuotaLimits::default(),
        now_ms(),
        warnings,
    )
}

/// Purge les binaires lourds de tous les projets présents dans `_vision_outbox/`.
pub fn purge_all_outbox_binaries(store: &VisionMissionStore) -> VisionResult<OutboxPurgeReport> {
    let config = load_config(&store.database)
        .map_err(|e| VisionError::new("drive_config_error", e))?;
    let (backend, backend_name, warnings) =
        open_outbox_backend(&config).map_err(|e| VisionError::new("drive_disconnected", e))?;
    purge_outbox_with_backend(
        backend.as_ref(),
        &backend_name,
        None,
        OutboxQuotaLimits::default(),
        now_ms(),
        warnings,
    )
}

pub fn purge_outbox_with_backend(
    backend: &dyn DriveSyncBackend,
    backend_name: &str,
    project_id: Option<&str>,
    limits: OutboxQuotaLimits,
    current_ms: i64,
    mut warnings: Vec<String>,
) -> VisionResult<OutboxPurgeReport> {
    let mut index = read_outbox_index(backend)?;
    let filter_pid = project_id.map(str::trim).filter(|s| !s.is_empty());
    let mut purged_projects = Vec::new();
    let mut freed_bytes = 0_u64;

    for entry in &mut index.projects {
        if filter_pid.is_some_and(|pid| entry.project_id != pid) {
            continue;
        }
        if entry.binaries_present {
            freed_bytes = freed_bytes.saturating_add(purge_slot_binaries(
                backend,
                entry,
                current_ms,
                &mut warnings,
            ));
            purged_projects.push(entry.project_id.clone());
        }
    }
    if !purged_projects.is_empty() {
        write_outbox_index(backend, &mut index, limits, current_ms)?;
    }

    Ok(OutboxPurgeReport {
        backend_used: backend_name.to_owned(),
        purged_projects,
        freed_bytes,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision_missions::contract::{MissionVideoRef, SourceKind, TargetKind};
    use crate::vision_missions::facts::LocalVideoFacts;
    struct TestTempDir(std::path::PathBuf);

    impl TestTempDir {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn tempdir() -> std::io::Result<TestTempDir> {
        let dir = std::env::temp_dir().join(format!(
            "tc-vision-outbox-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir)?;
        Ok(TestTempDir(dir))
    }

    fn sample_mission(project_id: &str, mission_id: &str, state: MissionState) -> VisionMissionRecord {
        VisionMissionRecord {
            mission_id: mission_id.to_owned(),
            dedup_key: format!("dedup_{mission_id}"),
            account_id: "acc_1".to_owned(),
            channel_id: "ch_1".to_owned(),
            project_id: project_id.to_owned(),
            project_folder_id: project_id.to_owned(),
            target_kind: TargetKind::Project,
            mission_kind: MissionKind::FinalAbAudit,
            title: format!("Projet {project_id}"),
            state,
            attempt: 0,
            retry_count: 0,
            engine_used: String::new(),
            rubric_sha256: String::new(),
            source_fingerprint: "fp".to_owned(),
            videos: vec![MissionVideoRef {
                video_ref: "full_preview".to_owned(),
                source_kind: SourceKind::CompositionPreview,
                label: "Aperçu 360p".to_owned(),
                creator_id: None,
                creator_title: None,
                url: None,
                local_path: Some("preview.mp4".to_owned()),
                duration_ms: 45_000,
                is_our_video: true,
                is_vertical_short: false,
            }],
            facts: LocalVideoFacts::default(),
            last_validation: serde_json::Value::Null,
            last_error: String::new(),
            assembled_report_sha256: String::new(),
            assembled_report_path: String::new(),
            lease_until_ms: None,
            chat_reserved_until_ms: None,
            previously_copied: false,
            created_at_ms: 1_000,
            updated_at_ms: 1_000,
        }
    }

    #[test]
    fn atomic_publish_writes_pack_manifest_and_index() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");
        let mission = sample_mission("prj_alpha", "vis_alpha", MissionState::ReadyChat);
        let receipt = push_mission_with_backend(
            &backend,
            "desktop_folder",
            &mission,
            b"FAKE_MP4_BYTES_360P",
            Some(b"FAKE_ZIP_BYTES"),
            360,
            Some("comp_1".to_owned()),
            Some(7),
            false,
            &HashSet::new(),
            OutboxQuotaLimits::default(),
            10_000,
            Vec::new(),
        )
        .expect("push should succeed");

        assert!(!receipt.deduplicated);
        assert_eq!(receipt.manifest.status, "ready");
        assert_eq!(receipt.manifest.resolution, 360);
        assert!(receipt.manifest.binaries_present);
        assert_eq!(receipt.manifest.files.len(), 3);
        let outbox_dir = dir.path().join(VISION_OUTBOX_FOLDER);
        assert!(outbox_dir.join("INDEX.json").is_file());
        assert!(outbox_dir.join("prj_alpha/preview.mp4").is_file());
        assert!(outbox_dir.join("prj_alpha/storyboard.zip").is_file());
        assert!(outbox_dir.join("prj_alpha/INSTRUCTIONS.md").is_file());
        assert!(outbox_dir.join("prj_alpha/manifest.json").is_file());
        let instructions =
            fs::read_to_string(outbox_dir.join("prj_alpha/INSTRUCTIONS.md")).expect("instructions");
        assert!(instructions.contains("_vision_inbox/"));
        assert!(instructions.contains("vis_alpha"));
    }

    #[test]
    fn deduplicates_identical_push_unless_forced() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");
        let mission = sample_mission("prj_dedup", "vis_dedup", MissionState::ReadyChat);

        let first = push_mission_with_backend(
            &backend,
            "desktop_folder",
            &mission,
            b"SAME_MP4",
            None,
            240,
            None,
            Some(3),
            false,
            &HashSet::new(),
            OutboxQuotaLimits::default(),
            10_000,
            Vec::new(),
        )
        .expect("first push");
        assert!(!first.deduplicated);

        let second = push_mission_with_backend(
            &backend,
            "desktop_folder",
            &mission,
            b"SAME_MP4",
            None,
            240,
            None,
            Some(3),
            false,
            &HashSet::new(),
            OutboxQuotaLimits::default(),
            20_000,
            Vec::new(),
        )
        .expect("second push");
        assert!(second.deduplicated);

        let forced = push_mission_with_backend(
            &backend,
            "desktop_folder",
            &mission,
            b"SAME_MP4",
            None,
            240,
            None,
            Some(3),
            true,
            &HashSet::new(),
            OutboxQuotaLimits::default(),
            30_000,
            Vec::new(),
        )
        .expect("forced push");
        assert!(!forced.deduplicated);
    }

    #[test]
    fn ten_projects_enforce_max_four_binary_slots_via_lru() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");

        for i in 1..=10 {
            let pid = format!("prj_{i:02}");
            let mid = format!("vis_{i:02}");
            let mission = sample_mission(&pid, &mid, MissionState::ReadyChat);
            let _ = push_mission_with_backend(
                &backend,
                "desktop_folder",
                &mission,
                &vec![b'A'; 1024],
                Some(&vec![b'Z'; 512]),
                240,
                None,
                Some(i as u64),
                false,
                &HashSet::new(),
                OutboxQuotaLimits::default(),
                i as i64 * 1_000,
                Vec::new(),
            )
            .expect("push project");
        }

        let status = outbox_status_with_backend(&backend, "desktop_folder", None, Vec::new())
            .expect("status");
        assert_eq!(status.projects.len(), 10);
        assert_eq!(status.active_binary_projects, MAX_OUTBOX_BINARY_PROJECTS);
        let active_ids: Vec<&str> = status
            .projects
            .iter()
            .filter(|p| p.binaries_present)
            .map(|p| p.project_id.as_str())
            .collect();
        assert_eq!(active_ids, vec!["prj_10", "prj_09", "prj_08", "prj_07"]);
        assert!(!dir.path().join("_vision_outbox/prj_01/preview.mp4").exists());
        assert!(dir.path().join("_vision_outbox/prj_01/INSTRUCTIONS.md").is_file());
        assert!(dir.path().join("_vision_outbox/prj_10/preview.mp4").is_file());
    }

    #[test]
    fn accepted_missions_are_evicted_before_active_ones() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");
        let limits = OutboxQuotaLimits {
            max_binary_projects: 2,
            max_total_bytes: 100_000,
            binary_ttl_ms: OUTBOX_BINARY_TTL_MS,
        };

        let m1 = sample_mission("prj_1", "vis_1", MissionState::ReadyChat);
        let m2 = sample_mission("prj_2", "vis_2", MissionState::Accepted);
        let m3 = sample_mission("prj_3", "vis_3", MissionState::ReadyChat);

        push_mission_with_backend(
            &backend, "desktop_folder", &m1, b"1111", None, 360, None, None, false,
            &HashSet::new(), limits, 1_000, Vec::new(),
        ).unwrap();
        push_mission_with_backend(
            &backend, "desktop_folder", &m2, b"2222", None, 360, None, None, false,
            &HashSet::new(), limits, 2_000, Vec::new(),
        ).unwrap();

        let completed: HashSet<String> = ["vis_2".to_owned()].into_iter().collect();
        let r3 = push_mission_with_backend(
            &backend, "desktop_folder", &m3, b"3333", None, 360, None, None, false,
            &completed, limits, 3_000, Vec::new(),
        ).unwrap();

        // prj_2 est plus récent que prj_1 mais sa mission est acceptée : il est évincé en priorité.
        assert_eq!(r3.evicted_projects, vec!["prj_2".to_owned()]);
        assert!(dir.path().join("_vision_outbox/prj_1/preview.mp4").is_file());
        assert!(!dir.path().join("_vision_outbox/prj_2/preview.mp4").exists());
    }

    #[test]
    fn byte_cap_evicts_oldest_projects_when_total_bytes_exceeded() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");
        let limits = OutboxQuotaLimits {
            max_binary_projects: 4,
            max_total_bytes: 2_500,
            binary_ttl_ms: OUTBOX_BINARY_TTL_MS,
        };
        for i in 1..=3 {
            let m = sample_mission(&format!("prj_{i}"), &format!("vis_{i}"), MissionState::ReadyChat);
            push_mission_with_backend(
                &backend, "desktop_folder", &m, &vec![b'X'; 1_200], None, 360, None, None, false,
                &HashSet::new(), limits, i * 1_000, Vec::new(),
            ).unwrap();
        }
        let status = outbox_status_with_backend(&backend, "desktop_folder", None, Vec::new()).unwrap();
        assert!(status.total_binary_bytes <= 2_500);
        assert_eq!(status.active_binary_projects, 2);
    }

    #[test]
    fn purge_project_and_purge_all_free_binaries_and_keep_metadata() {
        let dir = tempdir().expect("tempdir");
        let backend = DesktopFolderBackend::new(dir.path().to_str().unwrap()).expect("backend");
        let m1 = sample_mission("prj_a", "vis_a", MissionState::ReadyChat);
        let m2 = sample_mission("prj_b", "vis_b", MissionState::ReadyChat);
        push_mission_with_backend(
            &backend, "desktop_folder", &m1, &[b'1'; 200], Some(&[b'2'; 100]), 360, None, None, false,
            &HashSet::new(), OutboxQuotaLimits::default(), 1_000, Vec::new(),
        ).unwrap();
        push_mission_with_backend(
            &backend, "desktop_folder", &m2, &vec![b'3'; 300], None, 240, None, None, false,
            &HashSet::new(), OutboxQuotaLimits::default(), 2_000, Vec::new(),
        ).unwrap();

        let p1 = purge_outbox_with_backend(
            &backend, "desktop_folder", Some("prj_a"), OutboxQuotaLimits::default(), 3_000, Vec::new(),
        ).unwrap();
        assert_eq!(p1.purged_projects, vec!["prj_a".to_owned()]);
        assert_eq!(p1.freed_bytes, 300);
        assert!(!dir.path().join("_vision_outbox/prj_a/preview.mp4").exists());
        assert!(dir.path().join("_vision_outbox/prj_a/manifest.json").is_file());

        let p_all = purge_outbox_with_backend(
            &backend, "desktop_folder", None, OutboxQuotaLimits::default(), 4_000, Vec::new(),
        ).unwrap();
        assert_eq!(p_all.purged_projects, vec!["prj_b".to_owned()]);
        assert_eq!(p_all.freed_bytes, 300);
        let status = outbox_status_with_backend(&backend, "desktop_folder", None, Vec::new()).unwrap();
        assert_eq!(status.active_binary_projects, 0);
        assert_eq!(status.total_binary_bytes, 0);
    }
}
