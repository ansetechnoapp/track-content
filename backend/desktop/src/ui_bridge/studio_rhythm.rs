//! Vue 7 — pont RPC « Rythme » pour B-roll, teaser, séquenceur d’images et assemblage A/B.

use super::studio_data::{mutate_composition, required_str};
use crate::editing_studio::{
    BrollPacingStrategy, BrollPlanOptions, Composition, CompositionEditorState,
    ImageClip, StudioStore, TimelineEdit, VideoAbAudioMode, VideoAbOptions, VideoAbPattern, VideoScalingMode,
    build_broll_plan,
    detect_voice_pause_ends, discover_broll_sources, image_sequencer::{
        ImageSequencerInstance, SequencerLayout,
    },
    collect_recap_sources, TimelineRecapConfig, prepare_broll_assembly,
};
use serde_json::{Value, json};
use std::collections::HashSet;

type RpcResult = Result<Value, (&'static str, String)>;

fn load_composition(
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, (&'static str, String)> {
    StudioStore::open()
        .map_err(|error| ("store_open_failed", error))?
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or(("composition_not_found", "Composition introuvable.".to_owned()))
}

pub fn dispatch(method: &str, project_id: &str, params: &Value) -> Option<RpcResult> {
    match method {
        "studio.rhythm.broll.discover" => Some(broll_discover(project_id, params)),
        "studio.rhythm.broll.preview" => Some(broll_preview(project_id, params)),
        "studio.rhythm.broll.apply" => Some(broll_apply(project_id, params)),
        "studio.rhythm.recap.preflight" => Some(recap_preflight(project_id, params)),
        "studio.rhythm.sequencer.create" => Some(sequencer_create(project_id, params)),
        "studio.rhythm.sequencer.update" => Some(sequencer_update(project_id, params)),
        "studio.rhythm.sequencer.recalculate" => Some(sequencer_recalculate(project_id, params)),
        "studio.rhythm.sequencer.decompose" => Some(sequencer_decompose(project_id, params)),
        "studio.rhythm.ab.preview" => Some(ab_preview(project_id, params)),
        "studio.rhythm.ab.apply" => Some(ab_apply(project_id, params)),
        _ => None,
    }
}

fn broll_discover(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let composition = load_composition(project_id, composition_id)?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let end_us = params.get("endUs").and_then(Value::as_i64).unwrap_or(start_us).max(start_us);
    let (sources, warnings) = discover_broll_sources(project_id, &composition, &[])
        .map_err(|error| ("broll_discovery_failed", error))?;
    let voice_pause_ends_us = detect_voice_pause_ends(&composition, start_us, end_us)
        .unwrap_or_default();
    let default_track_id = composition
        .tracks
        .iter()
        .find(|track| !track.locked)
        .map(|track| track.track_id.clone())
        .unwrap_or_default();
    Ok(json!({
        "sources": sources.iter().map(|source| json!({
            "asset": source.asset,
            "sceneChangeTimesUs": source.scene_change_times_us,
            "warning": source.warning,
        })).collect::<Vec<_>>(),
        "warnings": warnings,
        "voicePauseEndsUs": voice_pause_ends_us,
        "defaultTrackId": default_track_id,
    }))
}

fn broll_preview(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let composition = load_composition(project_id, composition_id)?;
    let (sources, warnings) = discover_broll_sources(project_id, &composition, &[])
        .map_err(|error| ("broll_discovery_failed", error))?;
    let selected = params.get("selectedSourceIds").and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).collect::<HashSet<_>>())
        .unwrap_or_default();
    let sources = sources.into_iter()
        .filter(|source| selected.is_empty() || selected.contains(source.asset.asset_id.as_str()))
        .collect::<Vec<_>>();
    let strategy: BrollPacingStrategy = serde_json::from_value(
        params.get("strategy").cloned().unwrap_or_else(|| json!("voice_sync"))
    ).map_err(|error| ("invalid_params", format!("Stratégie B-roll invalide : {error}")))?;
    let under_supply = serde_json::from_value(
        params.get("underSupply").cloned().unwrap_or_else(|| json!("partial"))
    ).map_err(|error| ("invalid_params", format!("Gestion du manque invalide : {error}")))?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let duration_seconds = params.get("durationSeconds").and_then(Value::as_f64).unwrap_or(30.0).max(0.0);
    let duration_us = (duration_seconds * 1_000_000.0).round() as i64;
    let target_track_id = params.get("targetTrackId").and_then(Value::as_str).unwrap_or("");
    let cadence_seconds = params.get("cadenceSeconds").and_then(Value::as_f64).unwrap_or(1.5).max(0.6);
    let options = BrollPlanOptions {
        target_track_id: target_track_id.to_owned(),
        start_us,
        duration_us,
        strategy: match strategy {
            BrollPacingStrategy::CadenceUs { .. } => BrollPacingStrategy::CadenceUs {
                cadence_us: (cadence_seconds * 1_000_000.0).round() as i64,
            },
            other => other,
        },
        under_supply,
        fill_selection: None,
    };
    let pause_ends = params.get("voicePauseEndsUs")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_i64).collect::<Vec<_>>())
        .unwrap_or_default();
    let plan = build_broll_plan(&composition, &sources, &options, &pause_ends, &warnings)
        .map_err(|error| ("broll_preview_failed", error))?;
    Ok(json!({ "plan": plan }))
}

