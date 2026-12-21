//! Vue 4 — Atelier « Texte » (`text_audio_workshop`) : pont RPC dédié à l'UI v2.
//!
//! Toute la logique métier reste dans `editing_studio` : ce module ne fait que
//! sérialiser l'état (`script_timeline_projection`, `text_audio_diagnostics`,
//! catalogue créatif) et déléguer les mutations à `TextAudioEdit`,
//! `split_passage_in_composition`, `delete_passage_in_composition` et
//! `build_recipe_edits`, partagés avec l'atelier `egui`.

use super::studio_data::{mutate_composition, required_str};
use crate::editing_studio::{
    Composition, CompositionRenderEngine, CreativeCostProfile, ScriptTimelineItemKind,
    ScriptTimelineProjection, StudioStore, TextAnimationTarget, TextAudioEdit, TextRecipe,
    build_recipe_edits, creative_catalog, delete_passage_in_composition, effective_passages,
    engine_capabilities, split_passage_in_composition,
};
use crate::editing_studio::passage_sync::{
    is_derived_passage_id, materialize_derived_text_passages, text_edits_target_derived_passage,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Cible d'une recette d'animation (`Token` / `Group` / `Block`) avec son identifiant.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeTarget {
    pub target: TextAnimationTarget,
    #[serde(default)]
    pub id: Option<String>,
}

fn load_composition(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, (&'static str, String)> {
    let compositions = StudioStore::open()
        .map_err(|error| ("store_open_failed", error))?
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    match composition_id {
        Some(id) => compositions
            .into_iter()
            .find(|composition| composition.composition_id == id)
            .ok_or((
                "composition_not_found",
                "Composition introuvable.".to_owned(),
            )),
        None => compositions
            .into_iter()
            .next()
            .ok_or((
                "composition_not_found",
                "Aucun montage n’existe pour ce projet.".to_owned(),
            )),
    }
}

fn projection_json(projection: &ScriptTimelineProjection) -> Value {
    json!({
        "text": projection.text,
        "segments": projection
            .segments
            .iter()
            .map(|segment| {
                json!({
                    "clipId": segment.clip_id,
                    "trackId": segment.track_id,
                    "startUs": segment.start_us,
                    "endUs": segment.end_us,
                    "text": segment.text,
                    "charStart": segment.char_start,
                    "charEnd": segment.char_end,
                    "kind": match segment.kind {
                        ScriptTimelineItemKind::TextClip => "text_clip",
                        ScriptTimelineItemKind::AudioNarration => "audio_narration",
                    },
                })
            })
            .collect::<Vec<_>>(),
    })
}

/// Miroir de `text_audio_timeline_rows` (`app/editing_studio_text_audio_ui.rs`) :
/// seules les pistes portant un clip texte ou audio apparaissent, plus les pistes
/// manquantes et les clips non attribués.
fn timeline_rows_json(composition: &Composition) -> Value {
    let mut rows: Vec<Value> = Vec::new();
    let mut emitted: Vec<&str> = Vec::new();

    let active_track_ids: Vec<&str> = composition
        .text_clips
        .iter()
        .map(|clip| clip.track_id.as_str())
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.track_id.as_str()),
        )
        .collect();

    for track in &composition.tracks {
        if active_track_ids.contains(&track.track_id.as_str()) {
            emitted.push(track.track_id.as_str());
            rows.push(json!({
                "id": format!("track:{}", track.track_id),
                "label": track.name,
                "trackId": track.track_id,
                "kind": "track",
            }));
        }
    }

    for (track_id, clip_id) in composition
        .text_clips
        .iter()
        .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str()))
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str())),
        )
    {
        if composition
            .tracks
            .iter()
            .any(|track| track.track_id == track_id)
        {
            continue;
        }
        if track_id.is_empty() {
            rows.push(json!({
                "id": format!("unassigned:{clip_id}"),
                "label": format!("Piste non attribuée · {clip_id}"),
                "trackId": Value::Null,
                "clipId": clip_id,
                "kind": "unassigned",
            }));
        } else if !emitted.contains(&track_id) {
            emitted.push(track_id);
            rows.push(json!({
                "id": format!("missing-track:{track_id}"),
                "label": format!("Piste source manquante · {track_id}"),
                "trackId": track_id,
                "kind": "missing_track",
            }));
        }
    }

    json!(rows)
}

