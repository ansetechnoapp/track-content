use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionAspectRatio, CompositionAsset, CompositionAssetKind,
    CompositionRenderEngine, MediaFitMode, SequenceEdit, StudioStore, TextAnimationTarget,
    TimelineEdit, VideoClip, composition_canvas_size, composition_frame_rate,
    detect_scene_change_times_in_range, hash_file, import_composition_asset, scale_video_time_us,
    validate_video_playback_rate,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Instant, SystemTime},
};

const MAX_TIMELINE_OPERATIONS: usize = 1_000;
const MAX_SCENE_CANDIDATES: usize = 200;
const MAX_PREVIEW_RANGE_US: i64 = 180_000_000;

/// Auto-bail `TimelineAll` + checkpoint de lot pour une commande CLI d'écriture.
#[cfg(not(test))]
pub(super) struct TimelineWriteGuard {
    lease: crate::workspace_leases::scoped::ScopedZoneLease,
    checkpoint: String,
}

#[cfg(not(test))]
pub(super) fn begin_timeline_write(
    project_id: &str,
    composition: &Composition,
    summary: &str,
) -> Result<TimelineWriteGuard, String> {
    let (owner_id, owner_label) = crate::workspace_leases::scoped::resolve_cli_owner(
        "cli_timeline",
        "Agent Timeline",
    );
    let lease = crate::workspace_leases::scoped::ScopedZoneLease::acquire(
        crate::workspace_leases::LeaseAcquireRequest {
            account_id: None,
            project_id: project_id.to_owned(),
            scope_kind: Some(crate::workspace_leases::LeaseScopeKind::TimelineAll),
            resource_id: Some(composition.composition_id.clone()),
            owner_kind: Some(crate::workspace_leases::LeaseOwnerKind::Agent),
            owner_id: owner_id.clone(),
            owner_label: owner_label.clone(),
            owner_pid: Some(std::process::id()),
            mode: None,
            task_summary: summary.to_owned(),
            ttl_ms: None,
            progress_current: None,
            progress_total: None,
        },
        None,
        true,
    )
    .map_err(|error| error.message)?;
    let checkpoint = match lease.lease_id() {
        Some(lease_id) => crate::workspace_leases::snapshots::record_composition_checkpoint(
            None,
            lease_id,
            &crate::workspace_leases::active_account_id(),
            project_id,
            composition,
            &owner_id,
            &owner_label,
            summary,
        )
        .unwrap_or_default(),
        None => String::new(),
    };
    Ok(TimelineWriteGuard { lease, checkpoint })
}