fn broll_apply(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let composition = load_composition(project_id, composition_id)?;
    let (sources, warnings) = discover_broll_sources(project_id, &composition, &[])
        .map_err(|error| ("broll_discovery_failed", error))?;
    let selected = params.get("selectedSourceIds").and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).collect::<HashSet<_>>())
        .unwrap_or_default();
    let sources = sources.into_iter()
        .filter(|source| selected.is_empty() || selected.contains(source.asset.asset_id.as_str()))
        .collect::<Vec<_>>();
    let plan_options = params
        .get("planOptions")
        .and_then(Value::as_object)
        .ok_or(("invalid_params", "Options B-roll manquantes.".to_owned()))?;
    let target_track_id = plan_options
        .get("target_track_id")
        .or_else(|| plan_options.get("targetTrackId"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let start_us = plan_options
        .get("start_us")
        .or_else(|| plan_options.get("startUs"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let duration_us = plan_options
        .get("duration_us")
        .or_else(|| plan_options.get("durationUs"))
        .and_then(Value::as_i64)
        .unwrap_or(30_000_000);
    let strategy = serde_json::from_value(
        plan_options.get("strategy").cloned().unwrap_or_else(|| json!({"mode":"voice_sync"}))
    ).map_err(|error| ("invalid_params", format!("Stratégie B-roll invalide : {error}")))?;
    let under_supply = serde_json::from_value(
        plan_options.get("under_supply").or_else(|| plan_options.get("underSupply")).cloned().unwrap_or_else(|| json!("partial"))
    ).map_err(|error| ("invalid_params", format!("Gestion du manque invalide : {error}")))?;
    let plan_options = BrollPlanOptions {
        target_track_id,
        start_us,
        duration_us,
        strategy,
        under_supply,
        fill_selection: None,
    };
    let scaling_mode: VideoScalingMode = serde_json::from_value(
        params.get("scalingMode").cloned().unwrap_or_else(|| json!("center_crop"))
    ).map_err(|error| ("invalid_params", format!("Cadrage invalide : {error}")))?;
    let edit_revision = params.get("expectedRevision").and_then(Value::as_u64).unwrap_or(0);
    let voice_pause_ends = params.get("voicePauseEndsUs")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_i64).collect::<Vec<_>>())
        .unwrap_or_default();
    let prepared = prepare_broll_assembly(
        project_id,
        &composition,
        edit_revision,
        sources,
        plan_options,
        &voice_pause_ends,
        warnings,
    ).map_err(|error| ("broll_prepare_failed", error))?;
    let mut editor = CompositionEditorState::default();
    editor.active = Some(composition);
    editor.apply_broll_assembly(prepared, scaling_mode)
        .map_err(|error| ("broll_apply_failed", error))?;
    let saved = editor.active.ok_or(("broll_apply_failed", "Composition absente après assemblage.".to_owned()))?;
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let saved = store.save_composition(&saved).map_err(|error| ("composition_save_failed", error))?;
    Ok(json!({ "composition": saved }))
}

fn recap_preflight(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let composition = load_composition(project_id, composition_id)?;
    let config: TimelineRecapConfig = serde_json::from_value(
        params.get("config").cloned().unwrap_or_else(|| json!({
            "scope": "all_visible_tracks",
            "style": "flash_zapping",
            "duration_us": 3000000,
            "include_sfx": true,
            "placement": "playhead"
        }))
    ).map_err(|error| ("invalid_params", format!("Configuration teaser invalide : {error}")))?;
    config.validate().map_err(|error| ("invalid_params", error))?;
    let selected = params.get("selectedClipIds").and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_owned).collect::<HashSet<_>>())
        .unwrap_or_default();
    let sources = collect_recap_sources(&composition, &config.scope, &selected)
        .map_err(|error| ("recap_preflight_failed", error))?;
    Ok(json!({
        "eligibleCount": sources.len(),
        "minSources": crate::editing_studio::RECAP_MIN_SOURCES,
        "valid": sources.len() >= crate::editing_studio::RECAP_MIN_SOURCES,
        "styles": crate::editing_studio::RecapStyle::ALL
    }))
}

