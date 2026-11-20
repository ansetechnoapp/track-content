use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    Composition, StudioStore, TemplateInstanceMetadata, TemplateManifest, all_manifests,
    apply_template, apply_template_component, template_instance_summary,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const BACKDROP_TRACK_NAME: &str = "V_Fond";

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
    component_track: Option<String>,
    #[serde(default)]
    target_track_id: Option<String>,
    #[serde(default)]
    transparent_background: Option<bool>,
    #[serde(default)]
    parameters: Map<String, Value>,
}

pub fn list() -> Result<(), String> {
    let manifests = all_manifests()?;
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

    if let Some(component_track) = request.component_track.as_deref() {
        let created_clip_ids = apply_template_component(
            &mut composition,
            &request.template_id,
            component_track,
            request.target_track_id.as_deref(),
            request.start_us,
            &request.parameters,
        )?;
        let saved = store.save_composition(&composition)?;
        print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "previous_revision": request.expected_revision,
            "saved_revision": saved.revision,
            "component_track": component_track,
            "created_clip_ids": created_clip_ids,
            "composition": saved,
        }))?;
        return Ok(());
    }

    let instance = apply_template(
        &mut composition,
        &request.template_id,
        request.start_us,
        &request.parameters,
        request.instance_id.as_deref(),
    )?;
    if request.transparent_background == Some(true) {
        hide_backdrop_track(&mut composition, &instance)?;
    }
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

/// Pose une scène par-dessus un rush existant en retirant son fond opaque.
fn hide_backdrop_track(
    composition: &mut Composition,
    instance: &TemplateInstanceMetadata,
) -> Result<(), String> {
    let track_id = instance.track_ids.get(BACKDROP_TRACK_NAME).ok_or(format!(
        "Le gabarit ne déclare pas de piste {BACKDROP_TRACK_NAME} à masquer."
    ))?;
    composition
        .tracks
        .iter_mut()
        .find(|track| &track.track_id == track_id)
        .ok_or("La piste de fond du gabarit n’existe plus dans la composition.")?
        .visible = false;
    Ok(())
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
        "decomposable_components": manifest
            .timeline_recipe
            .tracks
            .iter()
            .map(|track| &track.name)
            .filter(|name| *name != BACKDROP_TRACK_NAME)
            .collect::<Vec<_>>(),
    })
}
