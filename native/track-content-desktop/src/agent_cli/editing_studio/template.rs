use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    StudioStore, TemplateManifest, apply_template, bundled_manifests, template_instance_summary,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    template_id: String,
    start_us: i64,
    #[serde(default)]
    instance_id: Option<String>,
    #[serde(default)]
    parameters: Map<String, Value>,
}

pub fn list() -> Result<(), String> {
    let manifests = bundled_manifests()?;
    let templates = manifests
        .iter()
        .map(template_catalog_entry)
        .collect::<Vec<_>>();
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "templates": templates,
    }))
}

pub fn apply(request_path: &str) -> Result<(), String> {
    let request: ApplyRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("La composition demandée n’existe pas dans ce projet.")?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }

    let instance = apply_template(
        &mut composition,
        &request.template_id,
        request.start_us,
        &request.parameters,
        request.instance_id.as_deref(),
    )?;
    let saved = store.save_composition(&composition)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "template_instance": template_instance_summary(&instance),
        "composition": saved,
    }))
}

fn template_catalog_entry(manifest: &TemplateManifest) -> Value {
    json!({
        "id": manifest.id,
        "version": manifest.version,
        "category": manifest.category,
        "name": manifest.name,
        "description": manifest.description,
        "duration_seconds_default": manifest.duration_seconds_default,
        "duration_seconds_range": manifest.duration_seconds_range,
        "supported_aspect_ratios": manifest.supported_aspect_ratios,
        "parameters": manifest.parameters,
        "native_clip_count": manifest.timeline_recipe.clips.len(),
        "tracks": manifest.timeline_recipe.tracks.iter().map(|track| &track.name).collect::<Vec<_>>(),
    })
}
