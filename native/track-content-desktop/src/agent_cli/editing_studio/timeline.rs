use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, StudioStore, TimelineEdit,
    VideoClip, composition_canvas_size, composition_frame_rate, import_composition_asset,
    validate_video_playback_rate,
};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;

const MAX_TIMELINE_OPERATIONS: usize = 1_000;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateRequest {
    project_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    source_path: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    operations: Vec<TimelineEdit>,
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

pub fn create(request_path: &str) -> Result<(), String> {
    let request: CreateRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let name = request
        .name
        .unwrap_or_else(|| "Montage principal".to_owned());
    let mut composition = Composition::blank(&request.project_id, &name);

    if let Some(source_path) = request.source_path {
        let asset = import_composition_asset(
            &request.project_id,
            &composition.composition_id,
            &source_path,
            CompositionAssetKind::Video,
        )?;
        (composition.width, composition.height) =
            composition_canvas_size(asset.width, asset.height);
        (composition.fps_num, composition.fps_den) =
            composition_frame_rate(asset.fps_num, asset.fps_den);
        let track_id = composition
            .tracks
            .first()
            .ok_or("Le montage ne possède aucune piste.")?
            .track_id
            .clone();
        composition.video_clips.push(VideoClip {
            clip_id: uuid::Uuid::new_v4().to_string(),
            asset_id: asset.asset_id.clone(),
            track_id,
            start_us: 0,
            source_in_us: 0,
            duration_us: asset.duration_us,
        });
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
