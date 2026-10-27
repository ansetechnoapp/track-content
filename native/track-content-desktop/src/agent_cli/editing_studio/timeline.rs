use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::{
    Composition, CompositionAssetKind, StudioStore, TimelineEdit, VideoClip,
    composition_canvas_size, composition_frame_rate, import_composition_asset,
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