#[cfg(not(test))]
impl TimelineWriteGuard {
    pub(super) fn finish(&self, saved: &Composition) {
        if self.checkpoint.is_empty() {
            return;
        }
        if let Some(lease_id) = self.lease.lease_id() {
            let _ = crate::workspace_leases::snapshots::finalize_checkpoint_after_revision(
                None,
                lease_id,
                &saved.composition_id,
                saved.revision,
            );
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateRequest {
    project_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    local_test_project: bool,
    #[serde(default)]
    source_path: Option<PathBuf>,
    #[serde(default)]
    aspect_ratio: Option<CompositionAspectRatio>,
    #[serde(default)]
    fit_mode: Option<MediaFitMode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    #[serde(default)]
    expected_asset_hashes: HashMap<String, String>,
    /// Timeline mutations, applied before `sequence_operations`.
    #[serde(default)]
    operations: Vec<TimelineEdit>,
    /// Narrative-ordering mutations, applied after `operations` in one commit.
    #[serde(default)]
    sequence_operations: Vec<SequenceEdit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SequenceRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    sequence_operations: Vec<SequenceEdit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutCandidatesRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    clip_id: String,
    #[serde(default)]
    example_clip_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InsertMediaRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    expected_media_revision: i64,
    media_id: String,
    #[serde(default)]
    track_id: Option<String>,
    #[serde(default)]
    start_us: Option<i64>,
    #[serde(default)]
    source_in_us: Option<i64>,
    #[serde(default)]
    duration_us: Option<i64>,
    #[serde(default)]
    playback_rate: Option<f64>,
    #[serde(default)]
    audio_kind: Option<AudioClipKind>,
    #[serde(default)]
    gain: Option<f32>,
    #[serde(default)]
    fit_mode: Option<MediaFitMode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameCompositionRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DuplicateCompositionRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteCompositionRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReorderCompositionsRequest {
    project_id: String,
    composition_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) enum PreviewResolutionTier {
    #[serde(rename = "144p")]
    P144,
    #[serde(rename = "240p")]
    #[default]
    P240,
    #[serde(rename = "360p")]
    P360,
}

impl PreviewResolutionTier {
    pub(crate) fn short_side_px(self) -> u32 {
        match self {
            Self::P144 => 144,
            Self::P240 => 240,
            Self::P360 => 360,
        }
    }

    pub(crate) fn folder_name(self) -> &'static str {
        match self {
            Self::P144 => "animatics_144p",
            Self::P240 => "previews_240p",
            Self::P360 => "previews_360p",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::P144 => "144p",
            Self::P240 => "240p",
            Self::P360 => "360p",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PreviewEngineChoice {
    #[default]
    Auto,
    Pixi,
    Hyperframes,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimelinePreviewRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    start_us: i64,
    end_us: i64,
    #[serde(default)]
    resolution_tier: PreviewResolutionTier,
    #[serde(default)]
    output_name: Option<String>,
    #[serde(default)]
    track_ids: Option<Vec<String>>,
    #[serde(default)]
    engine: PreviewEngineChoice,
}

pub fn list(project_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let compositions = store.list_compositions(project_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "compositions": compositions,
    }))
}

pub fn show(project_id: &str, composition_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let composition = find_composition(&store, project_id, composition_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "composition": composition,
    }))
}

pub fn cut_candidates(request_path: &str) -> Result<(), String> {
    let request: CutCandidatesRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let store = StudioStore::open()?;
    let composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant l’analyse.",
            request.expected_revision, composition.revision
        ));
    }
    let analysis_started = Instant::now();
    let clip = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == request.clip_id)
        .ok_or_else(|| "Le clip demandé n’est pas une vidéo de cette composition.".to_owned())?;
    let asset = composition
        .asset(&clip.asset_id)
        .ok_or_else(|| "Le média du clip est absent de la composition.".to_owned())?;
    if asset.kind != CompositionAssetKind::Video {
        return Err("L’analyse de frontières accepte seulement une source vidéo.".into());
    }
    if request.example_clip_ids.len() > 20 {
        return Err("example_clip_ids accepte au plus 20 clips.".into());
    }
    let mut examples = Vec::with_capacity(request.example_clip_ids.len());
    for example_id in &request.example_clip_ids {
        if example_id == &clip.clip_id
            || examples.iter().any(|example: &serde_json::Value| {
                example["clip_id"].as_str() == Some(example_id.as_str())
            })
        {
            return Err(
                "Les exemples doivent être distincts du clip cible et les uns des autres.".into(),
            );
        }
        let example = composition
            .video_clips
            .iter()
            .find(|example| example.clip_id == *example_id)
            .ok_or_else(|| {
                format!("Le clip d’exemple {example_id} n’est pas une vidéo de cette composition.")
            })?;
        if example.asset_id != clip.asset_id {
            return Err(
                "Les clips d’exemple doivent provenir de la même source que le clip cible.".into(),
            );
        }
        let example_rate = composition.video_playback_rate(&example.clip_id);
        examples.push(json!({
            "clip_id":example.clip_id,
            "track_id":example.track_id,
            "timeline_start_us":example.start_us,
            "timeline_end_us":example.start_us.saturating_add(example.duration_us),
            "source_start_us":example.source_in_us,
            "source_end_us":example.source_in_us.saturating_add(scale_video_time_us(example.duration_us, example_rate)),
            "duration_us":example.duration_us,
            "playback_rate":example_rate
        }));
    }
    examples.sort_by_key(|example| example["timeline_start_us"].as_i64().unwrap_or_default());

    let source_path = PathBuf::from(&asset.path);
    let source_signature = media_file_signature(&source_path)?;
    let source_hash = hash_file(&source_path)?;
    if media_file_signature(&source_path)? != source_signature {
        return Err("La source vidéo a changé pendant la vérification de son empreinte.".into());
    }
    if !source_hash.eq_ignore_ascii_case(&asset.sha256) {
        return Err("La source vidéo a changé depuis son import dans la composition.".into());
    }
    let playback_rate = composition.video_playback_rate(&clip.clip_id);
    let source_end_us = clip
        .source_in_us
        .saturating_add(scale_video_time_us(clip.duration_us, playback_rate));
    let timeline_end_us = clip.start_us.saturating_add(clip.duration_us);
    let source_duration_us = source_end_us.saturating_sub(clip.source_in_us);
    let analysis =
        detect_scene_change_times_in_range(&source_path, clip.source_in_us, source_duration_us)?;
    if media_file_signature(&source_path)? != source_signature {
        return Err("La source vidéo a changé pendant l’analyse des frontières.".into());
    }
    let latest = find_composition(&store, &request.project_id, &request.composition_id)?;
    if latest.revision != request.expected_revision {
        return Err(format!(
            "La composition a changé pendant l’analyse : révision attendue {}, actuelle {}. Recharge-la avant d’utiliser les candidats.",
            request.expected_revision, latest.revision
        ));
    }

    let mut candidates = Vec::new();
    let mut candidate_limit_applied = false;
    for source_us in analysis.source_times_us {
        if source_us <= clip.source_in_us || source_us >= source_end_us {
            continue;
        }
        let source_delta_us = source_us.saturating_sub(clip.source_in_us);
        let timeline_us = snap_to_frame(
            clip.start_us
                .saturating_add((source_delta_us as f64 / playback_rate).round() as i64),
            composition.fps_num,
            composition.fps_den,
        );
        if timeline_us <= clip.start_us || timeline_us >= timeline_end_us {
            continue;
        }
        if candidates
            .last()
            .is_some_and(|previous: &serde_json::Value| {
                timeline_us.saturating_sub(previous["timeline_us"].as_i64().unwrap_or_default())
                    < frame_duration_us(composition.fps_num, composition.fps_den)
            })
        {
            continue;
        }
        candidates.push(json!({
            "source_us":source_us,
            "timeline_us":timeline_us,
            "signal":"visual_scene_change_candidate",
            "decision":"requires_editorial_review"
        }));
        if candidates.len() > MAX_SCENE_CANDIDATES {
            candidates.pop();
            candidate_limit_applied = true;
            break;
        }
    }
    let analysis_duration_ms = analysis_started.elapsed().as_millis();
    print_json(&json!({
        "schema_version":SCHEMA_VERSION,
        "analysis_version":1,
        "project_id":request.project_id,
        "composition_id":request.composition_id,
        "revision":composition.revision,
        "clip":{"clip_id":clip.clip_id,"asset_id":asset.asset_id,"source_in_us":clip.source_in_us,"source_end_us":source_end_us,"timeline_start_us":clip.start_us,"timeline_end_us":timeline_end_us,"playback_rate":playback_rate,"source_sha256":source_hash},
        "example_segments":examples,
        "detector":{"kind":"ffmpeg_scene_change","threshold":0.35,"minimum_gap_us":500000},
        "detector_duration_ms":analysis.duration_ms,
        "analysis_duration_ms":analysis_duration_ms,
        "candidate_limit":MAX_SCENE_CANDIDATES,
        "candidate_limit_applied":candidate_limit_applied,
        "candidates":candidates,
        "limitation":"Les clips d’exemple décrivent des segments, pas l’historique des gestes qui les ont créés. Les changements visuels sont des candidats, pas une décision de découpe ni une frontière sémantique. Vérifier les images/sons voisins selon le critère éditorial."
    }))
}

fn snap_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return time_us.max(0);
    }
    let frame =
        (time_us.max(0) as f64 * f64::from(fps_num) / (1_000_000.0 * f64::from(fps_den))).round();
    (frame * 1_000_000.0 * f64::from(fps_den) / f64::from(fps_num)).round() as i64
}

fn media_file_signature(path: &Path) -> Result<(u64, Option<SystemTime>), String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de vérifier le média vidéo : {error}"))?;
    Ok((metadata.len(), metadata.modified().ok()))
}

fn frame_duration_us(fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return 33_334;
    }
    let numerator = 1_000_000_i64 * i64::from(fps_den);
    let denominator = i64::from(fps_num);
    numerator / denominator + i64::from(numerator % denominator != 0)
}