fn cost_profile_id(profile: CreativeCostProfile) -> &'static str {
    match profile {
        CreativeCostProfile::Light => "light",
        CreativeCostProfile::Balanced => "balanced",
        CreativeCostProfile::Cinematic => "cinematic",
    }
}

/// Catalogue créatif exposable sans orchestrateur d'agents : packs, démos, profils
/// de coût et capacités réelles des moteurs de rendu.
fn creative_catalog_json() -> Value {
    let catalog = creative_catalog()
        .ok()
        .and_then(|catalog| serde_json::to_value(catalog).ok())
        .unwrap_or(Value::Null);
    json!({
        "catalog": catalog,
        "costProfiles": CreativeCostProfile::ALL
            .iter()
            .map(|profile| {
                json!({
                    "id": cost_profile_id(*profile),
                    "label": profile.label(),
                    "previewShortSidePx": profile.preview_short_side_px(),
                })
            })
            .collect::<Vec<_>>(),
        "engines": CompositionRenderEngine::ALL
            .iter()
            .map(|engine| {
                let capabilities = engine_capabilities(*engine);
                let label = match engine.as_str() {
                    "pixi_webcodecs" | "hyperframes" => "Moteur natif Studio",
                    _ => engine.label(),
                };
                json!({
                    "id": engine.as_str(),
                    "label": label,
                    "previewAvailable": capabilities.preview_available,
                    "renderAvailable": capabilities.render_available,
                    "motionExportAvailable": capabilities.motion_export_available,
                    "maxMotionElements": capabilities.max_motion_elements_per_composition,
                })
            })
            .collect::<Vec<_>>(),
        "proposalsAvailable": false,
        "proposalsNotice": Value::Null,
    })
}

/// État complet de la Vue 4 pour une composition donnée.
pub fn text_audio_state_json(composition: &Composition) -> Value {
    let mut text_audio = composition.text_audio.clone();
    let was_empty = text_audio.passages.is_empty();
    if was_empty {
        text_audio.passages = effective_passages(composition);
    }
    let passages_derived = was_empty && !text_audio.passages.is_empty();
    json!({
        "compositionId": composition.composition_id,
        "projectId": composition.project_id,
        "revision": composition.revision,
        "renderEngine": composition.render_engine,
        "textAudio": text_audio,
        "passagesDerived": passages_derived,
        "projection": projection_json(&composition.script_timeline_projection()),
        "diagnostics": composition.text_audio_diagnostics(),
        "creativeCatalog": creative_catalog_json(),
        "timelineRows": timeline_rows_json(composition),
    })
}

fn attach_state(response: &mut Value) {
    let Some(composition) = response.get("composition").cloned() else {
        return;
    };
    let Ok(composition) = serde_json::from_value::<Composition>(composition) else {
        return;
    };
    response["textAudioState"] = text_audio_state_json(&composition);
}

pub fn handle_text_audio_state(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let composition = load_composition(project_id, composition_id)?;
    Ok(json!({
        "composition": composition,
        "textAudioState": text_audio_state_json(&composition),
    }))
}

pub fn handle_text_audio_apply(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let raw_operations = params.get("operations").ok_or((
        "invalid_params",
        "Le lot d’opérations texte & audio est requis.".to_owned(),
    ))?;
    let operations: Vec<TextAudioEdit> =
        serde_json::from_value(raw_operations.clone()).map_err(|error| {
            (
                "invalid_params",
                format!("Opérations texte & audio invalides : {error}"),
            )
        })?;
    if operations.is_empty() {
        return Err((
            "invalid_params",
            "Le lot texte & audio doit contenir au moins une opération.".to_owned(),
        ));
    }

    let mut applied: Vec<Value> = Vec::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        if text_edits_target_derived_passage(&operations) {
            materialize_derived_text_passages(composition);
        }
        applied = composition.apply_text_audio_edits(&operations)?;
        Ok(())
    })?;
    attach_state(&mut response);
    response["appliedOperations"] = json!(applied);
    Ok(response)
}