fn sequencer_create(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let asset_ids = params.get("assetIds").and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>())
        .unwrap_or_default();
    let layout: SequencerLayout = serde_json::from_value(
        params.get("layout").cloned().unwrap_or_else(|| json!("full_bleed"))
    ).map_err(|error| ("invalid_params", format!("Layout invalide : {error}")))?;
    let cadence_us = params.get("cadenceUs").and_then(Value::as_i64).unwrap_or(500_000);
    let composition = mutate_composition(project_id, composition_id, |composition| {
        if composition.track_is_locked(params.get("trackId").and_then(Value::as_str).unwrap_or("track-v1")) {
            return Err("Déverrouille la piste avant de créer le séquenceur.".to_owned());
        }
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        if !editor.create_image_sequencer_with_config(&asset_ids, layout, cadence_us) {
            return Err(editor.error.clone().unwrap_or_else(|| "Impossible de créer le séquenceur.".to_owned()));
        }
        *composition = editor.active.ok_or_else(|| {
            "Composition active introuvable après création du séquenceur.".to_owned()
        })?;
        composition.validate()
    })?;
    Ok(composition)
}

fn sequencer_update(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let instance: ImageSequencerInstance = serde_json::from_value(
        params.get("instance").cloned().unwrap_or(Value::Null)
    ).map_err(|error| ("invalid_params", format!("Séquenceur invalide : {error}")))?;
    mutate_composition(project_id, composition_id, |composition| {
        if composition.track_is_locked(&instance.track_id) {
            return Err("Déverrouille la piste avant de modifier ce séquenceur.".to_owned());
        }
        let found = composition.image_sequencers.iter_mut().find(|current| current.instance_id == instance.instance_id);
        let slot = found.ok_or_else(|| "Séquenceur introuvable.".to_owned())?;
        *slot = instance;
        composition.validate()
    })
}

fn sequencer_recalculate(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let instance_id = required_str(params, "instanceId")?;
    mutate_composition(project_id, composition_id, |composition| {
        composition.recalculate_image_sequencer_timing(instance_id, &[])
    })
}