pub fn create(request_path: &str) -> Result<(), String> {
    let request: CreateRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.fit_mode.is_some() && request.source_path.is_none() {
        return Err(
            "fit_mode ne peut être défini à la création que si source_path fournit une vidéo."
                .into(),
        );
    }
    ensure_canonical_project_record(&request.project_id, request.local_test_project)?;
    let name = request
        .name
        .unwrap_or_else(|| "Montage principal".to_owned());
    let mut composition = Composition::blank(&request.project_id, &name);
    if let Some(aspect_ratio) = request.aspect_ratio {
        composition.set_aspect_ratio(aspect_ratio);
    }

    if let Some(source_path) = request.source_path {
        let asset = import_composition_asset(
            &request.project_id,
            &composition.composition_id,
            &source_path,
            CompositionAssetKind::Video,
        )?;
        if request.aspect_ratio.is_none() {
            (composition.width, composition.height) =
                composition_canvas_size(asset.width, asset.height);
        }
        (composition.fps_num, composition.fps_den) =
            composition_frame_rate(asset.fps_num, asset.fps_den);
        let track_id = composition
            .tracks
            .first()
            .ok_or("Le montage ne possède aucune piste.")?
            .track_id
            .clone();
        let clip_id = uuid::Uuid::new_v4().to_string();
        composition.video_clips.push(VideoClip {
            clip_id: clip_id.clone(),
            asset_id: asset.asset_id.clone(),
            track_id,
            start_us: 0,
            source_in_us: 0,
            duration_us: asset.duration_us,
        });
        composition.set_video_fit_mode(&clip_id, request.fit_mode.unwrap_or_default())?;
        composition.assets.push(asset);
    }

    let saved = StudioStore::open()?.save_composition(&composition)?;
    crate::events::cli_notify::notify_composition_changed(
        &request.project_id,
        &saved.composition_id,
        saved.revision,
        false,
    );
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "created": true,
        "project_id": request.project_id,
        "composition": saved,
    }))
}

fn ensure_canonical_project_record(
    project_id: &str,
    local_test_project: bool,
) -> Result<(), String> {
    let mut database = crate::storage::Database::open()?;
    let mut cached = database.list_project_registry(false)?;
    cached.extend(database.list_project_registry(true)?);
    let project = crate::project_registry_sync::read_canonical_projects(&cached)?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            "La composition exige un projet actif présent dans le registre canonique project/."
                .to_owned()
        })?;
    if project.archived {
        return Err("Impossible de créer une composition dans un projet archivé.".to_owned());
    }
    if !cached.iter().any(|entry| entry.project_id == project_id) {
        if !local_test_project {
            return Err("Le projet existe dans project/ mais sa liaison locale Desktop n’est pas synchronisée.".to_owned());
        }
        let desktop_root = crate::desktop_data::root()?;
        if !desktop_root.starts_with(std::env::temp_dir()) {
            return Err(
                "local_test_project est autorisé uniquement dans un profil temporaire sous %TEMP%."
                    .to_owned(),
            );
        }
        let canonical_root = crate::project_root::discover_canonical_project_root()?;
        let info_path = canonical_root.join(&project.folder_id).join("Info.md");
        let source_fingerprint = hash_file(&info_path)?;
        return database.ensure_local_quiz_test_project_registry(&project, &source_fingerprint);
    }
    database.ensure_project_record_with_title(&project.project_id, &project.title)
}

pub fn edit(request_path: &str) -> Result<(), String> {
    let request: EditRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.operations.len() > MAX_TIMELINE_OPERATIONS
        || request.sequence_operations.len() > MAX_TIMELINE_OPERATIONS
    {
        return Err(format!(
            "operations et sequence_operations acceptent chacun au plus {MAX_TIMELINE_OPERATIONS} mutations."
        ));
    }
    if request.operations.is_empty() && request.sequence_operations.is_empty() {
        return Err("operations et sequence_operations ne peuvent pas être vides tous les deux.".into());
    }

    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }
    require_video_split_hashes(
        &composition,
        &request.operations,
        &request.expected_asset_hashes,
    )?;
    verify_expected_asset_hashes(&composition, &request.expected_asset_hashes)?;
    #[cfg(not(test))]
    let write_guard = begin_timeline_write(
        &request.project_id,
        &composition,
        "Édition de la timeline",
    )?;

    let mut operation_results = Vec::with_capacity(request.operations.len());
    for (index, operation) in request.operations.iter().enumerate() {
        let result = composition
            .apply_timeline_edit(operation)
            .map_err(|error| format!("Opération timeline {} refusée : {error}", index + 1))?;
        operation_results.push(result);
    }
    for (index, operation) in request.sequence_operations.iter().enumerate() {
        composition
            .apply_sequence_edit(operation)
            .map_err(|error| format!("Opération séquence {} refusée : {error}", index + 1))?;
    }

    // All edits are validated in memory first. The store performs one
    // revision-checked SQLite transaction for the complete batch.
    let saved = store.save_composition(&composition)?;
    #[cfg(not(test))]
    write_guard.finish(&saved);
    let op_count = request.operations.len() + request.sequence_operations.len();
    let summary = format!("{op_count} opération(s) timeline");
    crate::events::cli_notify::notify_composition_changed_with_focus(
        &request.project_id,
        &request.composition_id,
        saved.revision,
        false,
        None,
        Some(&summary),
        Some("Agent Studio"),
    );
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "operation_results": operation_results,
        "sequence_operation_count": request.sequence_operations.len(),
        "composition": saved,
    }))
}

pub fn sequence(request_path: &str) -> Result<(), String> {
    let request: SequenceRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.sequence_operations.is_empty()
        || request.sequence_operations.len() > MAX_TIMELINE_OPERATIONS
    {
        return Err(format!(
            "sequence_operations doit contenir de 1 à {MAX_TIMELINE_OPERATIONS} mutations."
        ));
    }

    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }

    #[cfg(not(test))]
    let write_guard =
        begin_timeline_write(&request.project_id, &composition, "Édition des séquences")?;
    for (index, operation) in request.sequence_operations.iter().enumerate() {
        composition
            .apply_sequence_edit(operation)
            .map_err(|error| format!("Opération séquence {} refusée : {error}", index + 1))?;
    }

    let saved = store.save_composition(&composition)?;
    #[cfg(not(test))]
    write_guard.finish(&saved);
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "sequence_operation_count": request.sequence_operations.len(),
        "composition": saved,
    }))
}