pub fn handle_text_audio_split_passage(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let passage_id = required_str(params, "passageId")?;
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let mut selected_passage_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        if is_derived_passage_id(passage_id) {
            materialize_derived_text_passages(composition);
        }
        selected_passage_id =
            split_passage_in_composition(composition, passage_id, playhead_us)?;
        Ok(())
    })?;
    attach_state(&mut response);
    response["selectedPassageId"] = json!(selected_passage_id);
    Ok(response)
}

pub fn handle_text_audio_delete_passage(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let passage_id = required_str(params, "passageId")?;
    let mut deleted_clip_ids: Vec<String> = Vec::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        if is_derived_passage_id(passage_id) {
            materialize_derived_text_passages(composition);
        }
        deleted_clip_ids = delete_passage_in_composition(composition, passage_id)?;
        Ok(())
    })?;
    attach_state(&mut response);
    response["deletedClipIds"] = json!(deleted_clip_ids);
    Ok(response)
}

pub fn handle_text_audio_apply_recipe(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let duration_frames = params
        .get("durationFrames")
        .and_then(Value::as_u64)
        .unwrap_or(24)
        .clamp(2, 90) as u32;
    let recipe: TextRecipe = serde_json::from_value(
        params
            .get("recipe")
            .cloned()
            .ok_or(("invalid_params", "La recette d’animation est requise.".to_owned()))?,
    )
    .map_err(|error| ("invalid_params", format!("Recette inconnue : {error}")))?;
    let targets: Vec<RecipeTarget> = serde_json::from_value(
        params
            .get("targets")
            .cloned()
            .unwrap_or_else(|| json!([{ "target": "block" }])),
    )
    .map_err(|error| ("invalid_params", format!("Cibles d’animation invalides : {error}")))?;

    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let clip_duration_us = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| clip.duration_us)
            .ok_or_else(|| {
                "Le clip texte ciblé n’existe pas dans cette composition.".to_owned()
            })?;
        let edits = build_recipe_edits(
            composition,
            clip_id,
            clip_duration_us,
            duration_frames,
            targets
                .iter()
                .map(|target| (target.target, target.id.clone()))
                .collect(),
            recipe,
        );
        composition.apply_text_audio_edits(&edits)?;
        Ok(())
    })?;
    attach_state(&mut response);
    Ok(response)
}

pub fn parse_render_engine(value: &str) -> Result<CompositionRenderEngine, String> {
    CompositionRenderEngine::ALL
        .into_iter()
        .find(|engine| engine.as_str() == value)
        .ok_or_else(|| format!("Moteur de rendu inconnu : {value}"))
}

pub fn handle_text_audio_set_render_engine(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let raw_engine = required_str(params, "engine")?;
    let engine = parse_render_engine(raw_engine)
        .map_err(|message| ("invalid_params", message))?;
    let capabilities = engine_capabilities(engine);
    if !capabilities.preview_available {
        return Err((
            "render_engine_unavailable",
            format!(
                "Le moteur « {} » n’est pas branché à l’aperçu local du Studio.",
                engine.label()
            ),
        ));
    }
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        composition.render_engine = engine;
        composition.validate()?;
        Ok(())
    })?;
    attach_state(&mut response);
    Ok(response)
}

pub fn handle_creative_catalog() -> Result<Value, (&'static str, String)> {
    Ok(creative_catalog_json())
}