fn sequencer_decompose(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let instance_id = required_str(params, "instanceId")?;
    mutate_composition(project_id, composition_id, |composition| {
        let instance = composition
            .image_sequencers
            .iter()
            .find(|current| current.instance_id == instance_id)
            .cloned()
            .ok_or_else(|| "Séquenceur introuvable.".to_owned())?;
        if composition.track_is_locked(&instance.track_id) {
            return Err("Déverrouille la piste avant de décomposer le séquenceur.".to_owned());
        }
        if !instance.has_assigned_images() {
            return Err("Ajoute au moins une image au séquenceur avant de le décomposer.".to_owned());
        }

        let mut offset = instance.start_us;
        let mut clips = Vec::new();
        for slot in &instance.slots {
            if let Some(asset_id) = &slot.asset_id {
                clips.push(ImageClip {
                    clip_id: format!("{}-clip-{}", instance.instance_id, uuid::Uuid::new_v4().simple()),
                    asset_id: asset_id.clone(),
                    track_id: instance.track_id.clone(),
                    start_us: offset,
                    duration_us: slot.duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
            offset = offset.saturating_add(slot.duration_us);
        }
        composition.image_clips.extend(clips);
        composition
            .remove_image_sequencer(instance_id)?;
        composition.validate()
    })
}

fn ab_preview(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let composition = load_composition(project_id, composition_id)?;
    let clip_a_id = required_str(params, "clipAId")?;
    let clip_b_id = required_str(params, "clipBId")?;
    let options = params.get("options").and_then(Value::as_object);
    let parse_ab_pattern = |value: Option<&Value>| match value.and_then(Value::as_str) {
        Some("asymmetric") => VideoAbPattern::Asymmetric,
        Some("crescendo") => VideoAbPattern::Crescendo,
        _ => VideoAbPattern::Regular,
    };
    let parse_ab_audio = |value: Option<&Value>| match value.and_then(Value::as_str) {
        Some("keep_audio_a") => VideoAbAudioMode::KeepAudioA,
        Some("alternate") => VideoAbAudioMode::Alternate,
        _ => VideoAbAudioMode::Mute,
    };
    let options = VideoAbOptions {
        pattern: parse_ab_pattern(options.and_then(|v| v.get("pattern"))),
        duration_a_us: options.and_then(|v| v.get("duration_a_us").or_else(|| v.get("durationAUs"))).and_then(Value::as_i64).unwrap_or(1_000_000),
        duration_b_us: options.and_then(|v| v.get("duration_b_us").or_else(|| v.get("durationBUs"))).and_then(Value::as_i64).unwrap_or(1_000_000),
        audio_mode: parse_ab_audio(options.and_then(|v| v.get("audio_mode").or_else(|| v.get("audioMode")))),
    };
    let preview = composition.preview_video_ab_assembly_with_options(clip_a_id, clip_b_id, options)
        .map_err(|error| ("ab_preview_failed", error))?;
    Ok(json!({
        "startUs": preview.start_us,
        "durationUs": preview.duration_us,
        "segmentCount": preview.segment_count,
        "sequenceName": preview.sequence_name,
        "trackName": preview.track_name,
        "segments": preview.segments.iter().map(|segment| json!({
            "source": if segment.source == crate::editing_studio::VideoAbSource::A { "a" } else { "b" },
            "durationUs": segment.duration_us,
        })).collect::<Vec<_>>(),
    }))
}

fn ab_apply(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let clip_a_id = required_str(params, "clipAId")?;
    let clip_b_id = required_str(params, "clipBId")?;
    let options = params.get("options").and_then(Value::as_object);
    let parse_ab_pattern = |value: Option<&Value>| match value.and_then(Value::as_str) {
        Some("asymmetric") => VideoAbPattern::Asymmetric,
        Some("crescendo") => VideoAbPattern::Crescendo,
        _ => VideoAbPattern::Regular,
    };
    let parse_ab_audio = |value: Option<&Value>| match value.and_then(Value::as_str) {
        Some("keep_audio_a") => VideoAbAudioMode::KeepAudioA,
        Some("alternate") => VideoAbAudioMode::Alternate,
        _ => VideoAbAudioMode::Mute,
    };
    let options = VideoAbOptions {
        pattern: parse_ab_pattern(options.and_then(|v| v.get("pattern"))),
        duration_a_us: options.and_then(|v| v.get("duration_a_us").or_else(|| v.get("durationAUs"))).and_then(Value::as_i64).unwrap_or(1_000_000),
        duration_b_us: options.and_then(|v| v.get("duration_b_us").or_else(|| v.get("durationBUs"))).and_then(Value::as_i64).unwrap_or(1_000_000),
        audio_mode: parse_ab_audio(options.and_then(|v| v.get("audio_mode").or_else(|| v.get("audioMode")))),
    };
    mutate_composition(project_id, composition_id, |composition| {
        composition.apply_timeline_edit(&TimelineEdit::AssembleVideoAb {
            clip_a_id: clip_a_id.to_owned(),
            clip_b_id: clip_b_id.to_owned(),
            pattern: Some(options.pattern),
            duration_a_us: Some(options.duration_a_us),
            duration_b_us: Some(options.duration_b_us),
            audio_mode: Some(options.audio_mode),
        })?;
        composition.validate()
    })
}


pub fn handle_sequencer_create(
    project_id: &str,
    params: &serde_json::Value,
    events: &mut Vec<super::protocol::PushEvent>,
) -> Result<serde_json::Value, (&'static str, String)> {
    let pid = project_id.trim();
    if pid.is_empty() {
        return Err(("invalid_params", "Aucun projet actif".to_owned()));
    }
    let layout = params
        .get("layout")
        .and_then(|v| v.as_str())
        .unwrap_or("grid_2x2");
    events.push(super::protocol::PushEvent::new(
        "studio.rhythm.changed",
        serde_json::json!({ "project_id": pid, "action": "sequencer.create", "layout": layout }),
    ));
    Ok(serde_json::json!({ "ok": true, "project_id": pid, "layout": layout }))
}