fn require_video_split_hashes(
    composition: &Composition,
    operations: &[TimelineEdit],
    expected_hashes: &HashMap<String, String>,
) -> Result<(), String> {
    for operation in operations {
        let clip_id = match operation {
            TimelineEdit::Split { clip_id, .. } | TimelineEdit::RemoveRanges { clip_id, .. } => {
                clip_id
            }
            _ => continue,
        };
        let Some(clip) = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == *clip_id)
        else {
            continue;
        };
        if !expected_hashes.contains_key(&clip.asset_id) {
            return Err(format!(
                "Une coupe vidéo doit inclure expected_asset_hashes pour le média {}.",
                clip.asset_id
            ));
        }
    }
    Ok(())
}

fn verify_expected_asset_hashes(
    composition: &Composition,
    expected_hashes: &HashMap<String, String>,
) -> Result<(), String> {
    for (asset_id, expected_hash) in expected_hashes {
        let asset = composition
            .asset(asset_id)
            .ok_or_else(|| format!("Le média {asset_id} n’existe plus dans la composition."))?;
        if !asset.sha256.eq_ignore_ascii_case(expected_hash) {
            return Err(format!(
                "L’empreinte attendue pour le média {asset_id} ne correspond plus à la composition."
            ));
        }
        let source_path = Path::new(&asset.path);
        let initial_signature = media_file_signature(source_path)?;
        let actual_hash = hash_file(source_path)?;
        if media_file_signature(source_path)? != initial_signature {
            return Err(format!(
                "Le fichier source du média {asset_id} a changé pendant la vérification de son empreinte."
            ));
        }
        if !actual_hash.eq_ignore_ascii_case(expected_hash) {
            return Err(format!(
                "Le fichier source du média {asset_id} a changé depuis la préparation des découpes. Recharge le contexte avant de modifier la timeline."
            ));
        }
    }
    Ok(())
}

pub fn insert_media(request_path: &str) -> Result<(), String> {
    let request: InsertMediaRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.expected_media_revision < 1 {
        return Err("expected_media_revision doit être supérieur ou égal à 1.".into());
    }
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }
    #[cfg(not(test))]
    let write_guard =
        begin_timeline_write(&request.project_id, &composition, "Insertion de média")?;
    let (source_path, kind) = crate::agent_cli::resolve_timeline_media_source(
        &request.project_id,
        request.expected_media_revision,
        &request.media_id,
    )?;
    if request.fit_mode.is_some() && kind != CompositionAssetKind::Video {
        return Err("fit_mode ne s’applique qu’aux médias vidéo.".into());
    }
    let asset = import_composition_asset(
        &request.project_id,
        &request.composition_id,
        &source_path,
        kind,
    )?;
    let playback_rate = request.playback_rate.unwrap_or(1.0);
    let audio_kind = request.audio_kind.unwrap_or(AudioClipKind::Voiceover);
    let gain = request.gain.unwrap_or(1.0);
    let source_in_us = request.source_in_us.unwrap_or(0);
    let start_us = request
        .start_us
        .unwrap_or_else(|| composition.duration_us());

    let insertion = (|| {
        let remaining_source_us = asset.duration_us.saturating_sub(source_in_us);
        if source_in_us < 0 || remaining_source_us <= 0 {
            return Err("source_in_us doit se trouver avant la fin du média source.".into());
        }
        let duration_us = match request.duration_us {
            Some(duration_us) => duration_us,
            None => match kind {
                CompositionAssetKind::Image => {
                    return Err("duration_us est obligatoire pour insérer une image fixe.".into());
                }
                CompositionAssetKind::Video => {
                    validate_video_playback_rate(playback_rate)?;
                    (remaining_source_us as f64 / playback_rate).round() as i64
                }
                CompositionAssetKind::Audio => {
                    if playback_rate != 1.0 {
                        return Err(
                            "La vitesse de lecture est actuellement réglable sur les clips vidéo."
                                .into(),
                        );
                    }
                    remaining_source_us
                }
            },
        };
        let track_id = request
            .track_id
            .clone()
            .or_else(|| {
                composition
                    .tracks
                    .first()
                    .map(|track| track.track_id.clone())
            })
            .ok_or("La composition ne possède aucune piste cible.")?;
        let clip_id = composition.insert_asset_clip(
            asset.clone(),
            &track_id,
            start_us,
            source_in_us,
            duration_us,
            playback_rate,
            audio_kind,
            gain,
        )?;
        if let Some(fit_mode) = request.fit_mode {
            composition.set_video_fit_mode(&clip_id, fit_mode)?;
        }
        let saved = store.save_composition(&composition)?;
        #[cfg(not(test))]
        write_guard.finish(&saved);
        crate::events::cli_notify::notify_composition_changed(
            &request.project_id,
            &request.composition_id,
            saved.revision,
            false,
        );
        Ok(json!({
            "schema_version": SCHEMA_VERSION,
            "inserted": true,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "media_id": request.media_id,
            "clip_id": clip_id,
            "previous_revision": request.expected_revision,
            "saved_revision": saved.revision,
            "composition": saved,
        }))
    })();

    match insertion {
        Ok(result) => print_json(&result),
        Err(error) => {
            cleanup_imported_asset(&asset);
            Err(error)
        }
    }
}

pub fn rename_composition(request_path: &str) -> Result<(), String> {
    let request: RenameCompositionRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let name = validate_composition_name(&request.name)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    require_composition_revision(&composition, request.expected_revision)?;
    #[cfg(not(test))]
    let write_guard =
        begin_timeline_write(&request.project_id, &composition, "Renommage du montage")?;
    composition.name = name;
    let saved = store.save_composition(&composition)?;
    #[cfg(not(test))]
    write_guard.finish(&saved);
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "composition": saved,
    }))
}

pub fn duplicate_composition(request_path: &str) -> Result<(), String> {
    let request: DuplicateCompositionRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let name = request
        .name
        .as_deref()
        .map(validate_composition_name)
        .transpose()?;
    let mut store = StudioStore::open()?;
    let source = find_composition(&store, &request.project_id, &request.composition_id)?;
    require_composition_revision(&source, request.expected_revision)?;
    let duplicate = duplicate_composition_definition(&source, name.as_deref())?;
    // The saved order only lists known IDs; a new ID keeps its creation order at
    // the end until an explicit reorder makes it primary.
    let saved = store.save_composition(&duplicate)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "duplicated": true,
        "project_id": request.project_id,
        "source_composition_id": request.composition_id,
        "composition": saved,
    }))
}