/// Statut « Sous-titres & Légendes (CapCut) » tel que le pont peut le constater.
///
/// Le précontrôle, la migration et l'import CapCut restent pilotés par le runtime
/// d'agents (`ScriptQueue` / `CapcutCaptionFlow`) dans l'application `egui` : ce
/// handler expose donc la liaison réelle disponible (clips texte de la composition)
/// et signale explicitement que les actions CapCut ne sont pas encore raccordées.
pub fn handle_capcut_status(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let composition = load_composition(project_id, composition_id)?;
    let segments = composition
        .text_clips
        .iter()
        .map(|clip| {
            json!({
                "clipId": clip.clip_id,
                "text": clip.text,
                "startSeconds": clip.start_us as f64 / 1_000_000.0,
                "durationSeconds": clip.duration_us as f64 / 1_000_000.0,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "available": false,
        "linkedDraftId": Value::Null,
        "linkedCapcutTitle": Value::Null,
        "notice": "La conversion CapCut (précontrôle, migration, import) reste pilotée par le runtime d’agents : elle n’est pas encore exposée par le pont UI v2.",
        "textClipCount": composition.text_clips.len(),
        "segments": segments,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Composition {
        serde_json::from_value(json!({
            "schema_version": 4,
            "composition_id": "comp-1",
            "project_id": "proj-1",
            "revision": 3,
            "name": "Test",
            "width": 1920,
            "height": 1080,
            "fps_num": 30,
            "fps_den": 1,
            "assets": [],
            "video_clips": [],
            "image_clips": [],
            "text_clips": [],
            "graphic_clips": [],
            "quiz_clips": [],
            "audio_clips": [],
            "created_at_ms": 0,
            "updated_at_ms": 0
        }))
        .expect("composition de test")
    }

    #[test]
    fn projection_serializes_segment_kinds() {
        let projection = ScriptTimelineProjection {
            text: "Bonjour".into(),
            segments: vec![crate::editing_studio::ScriptTimelineSegment {
                clip_id: "text-1".into(),
                track_id: "track-text".into(),
                start_us: 0,
                end_us: 1_000_000,
                text: "Bonjour".into(),
                char_start: 0,
                char_end: 7,
                kind: ScriptTimelineItemKind::TextClip,
            }],
        };
        let value = projection_json(&projection);
        assert_eq!(value["segments"][0]["kind"], "text_clip");
        assert_eq!(value["segments"][0]["charEnd"], 7);
    }

    #[test]
    fn timeline_rows_only_keep_tracks_with_text_or_audio() {
        let mut composition = fixture();
        composition.tracks = serde_json::from_value(json!([
            { "track_id": "track-video", "name": "Vidéo" },
            { "track_id": "track-text", "name": "Texte" }
        ]))
        .expect("pistes");
        composition.text_clips = serde_json::from_value(json!([{
            "clip_id": "text-1",
            "track_id": "track-text",
            "start_us": 0,
            "duration_us": 2_000_000,
            "text": "Bonjour",
            "font_size_px": 64.0,
            "color_hex": "#FFFFFF",
            "x_percent": 50.0,
            "y_percent": 50.0,
            "alignment": "center",
            "bold": false
        }]))
        .expect("clip texte");
        let rows = timeline_rows_json(&composition);
        let rows = rows.as_array().expect("lignes");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["trackId"], "track-text");
        assert_eq!(rows[0]["kind"], "track");
    }

    #[test]
    fn state_exposes_catalog_engines_and_cost_profiles() {
        let state = text_audio_state_json(&fixture());
        assert!(state["diagnostics"].is_array());
        assert!(state["timelineRows"].is_array());
        assert_eq!(
            state["creativeCatalog"]["costProfiles"]
                .as_array()
                .map(Vec::len),
            Some(3)
        );
        let engines = state["creativeCatalog"]["engines"]
            .as_array()
            .expect("moteurs");
        assert!(engines.iter().any(|engine| engine["id"] == "pixi_webcodecs"));
        assert_eq!(state["creativeCatalog"]["proposalsAvailable"], false);
    }

    #[test]
    fn render_engine_parser_accepts_known_ids_only() {
        assert_eq!(
            parse_render_engine("hyperframes").unwrap(),
            CompositionRenderEngine::Hyperframes
        );
        assert!(parse_render_engine("PixiWebcodecs").is_err());
    }

    #[test]
    fn empty_operation_batch_is_rejected_before_touching_the_store() {
        let error = handle_text_audio_apply(
            "proj-absent",
            &json!({ "compositionId": "comp-absent", "operations": [] }),
        )
        .unwrap_err();
        assert_eq!(error.0, "invalid_params");
        assert!(error.1.contains("au moins une opération"));
    }

    #[test]
    fn invalid_operation_payload_names_the_rejected_field() {
        let error = handle_text_audio_apply(
            "proj-absent",
            &json!({ "compositionId": "comp-absent", "operations": [{ "Unknown": {} }] }),
        )
        .unwrap_err();
        assert_eq!(error.0, "invalid_params");
        assert!(error.1.contains("invalides"));
    }
}
