use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionAspectRatio, CompositionAsset, CompositionAssetKind,
    MediaFitMode, StudioStore, TimelineEdit, VideoClip, composition_canvas_size,
    composition_frame_rate, detect_scene_change_times_in_range, hash_file,
    import_composition_asset, scale_video_time_us, validate_video_playback_rate,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

const MAX_TIMELINE_OPERATIONS: usize = 1_000;
const MAX_SCENE_CANDIDATES: usize = 200;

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
    operations: Vec<TimelineEdit>,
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
    if request.operations.is_empty() || request.operations.len() > MAX_TIMELINE_OPERATIONS {
        return Err(format!(
            "operations doit contenir de 1 à {MAX_TIMELINE_OPERATIONS} mutations."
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
    require_video_split_hashes(
        &composition,
        &request.operations,
        &request.expected_asset_hashes,
    )?;
    verify_expected_asset_hashes(&composition, &request.expected_asset_hashes)?;

    let mut operation_results = Vec::with_capacity(request.operations.len());
    for (index, operation) in request.operations.iter().enumerate() {
        let result = composition
            .apply_timeline_edit(operation)
            .map_err(|error| format!("Opération timeline {} refusée : {error}", index + 1))?;
        operation_results.push(result);
    }

    // All edits are validated in memory first. The store performs one
    // revision-checked SQLite transaction for the complete batch.
    let saved = store.save_composition(&composition)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "operation_results": operation_results,
        "composition": saved,
    }))
}

fn require_video_split_hashes(
    composition: &Composition,
    operations: &[TimelineEdit],
    expected_hashes: &HashMap<String, String>,
) -> Result<(), String> {
    for operation in operations {
        let TimelineEdit::Split { clip_id, .. } = operation else {
            continue;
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

fn cleanup_imported_asset(asset: &CompositionAsset) {
    let _ = std::fs::remove_file(&asset.path);
    if let Some(path) = &asset.waveform_path {
        let _ = std::fs::remove_file(path);
    }
}

fn find_composition(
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