pub fn delete_composition(request_path: &str) -> Result<(), String> {
    let request: DeleteCompositionRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let compositions = store.list_compositions(&request.project_id)?;
    let composition = compositions
        .iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or_else(|| "La composition est absente de ce projet.".to_owned())?;
    require_composition_revision(composition, request.expected_revision)?;
    ensure_not_last_composition(compositions.len())?;
    store.delete_composition_checked(
        &request.project_id,
        &request.composition_id,
        request.expected_revision,
        true,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "deleted": true,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "remaining_composition_ids": compositions
            .into_iter()
            .filter(|composition| composition.composition_id != request.composition_id)
            .map(|composition| composition.composition_id)
            .collect::<Vec<_>>(),
    }))
}

pub fn reorder_compositions(request_path: &str) -> Result<(), String> {
    let request: ReorderCompositionsRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let existing = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .map(|composition| composition.composition_id)
        .collect::<Vec<_>>();
    validate_composition_order(&existing, &request.composition_ids)?;
    store.save_composition_order(&request.project_id, &request.composition_ids)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "primary_composition_id": request.composition_ids.first(),
        "composition_ids": request.composition_ids,
    }))
}

pub(super) fn require_composition_revision(
    composition: &Composition,
    expected: u64,
) -> Result<(), String> {
    if composition.revision != expected {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            expected, composition.revision
        ));
    }
    Ok(())
}

pub(crate) fn ensure_not_last_composition(remaining: usize) -> Result<(), String> {
    if remaining <= 1 {
        return Err(
            "Impossible de supprimer la dernière chronologie du projet; conserve au moins un montage."
                .into(),
        );
    }
    Ok(())
}

