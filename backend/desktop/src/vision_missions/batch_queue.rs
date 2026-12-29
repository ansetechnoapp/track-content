//! File Cloud multi-projets / multi-niches (Lot V3a) :
//! - Découpage par petits lots (« Copier le lot 1/N ») pour éviter toute dilution de contexte :
//!   * 1 mission/message si vidéo >= 8 min à surpasser ou si un MP4 est joint ;
//!   * max 3 liens YouTube (<= 30 min cumulées) sinon.
//! - Le prompt ne demande que les tranches encore manquantes.
//! - Préparation du dossier disque `production/vision/<missionId>/a_joindre/` (noms ordonnés).
//! - Réservation atomique `ready_chat -> in_chat` (24 h) avant de remplir le presse-papiers.

use super::contract::{MissionKind, MissionState, SourceKind};
use super::preview::free_web_chunks_of;
use super::rubric::{ChatMissionInput, build_chat_batch_prompt, build_mission_rubric};
use super::store::{VisionMissionRecord, VisionMissionStore};
use super::{VisionError, VisionResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_YT_MISSIONS_PER_BATCH: usize = 3;
const MAX_YT_CUMULATIVE_MS: i64 = 30 * 60 * 1_000;
const SINGLE_MISSION_DURATION_THRESHOLD_MS: i64 = 8 * 60 * 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedCopyBatch {
    pub batch_index: usize,
    pub total_batches: usize,
    pub mission_ids: Vec<String>,
    pub titles: Vec<String>,
    pub attachments_dirs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservedCopyBatch {
    pub batch_index: usize,
    pub total_batches: usize,
    pub mission_ids: Vec<String>,
    pub prompt_text: String,
    pub attachments_dirs: Vec<String>,
    pub attachment_files: Vec<String>,
}

fn mission_requires_solo_batch(mission: &VisionMissionRecord) -> bool {
    let has_mp4 = mission.videos.iter().any(|v| {
        matches!(
            v.source_kind,
            SourceKind::LocalMp4 | SourceKind::CompositionPreview | SourceKind::TiktokUrl
        )
    });
    if has_mp4 {
        return true;
    }
    let total_ms: i64 = mission.videos.iter().map(|v| v.duration_ms.max(0)).sum();
    if mission.mission_kind == MissionKind::FinalAbAudit
        || total_ms >= SINGLE_MISSION_DURATION_THRESHOLD_MS
    {
        return true;
    }
    false
}

/// Calcule les lots de copie pour toutes les missions actuellement en `ready_chat`.
pub fn plan_ready_chat_batches(ready_missions: &[VisionMissionRecord]) -> Vec<PlannedCopyBatch> {
    let mut raw_groups: Vec<Vec<&VisionMissionRecord>> = Vec::new();
    let mut current_yt_group: Vec<&VisionMissionRecord> = Vec::new();
    let mut current_yt_ms: i64 = 0;

    for mission in ready_missions {
        if mission.state != MissionState::ReadyChat {
            continue;
        }
        if mission_requires_solo_batch(mission) {
            if !current_yt_group.is_empty() {
                raw_groups.push(std::mem::take(&mut current_yt_group));
                current_yt_ms = 0;
            }
            raw_groups.push(vec![mission]);
            continue;
        }
        let dur_ms: i64 = mission
            .videos
            .iter()
            .map(|v| v.duration_ms.max(60_000))
            .sum();
        if current_yt_group.len() >= MAX_YT_MISSIONS_PER_BATCH
            || (!current_yt_group.is_empty() && current_yt_ms + dur_ms > MAX_YT_CUMULATIVE_MS)
        {
            raw_groups.push(std::mem::take(&mut current_yt_group));
            current_yt_ms = 0;
        }
        current_yt_group.push(mission);
        current_yt_ms += dur_ms;
    }
    if !current_yt_group.is_empty() {
        raw_groups.push(current_yt_group);
    }

    let total = raw_groups.len();
    raw_groups
        .into_iter()
        .enumerate()
        .map(|(idx, group)| PlannedCopyBatch {
            batch_index: idx + 1,
            total_batches: total,
            mission_ids: group.iter().map(|m| m.mission_id.clone()).collect(),
            titles: group.iter().map(|m| m.title.clone()).collect(),
            attachments_dirs: group
                .iter()
                .filter_map(|m| resolve_attachments_dir(m).ok())
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        })
        .collect()
}

/// Dossier disque `production/vision/<missionId>/a_joindre/` (ou `desktop_data/vision/<missionId>/a_joindre/` pour une niche).
pub fn resolve_attachments_dir(mission: &VisionMissionRecord) -> VisionResult<PathBuf> {
    let base = if !mission.project_folder_id.trim().is_empty()
        && let Ok(root) = crate::project_root::discover_canonical_project_root()
    {
        root.join(mission.project_folder_id.trim())
            .join("production")
            .join("vision")
            .join(&mission.mission_id)
            .join("a_joindre")
    } else {
        crate::desktop_data::root()
            .map_err(|e| VisionError::new("io_error", e))?
            .join("vision")
            .join(&mission.mission_id)
            .join("a_joindre")
    };
    Ok(base)
}

/// Dossier `a_joindre/` et ses fichiers : `(videoRef, chemin)`.
type PreparedAttachments = (PathBuf, Vec<(String, PathBuf)>);

/// Copie les MP4 locaux/aperçus de la mission dans `a_joindre/` avec des noms ordonnés
/// (`1_hook_30s_360p.mp4`, `2_...`) prêts au glisser-déposer vers Gemini Web. Une vidéo déjà
/// coupée en morceaux de moins de 5 min est jointe par morceaux. Les fichiers sont toujours remis
/// à jour, et ceux d'une préparation précédente qui ne servent plus sont retirés.
pub fn prepare_attachments_dir(mission: &VisionMissionRecord) -> VisionResult<PreparedAttachments> {
    let dir = resolve_attachments_dir(mission)?;
    let files = fill_attachments_dir(&dir, mission)
        .map_err(|error| VisionError::new("io_error", error.to_string()))?;
    Ok((dir, files))
}

pub(super) fn fill_attachments_dir(
    dir: &Path,
    mission: &VisionMissionRecord,
) -> std::io::Result<Vec<(String, PathBuf)>> {
    fs::create_dir_all(dir)?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for video in &mission.videos {
        let Some(source) = video.local_path.as_deref().map(Path::new).filter(|p| p.is_file()) else {
            continue;
        };
        let chunks = free_web_chunks_of(source);
        let sources = if chunks.is_empty() {
            vec![source.to_path_buf()]
        } else {
            chunks
        };
        for source in sources {
            let name = source
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("video.mp4");
            let target = dir.join(format!("{}_{name}", files.len() + 1));
            if !same_file(&source, &target) {
                fs::copy(&source, &target)?;
            }
            files.push((video.video_ref.clone(), target));
        }
    }
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if is_generated_attachment(&entry.file_name().to_string_lossy())
            && !files.iter().any(|(_, kept)| *kept == path)
        {
            fs::remove_file(path)?;
        }
    }
    Ok(files)
}

/// Même taille et même date (`fs::copy` garde la date) : inutile de recopier des centaines de Mo.
fn same_file(source: &Path, target: &Path) -> bool {
    let stamp = |path: &Path| {
        let meta = fs::metadata(path).ok()?;
        Some((meta.len(), meta.modified().ok()?))
    };
    stamp(source).is_some_and(|expected| stamp(target) == Some(expected))
}

/// Seuls les noms produits ici (`<n>_…_360p.mp4`) sont retirés : un fichier ajouté à la main reste.
fn is_generated_attachment(name: &str) -> bool {
    name.ends_with("_360p.mp4")
        && name
            .split_once('_')
            .is_some_and(|(order, _)| !order.is_empty() && order.bytes().all(|b| b.is_ascii_digit()))
}

/// Réserve atomiquement le prochain lot `ready_chat -> in_chat` (24 h) et génère le prompt prêt à coller.
pub fn reserve_and_build_next_chat_batch(
    store: &mut VisionMissionStore,
    explicit_mission_ids: Option<&[String]>,
) -> VisionResult<ReservedCopyBatch> {
    let ready = store.list_missions(Some(MissionState::ReadyChat), None, None)?;
    let batches = plan_ready_chat_batches(&ready);
    let target_ids: Vec<String> = if let Some(ids) = explicit_mission_ids
        && !ids.is_empty()
    {
        ids.to_vec()
    } else {
        batches
            .first()
            .map(|b| b.mission_ids.clone())
            .ok_or_else(|| VisionError::not_found("Aucune mission prête à copier."))?
    };

    // Tout est préparé avant la réservation : une copie de fichier qui échoue ne doit pas laisser
    // la mission bloquée 24 h.
    let mut attachments_dirs = Vec::new();
    let mut attachment_files = Vec::new();
    let mut prompt_inputs = Vec::with_capacity(target_ids.len());
    for id in &target_ids {
        let mission = store
            .get_mission(id)?
            .ok_or_else(|| VisionError::not_found(format!("Mission `{id}` inconnue.")))?;
        let (dir, files) = prepare_attachments_dir(&mission)?;
        if !files.is_empty() {
            attachments_dirs.push(dir.to_string_lossy().into_owned());
        }
        let missing_passes = store.mission_progress(&mission)?.missing_passes();
        let attachments = files
            .iter()
            .filter_map(|(video_ref, path)| {
                let name = path.file_name()?.to_string_lossy().into_owned();
                Some((video_ref.clone(), name))
            })
            .collect();
        attachment_files.extend(files.iter().map(|(_, path)| path.to_string_lossy().into_owned()));
        let rubric = build_mission_rubric(
            &mission.mission_id,
            mission.mission_kind,
            &mission.videos,
            &mission.facts,
        );
        prompt_inputs.push(ChatMissionInput {
            mission_id: mission.mission_id,
            mission_kind: mission.mission_kind,
            videos: mission.videos,
            rubric,
            missing_passes,
            attachments,
        });
    }

    // Un choix explicite peut correspondre à un lot affiché ; sinon c'est un envoi isolé « 1/1 ».
    let (batch_index, total_batches) = batches
        .iter()
        .find(|batch| batch.mission_ids == target_ids)
        .map_or((1, 1), |batch| (batch.batch_index, batch.total_batches));
    let prompt_text = build_chat_batch_prompt(batch_index, total_batches, &prompt_inputs);
    store.reserve_for_chat_batch(&target_ids, None)?;

    Ok(ReservedCopyBatch {
        batch_index,
        total_batches,
        mission_ids: target_ids,
        prompt_text,
        attachments_dirs,
        attachment_files,
    })
}

/// Ouvre le dossier `a_joindre/` dans l'Explorateur (strictement limité aux dossiers de mission).
pub fn open_mission_attachments_folder(mission: &VisionMissionRecord) -> VisionResult<String> {
    let (dir, _) = prepare_attachments_dir(mission)?;
    let display = dir.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        let _ = crate::system_command::background_command("explorer")
            .arg(&dir)
            .spawn();
    }
    Ok(display)
}