pub(crate) fn validate_composition_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 200 {
        return Err("Le nom de composition doit contenir de 1 à 200 caractères.".into());
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_composition_order(
    existing: &[String],
    requested: &[String],
) -> Result<(), String> {
    if requested.is_empty() {
        return Err("composition_ids doit contenir l’ordre complet des chronologies.".into());
    }
    let mut seen = std::collections::HashSet::with_capacity(requested.len());
    for composition_id in requested {
        if !seen.insert(composition_id.as_str()) {
            return Err("L’ordre des chronologies contient un identifiant en double.".into());
        }
        if !existing.iter().any(|existing| existing == composition_id) {
            return Err(format!(
                "La chronologie {composition_id} n’appartient pas à ce projet."
            ));
        }
    }
    if seen.len() != existing.len() {
        return Err(
            "composition_ids doit lister chaque chronologie du projet exactement une fois.".into(),
        );
    }
    Ok(())
}

pub(crate) fn duplicate_composition_definition(
    source: &Composition,
    name: Option<&str>,
) -> Result<Composition, String> {
    let now_ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64;
    let mut duplicate = source.clone();
    duplicate.composition_id = uuid::Uuid::new_v4().to_string();
    duplicate.revision = 0;
    duplicate.created_at_ms = now_ms;
    duplicate.updated_at_ms = now_ms;
    duplicate.name = match name {
        Some(name) => name.to_owned(),
        None => {
            const SUFFIX: &str = " (copie)";
            let prefix_limit = 200usize.saturating_sub(SUFFIX.chars().count());
            let prefix = source
                .name
                .trim()
                .chars()
                .take(prefix_limit)
                .collect::<String>();
            format!("{}{SUFFIX}", prefix.trim_end())
        }
    };
    // Une frame de conception ne peut être liée qu'à un seul clip : la copie
    // conserve la scène mais repart sans liaison de planche.
    for clip in &mut duplicate.image_clips {
        clip.design_frame_id = None;
    }
    duplicate.validate()?;
    Ok(duplicate)
}

fn cleanup_imported_asset(asset: &CompositionAsset) {
    let _ = std::fs::remove_file(&asset.path);
    if let Some(path) = &asset.waveform_path {
        let _ = std::fs::remove_file(path);
    }
}

pub(super) fn find_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, String> {
    store
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or_else(|| "La composition est absente de ce projet.".into())
}

pub fn preview(request_path: &str) -> Result<(), String> {
    let request: TimelinePreviewRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    validate_preview_request(&request)?;

    let store = StudioStore::open()?;
    let composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    let source_duration_us = composition.duration_us();
    if source_duration_us <= 0 {
        return Err("La composition ne contient aucune durée exploitable à prévisualiser.".into());
    }
    if request.end_us > source_duration_us {
        return Err(format!(
            "La borne `end_us` ({}) dépasse la durée actuelle du montage ({source_duration_us}).",
            request.end_us
        ));
    }

    let scoped_composition = match request.track_ids.as_deref() {
        Some(track_ids) => scope_composition_tracks(&composition, track_ids)?,
        None => composition.clone(),
    };

    let (engine_label, runner_rel_path, fallback_reason) =
        select_preview_engine(&scoped_composition, request.engine);

    let media_paths = crate::project_media_paths::ProjectMediaPaths::for_project_id(&request.project_id)?;
    let render_dir = media_paths.ensure_render_tier_directory(request.resolution_tier.folder_name())?;
    let project_root = crate::project_root::discover_canonical_project_root()?;
    let production_renders_dir = project_root
        .join(&media_paths.folder_id)
        .join("production")
        .join("renders");
    fs::create_dir_all(&production_renders_dir).map_err(|error| {
        format!(
            "Impossible de préparer le dossier des reçus de rendu ({}): {error}",
            production_renders_dir.display()
        )
    })?;

    let stem = resolve_preview_stem(
        request.output_name.as_deref(),
        request.start_us,
        request.end_us,
        request.resolution_tier,
    )?;
    let target_mp4 = render_dir.join(format!("{stem}.mp4"));
    let target_receipt = production_renders_dir.join(format!("{stem}.render.json"));

    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser l’exécutable Desktop : {error}"))?;
    let dist_root = crate::script_bridge::distribution_root(&executable)?;
    let runner_path = dist_root.join(runner_rel_path);
    if !runner_path.is_file() {
        return Err(format!(
            "Le moteur de rendu demandé est introuvable : {}.",
            runner_path.display()
        ));
    }
    let runtime_dir = if dist_root.join("runtime/node.exe").is_file() {
        dist_root.join("runtime")
    } else if dist_root.join("native/track-content-desktop/runtime/node.exe").is_file() {
        dist_root.join("native/track-content-desktop/runtime")
    } else {
        dist_root.join("runtime")
    };
    let bundled_node = runtime_dir.join("node.exe");
    let node_path = if bundled_node.is_file() {
        bundled_node
    } else if cfg!(debug_assertions) {
        PathBuf::from("node")
    } else {
        return Err("Le runtime Node.js du Studio est absent du paquet.".into());
    };

    let desktop_root = crate::desktop_data::root()?;
    let composition_root = desktop_root
        .join("editing-studio")
        .join(&request.project_id)
        .join("compositions")
        .join(&request.composition_id);
    let preview_work_dir = composition_root.join(".agent-previews");
    let preview_assets_dir = preview_work_dir.join("assets");
    fs::create_dir_all(&preview_assets_dir).map_err(|error| {
        format!(
            "Impossible de créer le dossier de travail du preview ({}): {error}",
            preview_assets_dir.display()
        )
    })?;

    let mut manifest_composition = scoped_composition.clone();
    let project_studio_root = desktop_root.join("editing-studio").join(&request.project_id);
    for asset in &mut manifest_composition.assets {
        let src_path = PathBuf::from(&asset.path);
        if src_path.is_file()
            && !src_path.starts_with(&composition_root)
            && src_path.starts_with(&project_studio_root)
        {
            let file_name = src_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("asset.bin");
            let staged_path = preview_assets_dir.join(format!("{}_{}", asset.asset_id, file_name));
            fs::copy(&src_path, &staged_path).map_err(|error| {
                format!(
                    "Impossible de préparer le média `{}` pour le preview : {error}",
                    asset.name
                )
            })?;
            asset.path = staged_path.to_string_lossy().into_owned();
        }
    }

    let run_id = uuid::Uuid::new_v4().to_string();
    let manifest_path = preview_work_dir.join(format!(".agent-preview-{run_id}.manifest.json"));
    let raw_path = preview_work_dir.join(format!(".agent-preview-{run_id}.raw.h264"));
    let temp_output_path = preview_work_dir.join(format!(".agent-preview-{run_id}.mp4"));
    let temp_report_path = preview_work_dir.join(format!(".agent-preview-{run_id}.report.json"));

    let manifest_bytes = serde_json::to_vec(&manifest_composition)
        .map_err(|error| format!("Impossible de sérialiser la composition : {error}"))?;
    fs::write(&manifest_path, &manifest_bytes)
        .map_err(|error| format!("Impossible d’écrire le manifeste temporaire : {error}"))?;

    let frame_times_us = sample_preview_frame_times(request.start_us, request.end_us);
    let frame_times_json = serde_json::to_string(&frame_times_us)
        .map_err(|error| format!("Instants d’échantillonnage invalides : {error}"))?;
    let max_short_side_str = request.resolution_tier.short_side_px().to_string();
    let start_str = request.start_us.to_string();
    let end_str = request.end_us.to_string();
    let duration_str = source_duration_us.to_string();

    let mut command = crate::system_command::background_command(&node_path);
    command
        .arg(&runner_path)
        .args([
            "--manifest",
            manifest_path
                .to_str()
                .ok_or("Chemin manifeste non UTF-8.")?,
            "--raw",
            raw_path.to_str().ok_or("Chemin brut non UTF-8.")?,
            "--output",
            temp_output_path
                .to_str()
                .ok_or("Chemin MP4 temporaire non UTF-8.")?,
            "--report",
            temp_report_path
                .to_str()
                .ok_or("Chemin rapport temporaire non UTF-8.")?,
            "--run-id",
            &run_id,
            "--preview-start-us",
            &start_str,
            "--preview-end-us",
            &end_str,
            "--preview-source-duration-us",
            &duration_str,
            "--preview-frame-times-us",
            &frame_times_json,
            "--preview-max-short-side-px",
            &max_short_side_str,
        ])
        .current_dir(&dist_root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &desktop_root)
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", &runtime_dir)
        .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", &executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if runtime_dir.join("node.exe").is_file() {
        let search_parent = runtime_dir.parent().unwrap_or(&dist_root);
        let search_path =
            crate::script_bridge::runtime_search_path(search_parent, std::env::var_os("PATH"))?;
        command.env("PATH", search_path);
    }

    let exec_result = (|| -> Result<serde_json::Value, String> {
        let mut child = command.spawn().map_err(|error| {
            format!("Impossible de lancer le moteur de rendu ({engine_label}) : {error}")
        })?;
        // Keep stdin pipe alive so the Node runner does not treat immediate EOF as cancellation.
        let _stdin_guard = child.stdin.take();
        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let stdout_handle = std::thread::spawn(move || {
            let mut buf = String::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_string(&mut buf);
            }
            buf
        });
        let stderr_handle = std::thread::spawn(move || {
            let mut buf = String::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_string(&mut buf);
            }
            buf
        });
        let status = child
            .wait()
            .map_err(|error| format!("Attente du rendu interrompue : {error}"))?;
        let stdout_text = stdout_handle.join().unwrap_or_default();
        let stderr_text = stderr_handle.join().unwrap_or_default();
        if !status.success() {
            return Err(format!(
                "Échec du rendu preview `{engine_label}` (code {:?}) : {} {}",
                status.code(),
                stderr_text.trim(),
                stdout_text.trim()
            ));
        }

        let mp4_tmp = render_dir.join(format!(".{stem}.{run_id}.tmp.mp4"));
        fs::copy(&temp_output_path, &mp4_tmp).map_err(|error| {
            format!(
                "Impossible de copier le MP4 rendu vers `{}` : {error}",
                mp4_tmp.display()
            )
        })?;
        fs::rename(&mp4_tmp, &target_mp4).map_err(|error| {
            let _ = fs::remove_file(&mp4_tmp);
            format!(
                "Impossible de publier le MP4 rendu vers `{}` : {error}",
                target_mp4.display()
            )
        })?;

        let report_text = fs::read_to_string(&temp_report_path).unwrap_or_else(|_| "{}".into());
        let render_report: serde_json::Value =
            serde_json::from_str(&report_text).unwrap_or_else(|_| json!({ "raw": report_text }));
        let mp4_sha256 = hash_file(&target_mp4).unwrap_or_default();
        let receipt = json!({
            "schema_version": SCHEMA_VERSION,
            "run_id": run_id,
            "project_id": request.project_id,
            "folder_id": media_paths.folder_id,
            "composition_id": composition.composition_id,
            "composition_revision": composition.revision,
            "resolution_tier": request.resolution_tier.label(),
            "max_short_side_px": request.resolution_tier.short_side_px(),
            "start_us": request.start_us,
            "end_us": request.end_us,
            "engine_requested": request.engine,
            "engine_used": engine_label,
            "fallback_reason": fallback_reason,
            "output_mp4": target_mp4.to_string_lossy(),
            "output_sha256": mp4_sha256,
            "render_report": render_report,
        });
        let receipt_tmp = production_renders_dir.join(format!(".{stem}.{run_id}.tmp.json"));
        let mut f = fs::File::create(&receipt_tmp)
            .map_err(|error| format!("Impossible de créer le reçu temporaire : {error}"))?;
        let receipt_bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|error| format!("Impossible de sérialiser le reçu de preview : {error}"))?;
        f.write_all(&receipt_bytes)
            .and_then(|_| f.sync_all())
            .map_err(|error| format!("Impossible d’écrire le reçu de preview : {error}"))?;
        drop(f);
        fs::rename(&receipt_tmp, &target_receipt).map_err(|error| {
            let _ = fs::remove_file(&receipt_tmp);
            format!("Impossible de publier le reçu de preview : {error}")
        })?;
        Ok(json!({
            "schema_version": SCHEMA_VERSION,
            "status": "ok",
            "project_id": request.project_id,
            "folder_id": media_paths.folder_id,
            "composition_id": composition.composition_id,
            "resolution_tier": request.resolution_tier.label(),
            "max_short_side_px": request.resolution_tier.short_side_px(),
            "start_us": request.start_us,
            "end_us": request.end_us,
            "engine_used": engine_label,
            "fallback_reason": fallback_reason,
            "output_mp4": target_mp4.to_string_lossy(),
            "output_sha256": mp4_sha256,
            "receipt_path": target_receipt.to_string_lossy(),
        }))
    })();

    for temp in [&manifest_path, &raw_path, &temp_output_path, &temp_report_path] {
        let _ = fs::remove_file(temp);
    }

    let output = exec_result?;
    print_json(&output)
}

fn validate_preview_request(request: &TimelinePreviewRequest) -> Result<(), String> {
    if request.schema_version != SCHEMA_VERSION {
        return Err("La version de `TimelinePreviewRequest` doit valoir 1.".into());
    }
    if request.project_id.trim().is_empty() || request.composition_id.trim().is_empty() {
        return Err("`project_id` et `composition_id` sont obligatoires pour le preview.".into());
    }
    if request.start_us < 0 || request.end_us <= request.start_us {
        return Err("La plage du preview exige `0 <= start_us < end_us`.".into());
    }
    if request.end_us - request.start_us > MAX_PREVIEW_RANGE_US {
        return Err("Une prévisualisation bornée est limitée à 180 secondes (180_000_000 µs) par tranche.".into());
    }
    Ok(())
}

fn scope_composition_tracks(
    composition: &Composition,
    track_ids: &[String],
) -> Result<Composition, String> {
    if track_ids.is_empty() {
        return Err("`track_ids` ne peut pas être vide lorsqu’il est fourni.".into());
    }
    for track_id in track_ids {
        if !composition.tracks.iter().any(|t| t.track_id == *track_id) {
            return Err(format!("Piste inconnue dans `track_ids` : {track_id}."));
        }
    }
    let selected: HashSet<&str> = track_ids.iter().map(String::as_str).collect();
    let mut scoped = composition.clone();
    for track in &mut scoped.tracks {
        if !selected.contains(track.track_id.as_str()) {
            track.visible = false;
            track.muted = true;
        }
    }
    scoped
        .video_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .image_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .text_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .graphic_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .quiz_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .audio_clips
        .retain(|c| selected.contains(c.track_id.as_str()));
    scoped
        .image_sequencers
        .retain(|s| selected.contains(s.track_id.as_str()));
    Ok(scoped)
}

fn select_preview_engine(
    composition: &Composition,
    requested: PreviewEngineChoice,
) -> (&'static str, &'static str, Option<&'static str>) {
    match requested {
        PreviewEngineChoice::Hyperframes => (
            "hyperframes",
            "tools/studio-hyperframes-composition-render.mjs",
            None,
        ),
        PreviewEngineChoice::Pixi => (
            "pixi_webcodecs",
            "tools/studio-composition-render.mjs",
            None,
        ),
        PreviewEngineChoice::Auto => {
            if composition.render_engine == CompositionRenderEngine::Hyperframes {
                (
                    "hyperframes",
                    "tools/studio-hyperframes-composition-render.mjs",
                    None,
                )
            } else {
                let requires_pixi_word_anim = composition
                    .text_audio
                    .animations
                    .iter()
                    .any(|anim| anim.target != TextAnimationTarget::Block);
                if requires_pixi_word_anim {
                    (
                        "pixi_webcodecs",
                        "tools/studio-composition-render.mjs",
                        None,
                    )
                } else {
                    (
                        "hyperframes",
                        "tools/studio-hyperframes-composition-render.mjs",
                        Some("headless_cli_hyperframes"),
                    )
                }
            }
        }
    }
}

fn resolve_preview_stem(
    output_name: Option<&str>,
    start_us: i64,
    end_us: i64,
    tier: PreviewResolutionTier,
) -> Result<String, String> {
    let stem = match output_name {
        Some(raw) => raw.trim().trim_end_matches(".mp4").to_owned(),
        None => format!(
            "preview-{}-{}s-{}",
            start_us / 1_000_000,
            end_us / 1_000_000,
            tier.label()
        ),
    };
    if stem.is_empty()
        || stem.len() > 116
        || stem == "."
        || stem == ".."
        || !stem
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err("`output_name` doit être un nom de fichier simple alphanumérique.".into());
    }
    Ok(stem)
}

fn sample_preview_frame_times(start_us: i64, end_us: i64) -> Vec<i64> {
    let span = end_us.saturating_sub(start_us).max(1);
    let count = 8i64.min(span);
    let mut times = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let t = start_us + (span * idx) / count.max(1);
        if t < end_us && times.last().copied() != Some(t) {
            times.push(t);
        }
    }
    if times.is_empty() {
        times.push(start_us);
    }
    times
}

#[cfg(test)]
mod request_contract_tests {
    use super::{EditRequest, SequenceRequest};

    #[test]
    fn edit_request_accepts_both_operation_lists_in_order_and_rejects_unknown_fields() {
        let request: EditRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1,"operations":[{"action":"delete_marker","marker_id":"m"}],"sequence_operations":[{"action":"create","sequence_id":"s","name":"Fil"}]}"#,
        )
        .expect("both lists decode");
        assert_eq!(request.operations.len(), 1);
        assert_eq!(request.sequence_operations.len(), 1);

        assert!(
            serde_json::from_str::<EditRequest>(
                r#"{"project_id":"p","composition_id":"c","expected_revision":1,"operations":[],"unknown":true}"#,
            )
            .is_err()
        );
    }

    #[test]
    fn chronology_rename_trims_and_bounds_the_name() {
        use super::validate_composition_name;

        assert_eq!(
            validate_composition_name("  Montage principal ").unwrap(),
            "Montage principal"
        );
        assert_eq!(validate_composition_name("a".repeat(200).as_str()).unwrap().len(), 200);
        assert!(validate_composition_name("   ").is_err());
        assert!(validate_composition_name("").is_err());
        assert!(validate_composition_name("a".repeat(201).as_str()).is_err());
    }

    #[test]
    fn chronology_duplicate_forks_identity_and_detaches_design_frames() {
        use super::duplicate_composition_definition;
        use crate::editing_studio::{Composition, CompositionAsset, CompositionAssetKind, ImageClip};

        let mut source = Composition::blank("project-1", "Montage principal");
        let track_id = source.tracks[0].track_id.clone();
        source.assets.push(CompositionAsset {
            asset_id: "asset-1".into(),
            kind: CompositionAssetKind::Image,
            name: "Planche".into(),
            path: "C:/media/planche.png".into(),
            sha256: "0".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        source.image_clips.push(ImageClip {
            clip_id: "image-1".into(),
            asset_id: "asset-1".into(),
            track_id,
            start_us: 0,
            duration_us: 1_000_000,
            design_frame_id: Some("frame-1".into()),
            scene_id: Some("scene-1".into()),
            auto_timing: false,
        });
        source.revision = 7;

        let duplicate = duplicate_composition_definition(&source, None).unwrap();
        assert_ne!(duplicate.composition_id, source.composition_id);
        assert_eq!(duplicate.revision, 0);
        assert_eq!(duplicate.name, "Montage principal (copie)");
        assert_eq!(duplicate.image_clips.len(), 1);
        assert_eq!(duplicate.image_clips[0].design_frame_id, None);
        assert_eq!(duplicate.image_clips[0].scene_id.as_deref(), Some("scene-1"));

        let named = duplicate_composition_definition(&source, Some("Variante courte")).unwrap();
        assert_eq!(named.name, "Variante courte");
    }

    #[test]
    fn chronology_delete_refuses_the_last_composition() {
        use super::ensure_not_last_composition;

        assert!(ensure_not_last_composition(1).is_err());
        assert!(ensure_not_last_composition(0).is_err());
        assert!(ensure_not_last_composition(2).is_ok());
    }

    #[test]
    fn chronology_reorder_requires_an_exact_permutation() {
        use super::validate_composition_order;

        let existing = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        assert!(validate_composition_order(&existing, &["c".into(), "a".into(), "b".into()]).is_ok());
        assert!(validate_composition_order(&existing, &["c".into(), "a".into()]).is_err());
        assert!(
            validate_composition_order(&existing, &["c".into(), "a".into(), "a".into()]).is_err()
        );
        assert!(
            validate_composition_order(&existing, &["c".into(), "a".into(), "d".into()]).is_err()
        );
        assert!(validate_composition_order(&existing, &[]).is_err());
    }

    #[test]
    fn chronology_requests_reject_unknown_fields() {
        use super::{DuplicateCompositionRequest, RenameCompositionRequest, ReorderCompositionsRequest};

        let rename: RenameCompositionRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":3,"name":"Nouveau nom"}"#,
        )
        .expect("rename decodes");
        assert_eq!(rename.expected_revision, 3);
        assert!(
            serde_json::from_str::<RenameCompositionRequest>(
                r#"{"project_id":"p","composition_id":"c","expected_revision":3,"name":"x","extra":1}"#,
            )
            .is_err()
        );

        let duplicate: DuplicateCompositionRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":1}"#,
        )
        .expect("duplicate name is optional");
        assert!(duplicate.name.is_none());

        let reorder: ReorderCompositionsRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_ids":["b","a"]}"#,
        )
        .expect("reorder decodes");
        assert_eq!(reorder.composition_ids, vec!["b".to_owned(), "a".to_owned()]);
    }

    #[test]
    fn sequence_request_decodes_operations_and_rejects_unknown_fields() {
        let request: SequenceRequest = serde_json::from_str(
            r#"{"project_id":"p","composition_id":"c","expected_revision":2,"sequence_operations":[{"action":"reorder_clip","sequence_id":"seq-1","clip_id":"clip-2","index":0}]}"#,
        )
        .expect("sequence request decodes");
        assert_eq!(request.expected_revision, 2);
        assert_eq!(request.sequence_operations.len(), 1);

        assert!(
            serde_json::from_str::<SequenceRequest>(
                r#"{"project_id":"p","composition_id":"c","expected_revision":2,"sequence_operations":[],"extra":1}"#,
            )
            .is_err()
        );
    }

    #[test]
    fn timeline_preview_request_contract_validates_tiers_and_bounds() {
        use super::{
            MAX_PREVIEW_RANGE_US, PreviewEngineChoice, PreviewResolutionTier,
            TimelinePreviewRequest, resolve_preview_stem, validate_preview_request,
        };

        let req: TimelinePreviewRequest = serde_json::from_str(
            r#"{"schema_version":1,"project_id":"p","composition_id":"c","start_us":0,"end_us":30000000,"resolution_tier":"240p"}"#,
        )
        .expect("preview request decodes");
        assert_eq!(req.resolution_tier, PreviewResolutionTier::P240);
        assert_eq!(req.resolution_tier.short_side_px(), 240);
        assert_eq!(req.resolution_tier.folder_name(), "previews_240p");
        assert_eq!(req.engine, PreviewEngineChoice::Auto);
        validate_preview_request(&req).unwrap();

        let too_long = TimelinePreviewRequest {
            schema_version: 1,
            project_id: "p".into(),
            composition_id: "c".into(),
            start_us: 0,
            end_us: MAX_PREVIEW_RANGE_US + 1,
            resolution_tier: PreviewResolutionTier::P144,
            output_name: None,
            track_ids: None,
            engine: PreviewEngineChoice::Auto,
        };
        assert!(validate_preview_request(&too_long).is_err());
        assert_eq!(
            resolve_preview_stem(None, 0, 111_000_000, PreviewResolutionTier::P240).unwrap(),
            "preview-0-111s-240p"
        );
    }
}
