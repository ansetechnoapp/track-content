//! Studio handlers: Compositions, Media Hub, Skills, Templates/Quiz, Effects, and Timeline edits.

use super::studio_assets;
use crate::editing_studio::{
    AudioClip, AudioClipKind, Composition, CompositionAspectRatio, CompositionAssetKind,
    CompositionBlendMode, CompositionClipEffect, CompositionClipEffectKind, ImageClip,
    SkillSection, StudioStore, TextAlignment, TextClip, TimelineEdit, TimelineMarker, VideoClip,
    apply_template, apply_template_with_options, audio_skills_catalog,
    build_preset_clip_and_treatment, find_backdrop_track_entry, import_composition_asset,
    load_skill_catalogs, load_template_catalog, motion_skills_catalog, template_catalog_db,
    video_montage_skills_catalog, visual_research_skills_catalog,
    workflow_delivery_skills_catalog,
};
use crate::project_media_paths::ProjectMediaPaths;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub fn handle_studio_bootstrap(project_id: &str) -> Result<Value, (&'static str, String)> {
    let (compositions, composition_warning) = if project_id.trim().is_empty() {
        (Vec::new(), None)
    } else {
        match StudioStore::open().and_then(|store| store.list_compositions(project_id)) {
            Ok(list) => (list, None),
            Err(error) => (Vec::new(), Some(error)),
        }
    };
    let renders = if project_id.trim().is_empty() {
        Vec::new()
    } else {
        StudioStore::open()
            .and_then(|store| store.list_renders(project_id, 0, 50))
            .unwrap_or_default()
    };

    let hub_media = scan_project_hub_media(project_id);
    let templates = load_templates_list(None, None, None, 0, 50);
    let template_bricks = studio_assets::load_template_bricks();
    let web_styles = studio_assets::load_web_styles();
    let skills = load_merged_skills();
    let video_montage_skills = studio_assets::load_video_montage_skills_payload();
    let text_presets = studio_assets::text_presets_catalog_json();
    let sourcing_providers = studio_assets::sourcing_providers_status();
    let effects: Vec<Value> = CompositionClipEffectKind::ALL
        .iter()
        .map(|kind| {
            json!({
                "kind": kind,
                "label": kind.label(),
                "category": kind.category(),
                "description": kind.description(),
            })
        })
        .collect();
    let blend_modes: Vec<Value> = CompositionBlendMode::ALL
        .iter()
        .map(|mode| {
            json!({
                "mode": mode,
                "label": mode.label(),
            })
        })
        .collect();

    Ok(json!({
        "projectId": project_id,
        "compositions": compositions,
        "renders": renders,
        "compositionWarning": composition_warning,
        "compositionState": {
            "loading": false,
            "saving": false,
            "dirty": false,
            "error": composition_warning,
        },
        "hubMedia": hub_media,
        "templates": templates,
        "templateBricks": template_bricks,
        "webStyles": web_styles,
        "skills": skills,
        "videoMontageSkills": video_montage_skills,
        "textPresets": text_presets,
        "sourcingProviders": sourcing_providers,
        "effects": effects,
        "blendModes": blend_modes,
    }))
}

pub fn handle_template_search(params: &Value) -> Result<Value, (&'static str, String)> {
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let kind = params
        .get("kind")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let ratio = params
        .get("ratio")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let offset = params
        .get("offset")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(50) as usize;

    Ok(load_templates_list(query, kind, ratio, offset, limit))
}

pub fn handle_composition_create(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionne d’abord un projet actif.".to_owned()));
    }
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Montage principal");
    let aspect = match params.get("aspectRatio").and_then(Value::as_str) {
        Some("9:16") => CompositionAspectRatio::Portrait9x16,
        _ => CompositionAspectRatio::Landscape16x9,
    };
    let composition = Composition::blank_with_aspect_ratio(project_id, name, aspect);
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let saved = store
        .save_composition(&composition)
        .map_err(|error| ("composition_save_failed", error))?;
    Ok(json!({ "composition": saved }))
}

pub fn handle_composition_delete(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    store
        .delete_composition(project_id, composition_id)
        .map_err(|error| ("composition_delete_failed", error))?;
    Ok(json!({ "deleted": composition_id }))
}

pub fn handle_composition_update_meta(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mut relaid_out_count = 0usize;
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        if let Some(name) = params
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            composition.name = name.to_owned();
        }
        if let Some(ratio) = params.get("aspectRatio").and_then(Value::as_str) {
            match ratio.trim() {
                "9:16" => {
                    composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
                    relaid_out_count = relayout_template_instances_in_place(composition);
                }
                "16:9" => {
                    composition.set_aspect_ratio(CompositionAspectRatio::Landscape16x9);
                    relaid_out_count = relayout_template_instances_in_place(composition);
                }
                "custom" => {
                    let w = params
                        .get("width")
                        .and_then(Value::as_u64)
                        .map_or(composition.width, |v| ((v as u32).clamp(360, 3840)) & !1);
                    let h = params
                        .get("height")
                        .and_then(Value::as_u64)
                        .map_or(composition.height, |v| ((v as u32).clamp(360, 3840)) & !1);
                    composition.width = w.max(360);
                    composition.height = h.max(360);
                    composition.aspect_ratio =
                        CompositionAspectRatio::from_dimensions(composition.width, composition.height);
                }
                _ => {}
            }
        }
        if let Some(engine) = params.get("renderEngine").and_then(Value::as_str) {
            composition.render_engine =
                crate::editing_studio::CompositionRenderEngine::parse(engine)
                    .ok_or_else(|| format!("Moteur de rendu inconnu : {engine}"))?;
        }
        composition.validate()
    })?;
    response["relaidOutTemplates"] = json!(relaid_out_count);
    Ok(response)
}

fn relayout_template_instances_in_place(composition: &mut Composition) -> usize {
    let instances: Vec<(String, String, i64)> = composition
        .template_instances
        .iter()
        .map(|inst| (inst.instance_id.clone(), inst.template_id.clone(), inst.start_us))
        .collect();
    if instances.is_empty() {
        return 0;
    }
    let mut updated = 0usize;
    let empty = Map::new();
    for (instance_id, template_id, start_us) in instances {
        if apply_template(composition, &template_id, start_us, &empty, Some(&instance_id)).is_ok() {
            updated += 1;
        }
    }
    updated
}

pub fn handle_composition_add_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    mutate_composition(project_id, composition_id, |composition| {
        if composition.add_track().is_none() {
            return Err(crate::editing_studio::track_limit_reached_message());
        }
        composition.validate()
    })
}

pub fn handle_composition_toggle_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    let field = required_str(params, "field")?;
    let explicit_value = params.get("value").and_then(Value::as_bool);
    mutate_composition(project_id, composition_id, |composition| {
        let track = composition
            .tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .ok_or_else(|| "Piste introuvable.".to_owned())?;
        let mut locked = track.locked;
        let mut visible = track.visible;
        let mut muted = track.muted;
        match field {
            "visible" => visible = explicit_value.unwrap_or(!visible),
            "muted" => muted = explicit_value.unwrap_or(!muted),
            "locked" => locked = explicit_value.unwrap_or(!locked),
            _ => return Err(format!("Propriété de piste inconnue : {field}")),
        }
        composition.apply_timeline_edit(&TimelineEdit::SetTrackState {
            track_id: track_id.to_owned(),
            locked,
            visible,
            muted,
        })?;
        Ok(())
    })
}

pub fn handle_composition_add_text(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let duration_us = params
        .get("durationUs")
        .and_then(Value::as_i64)
        .unwrap_or(3_000_000)
        .clamp(200_000, 120_000_000);
    let requested_track = params
        .get("trackId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let create_track_on_drop = params
        .get("createTrackOnDrop")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let preset_kind = params
        .get("preset")
        .and_then(Value::as_str)
        .and_then(studio_assets::parse_text_preset_kind);

    let explicit_text = params
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let clip_id = format!("text-{}", uuid::Uuid::new_v4().simple());
    let created_id = clip_id.clone();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let track_id = resolve_insert_track_id(
            composition,
            requested_track.as_deref(),
            create_track_on_drop,
            start_us,
            duration_us,
            &HashSet::new(),
        )?;
        if let Some(preset) = preset_kind {
            let (mut clip, treatment) =
                build_preset_clip_and_treatment(clip_id, track_id, start_us, duration_us, preset);
            if let Some(custom_text) = explicit_text {
                clip.text = custom_text.to_owned();
            }
            if let Some(treatment) = treatment {
                composition
                    .text_audio
                    .treatments
                    .retain(|existing| existing.clip_id != treatment.clip_id);
                composition.text_audio.treatments.push(treatment);
            }
            composition.text_clips.push(clip);
        } else {
            let text = explicit_text.unwrap_or("Nouveau titre");
            let font_size_px = params
                .get("fontSizePx")
                .and_then(Value::as_f64)
                .unwrap_or(54.0)
                .clamp(12.0, 220.0) as f32;
            let color_hex = params
                .get("colorHex")
                .and_then(Value::as_str)
                .filter(|value| crate::editing_studio::parse_color(value).is_some())
                .unwrap_or("#FFFFFF")
                .to_owned();
            let x_percent = params
                .get("xPercent")
                .and_then(Value::as_f64)
                .unwrap_or(50.0)
                .clamp(5.0, 95.0) as f32;
            let y_percent = params
                .get("yPercent")
                .and_then(Value::as_f64)
                .unwrap_or(50.0)
                .clamp(5.0, 95.0) as f32;
            let bold = params.get("bold").and_then(Value::as_bool).unwrap_or(true);
            composition.text_clips.push(TextClip {
                clip_id,
                track_id,
                start_us,
                duration_us,
                text: text.to_owned(),
                font_size_px,
                color_hex,
                x_percent,
                y_percent,
                alignment: TextAlignment::Center,
                bold,
                box_style: None,
            });
        }
        composition.validate()
    })?;
    response["createdClipId"] = json!(created_id);
    Ok(response)
}

pub fn handle_composition_insert_media(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let requested_track = params
        .get("trackId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let create_track_on_drop = params
        .get("createTrackOnDrop")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let asset_id_param = params
        .get("assetId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let source_path_param = params
        .get("sourcePath")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let kind_param = params.get("kind").and_then(Value::as_str);

    let imported_asset = if asset_id_param.is_none() {
        let raw_path = source_path_param.ok_or((
            "invalid_params",
            "Paramètre assetId ou sourcePath requis.".to_owned(),
        ))?;
        let resolved = crate::project_media_paths::resolve_existing_media_path(raw_path);
        if !crate::project_media_paths::is_allowed_media_path(&resolved) {
            return Err((
                "forbidden_media_path",
                "Le fichier média doit résider dans le hub projet autorisé.".to_owned(),
            ));
        }
        let kind = match kind_param {
            Some("video") => CompositionAssetKind::Video,
            Some("audio") => CompositionAssetKind::Audio,
            _ => detect_asset_kind(&resolved).ok_or((
                "unsupported_media",
                "Type de fichier média non pris en charge.".to_owned(),
            ))?,
        };
        Some(
            import_composition_asset(project_id, composition_id, &resolved, kind)
                .map_err(|error| ("media_import_failed", error))?,
        )
    } else {
        None
    };

    let created_clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
    let returned_clip_id = created_clip_id.clone();

    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let asset = if let Some(imported) = imported_asset {
            if let Some(existing) = composition
                .assets
                .iter()
                .find(|candidate| candidate.sha256 == imported.sha256 && candidate.kind == imported.kind)
                .cloned()
            {
                existing
            } else {
                composition.assets.push(imported.clone());
                imported
            }
        } else {
            let asset_id = asset_id_param.ok_or_else(|| "assetId manquant.".to_owned())?;
            composition
                .asset(asset_id)
                .cloned()
                .ok_or_else(|| "Média introuvable dans la composition.".to_owned())?
        };

        let clip_duration_us = match asset.kind {
            CompositionAssetKind::Image => 3_000_000,
            CompositionAssetKind::Video | CompositionAssetKind::Audio => {
                asset.duration_us.max(500_000)
            }
        };
        let track_id = resolve_insert_track_id(
            composition,
            requested_track.as_deref(),
            create_track_on_drop,
            start_us,
            clip_duration_us,
            &HashSet::new(),
        )?;
        match asset.kind {
            CompositionAssetKind::Video => {
                composition.video_clips.push(VideoClip {
                    clip_id: created_clip_id,
                    asset_id: asset.asset_id,
                    track_id,
                    start_us,
                    source_in_us: 0,
                    duration_us: clip_duration_us,
                });
            }
            CompositionAssetKind::Image => {
                composition.image_clips.push(ImageClip {
                    clip_id: created_clip_id,
                    asset_id: asset.asset_id,
                    track_id,
                    start_us,
                    duration_us: clip_duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
            CompositionAssetKind::Audio => {
                composition.audio_clips.push(AudioClip {
                    clip_id: created_clip_id,
                    asset_id: asset.asset_id,
                    track_id,
                    kind: AudioClipKind::Voiceover,
                    start_us,
                    source_in_us: 0,
                    duration_us: clip_duration_us,
                    gain: 1.0,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                    voiceover_generation: None,
                });
            }
        }
        composition.validate()
    })?;
    response["createdClipId"] = json!(returned_clip_id);
    Ok(response)
}

pub fn handle_media_pick_import(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err((
            "no_active_project",
            "Sélectionne d’abord un projet actif.".to_owned(),
        ));
    }
    let composition_id = required_str(params, "compositionId")?;
    let picked = rfd::FileDialog::new()
        .set_title("Importer des médias dans le montage")
        .add_filter(
            "Médias pris en charge",
            &[
                "mp4", "webm", "png", "jpg", "jpeg", "webp", "svg", "mp3", "wav", "m4a", "aac",
                "ogg", "opus", "flac",
            ],
        )
        .add_filter("Vidéos", &["mp4", "webm"])
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "svg"])
        .add_filter("Audio", &["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac"])
        .pick_files();

    let Some(paths) = picked else {
        return Ok(json!({
            "cancelled": true,
            "importedCount": 0,
            "importedAssets": [],
            "errors": [],
        }));
    };

    let mut imported_assets = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        let Some(kind) = detect_asset_kind(&path) else {
            errors.push(format!(
                "Format non pris en charge : {}",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("fichier")
            ));
            continue;
        };
        match import_composition_asset(project_id, composition_id, &path, kind) {
            Ok(asset) => imported_assets.push(asset),
            Err(error) => errors.push(error),
        }
    }

    if imported_assets.is_empty() {
        return Ok(json!({
            "cancelled": false,
            "importedCount": 0,
            "importedAssets": [],
            "errors": errors,
        }));
    }

    let imported_snapshot = imported_assets.clone();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        for asset in imported_assets {
            let duplicate = composition
                .assets
                .iter()
                .any(|existing| existing.sha256 == asset.sha256 && existing.kind == asset.kind);
            if !duplicate {
                composition.assets.push(asset);
            }
        }
        composition.validate()
    })?;

    response["cancelled"] = json!(false);
    response["importedCount"] = json!(imported_snapshot.len());
    response["importedAssets"] = json!(imported_snapshot);
    response["errors"] = json!(errors);
    response["hubMedia"] = json!(scan_project_hub_media(project_id));
    Ok(response)
}

pub fn handle_composition_update_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    mutate_composition(project_id, composition_id, |composition| {
        if !composition.clip_exists(clip_id) {
            return Err("Clip introuvable dans cette composition.".to_owned());
        }

        if let Some(disabled) = params.get("disabled").and_then(Value::as_bool) {
            composition.set_clip_disabled(clip_id, disabled)?;
        }
        if let Some(muted) = params.get("mutedSourceAudio").and_then(Value::as_bool) {
            if muted {
                composition.source_audio_muted_clip_ids.insert(clip_id.to_owned());
            } else {
                composition.source_audio_muted_clip_ids.remove(clip_id);
            }
        }
        if let Some(blend_val) = params.get("blendMode") {
            let mode: CompositionBlendMode = serde_json::from_value(blend_val.clone())
                .map_err(|error| format!("Mode de fusion invalide : {error}"))?;
            if mode == CompositionBlendMode::Normal {
                composition.clip_blend_modes.remove(clip_id);
            } else {
                composition.clip_blend_modes.insert(clip_id.to_owned(), mode);
            }
        }
        if let Some(effect_val) = params.get("addEffectKind") {
            let kind: CompositionClipEffectKind = serde_json::from_value(effect_val.clone())
                .map_err(|error| format!("Effet invalide : {error}"))?;
            let list = composition.clip_effects.entry(clip_id.to_owned()).or_default();
            if let Some(existing) = list.iter_mut().find(|eff| eff.kind == kind) {
                existing.enabled = !existing.enabled;
            } else {
                list.push(CompositionClipEffect {
                    effect_id: format!("eff-{}", uuid::Uuid::new_v4().simple()),
                    kind,
                    intensity: 0.65,
                    enabled: true,
                });
            }
        }
        if let Some(remove_eff_id) = params.get("removeEffectId").and_then(Value::as_str)
            && let Some(list) = composition.clip_effects.get_mut(clip_id)
        {
            list.retain(|eff| eff.effect_id != remove_eff_id);
            if list.is_empty() {
                composition.clip_effects.remove(clip_id);
            }
        }
        if let Some(toggle_eff_id) = params.get("toggleEffectId").and_then(Value::as_str)
            && let Some(list) = composition.clip_effects.get_mut(clip_id)
            && let Some(eff) = list.iter_mut().find(|eff| eff.effect_id == toggle_eff_id)
        {
            eff.enabled = !eff.enabled;
        }
        if let Some(effect_id) = params.get("effectIntensityId").and_then(Value::as_str)
            && let Some(intensity) = params.get("effectIntensity").and_then(Value::as_f64)
            && let Some(list) = composition.clip_effects.get_mut(clip_id)
            && let Some(eff) = list.iter_mut().find(|eff| eff.effect_id == effect_id)
        {
            eff.intensity = (intensity as f32).clamp(0.0, 1.0);
        }

        let new_start = params.get("startUs").and_then(Value::as_i64).map(|v| v.max(0));
        let new_duration = params
            .get("durationUs")
            .and_then(Value::as_i64)
            .map(|v| v.max(100_000));
        let new_track = params
            .get("trackId")
            .and_then(Value::as_str)
            .filter(|id| composition.track_index(id).is_some())
            .map(str::to_owned);
        let new_source_in = params
            .get("sourceInUs")
            .and_then(Value::as_i64)
            .map(|v| v.max(0));

        let timing_or_track_change = new_start.is_some()
            || new_duration.is_some()
            || new_track.is_some()
            || new_source_in.is_some();
        if timing_or_track_change
            && let Some(current_track) = composition.track_id_for_clip(clip_id)
            && composition.track_is_locked(current_track)
        {
            return Err("Déverrouille la piste avant de modifier ce clip.".to_owned());
        }
        if let Some(ref target_tid) = new_track
            && composition.track_is_locked(target_tid)
        {
            return Err("La piste de destination est verrouillée.".to_owned());
        }

        let resolved_track = if (new_start.is_some() || new_track.is_some())
            && new_duration.is_none()
            && let Some((cur_start, cur_dur, cur_track)) = composition.clip_timing_on_track(clip_id)
        {
            let target_start = new_start.unwrap_or(cur_start);
            let desired_track = new_track.as_deref().unwrap_or(cur_track).to_owned();
            let ignore = HashSet::from([clip_id]);
            if track_has_interval_overlap(composition, &desired_track, target_start, cur_dur, &ignore)
            {
                Some(choose_free_track_id(
                    composition,
                    Some(&desired_track),
                    target_start,
                    cur_dur,
                    &ignore,
                )?)
            } else {
                new_track
            }
        } else {
            new_track
        };

        if let Some(clip) = composition.video_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(d) = new_duration {
                clip.duration_us = d;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
            if let Some(si) = new_source_in {
                clip.source_in_us = si;
            }
            return composition.validate();
        }
        if let Some(clip) = composition.image_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(d) = new_duration {
                clip.duration_us = d;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
            return composition.validate();
        }
        if let Some(clip) = composition.text_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(d) = new_duration {
                clip.duration_us = d;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
            if let Some(text) = params.get("text").and_then(Value::as_str) {
                clip.text = text.to_owned();
            }
            if let Some(size) = params.get("fontSizePx").and_then(Value::as_f64) {
                clip.font_size_px = (size as f32).clamp(8.0, 512.0);
            }
            if let Some(color) = params.get("colorHex").and_then(Value::as_str)
                && crate::editing_studio::parse_color(color).is_some()
            {
                clip.color_hex = color.to_owned();
            }
            if let Some(x) = params.get("xPercent").and_then(Value::as_f64) {
                clip.x_percent = (x as f32).clamp(0.0, 100.0);
            }
            if let Some(y) = params.get("yPercent").and_then(Value::as_f64) {
                clip.y_percent = (y as f32).clamp(0.0, 100.0);
            }
            if let Some(bold) = params.get("bold").and_then(Value::as_bool) {
                clip.bold = bold;
            }
            return composition.validate();
        }
        if let Some(clip) = composition.audio_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(d) = new_duration {
                clip.duration_us = d;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
            if let Some(si) = new_source_in {
                clip.source_in_us = si;
            }
            if let Some(gain) = params.get("gain").and_then(Value::as_f64) {
                clip.gain = (gain as f32).clamp(0.0, 4.0);
            }
            return composition.validate();
        }
        if let Some(clip) = composition.graphic_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(d) = new_duration {
                clip.duration_us = d;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
            return composition.validate();
        }
        if let Some(clip) = composition.quiz_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(s) = new_start {
                clip.start_us = s;
            }
            if let Some(t) = resolved_track {
                clip.track_id = t;
            }
        }
        composition.validate()
    })
}

pub(super) fn remove_single_clip_in_place(
    composition: &mut Composition,
    clip_id: &str,
) -> Result<bool, String> {
    if !composition.clip_exists(clip_id) {
        return Ok(false);
    }
    if let Some(track_id) = composition.track_id_for_clip(clip_id)
        && composition.track_is_locked(track_id)
    {
        return Err("Déverrouille la piste avant de supprimer ce clip.".to_owned());
    }
    composition.video_clips.retain(|c| c.clip_id != clip_id);
    composition.image_clips.retain(|c| c.clip_id != clip_id);
    composition.text_clips.retain(|c| c.clip_id != clip_id);
    composition.graphic_clips.retain(|c| c.clip_id != clip_id);
    composition.quiz_clips.retain(|c| c.clip_id != clip_id);
    composition.audio_clips.retain(|c| c.clip_id != clip_id);
    composition
        .image_sequencers
        .retain(|s| s.instance_id != clip_id);

    composition.video_playback_rates.remove(clip_id);
    composition.video_fit_modes.remove(clip_id);
    composition.visual_fit_modes.remove(clip_id);
    composition.canvas_background_modes.remove(clip_id);
    composition.canvas_background_colors.remove(clip_id);
    composition.source_audio_muted_clip_ids.remove(clip_id);
    composition.disabled_clip_ids.remove(clip_id);
    composition.clip_visual_variations.remove(clip_id);
    composition.clip_effects.remove(clip_id);
    composition.clip_blend_modes.remove(clip_id);
    composition.clip_masks.remove(clip_id);
    composition
        .clip_transitions
        .retain(|t| t.from_clip_id != clip_id && t.to_clip_id != clip_id);
    composition.clip_color_grades.remove(clip_id);
    composition.clip_stage_meta.remove(clip_id);
    composition
        .stage_actions
        .retain(|a| a.target_clip_id != clip_id);
    composition.motion_craft_recipes.remove(clip_id);
    composition.teaser_recipes.remove(clip_id);
    for group in &mut composition.transform_groups {
        group.member_clip_ids.retain(|id| id != clip_id);
    }
    composition
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    for sequence in &mut composition.sequences {
        sequence.clip_ids.retain(|id| id != clip_id);
    }
    composition.sequences.retain(|seq| !seq.clip_ids.is_empty());

    if let Ok(mut kf_values) = serde_json::to_value(&composition.keyframes)
        && let Some(arr) = kf_values.as_array_mut()
    {
        arr.retain(|item| {
            item.get("clip_id").and_then(Value::as_str) != Some(clip_id)
                && item.get("target_id").and_then(Value::as_str) != Some(clip_id)
        });
        if let Ok(filtered) = serde_json::from_value(kf_values) {
            composition.keyframes = filtered;
        }
    }
    Ok(true)
}

pub fn handle_composition_delete_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    mutate_composition(project_id, composition_id, |composition| {
        remove_single_clip_in_place(composition, clip_id)?;
        composition.normalize_linked_clip_groups();
        composition.prune_empty_template_tracks();
        composition.validate()
    })
}

pub fn handle_composition_add_marker(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let time_us = params.get("timeUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let label = params
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Repère");
    mutate_composition(project_id, composition_id, |composition| {
        composition.timeline_markers.push(TimelineMarker {
            marker_id: format!("mk-{}", uuid::Uuid::new_v4().simple()),
            time_us,
            label: label.to_owned(),
        });
        composition.timeline_markers.sort_by_key(|m| m.time_us);
        composition.validate()
    })
}

pub fn handle_composition_delete_marker(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let marker_id = required_str(params, "markerId")?;
    mutate_composition(project_id, composition_id, |composition| {
        composition
            .timeline_markers
            .retain(|marker| marker.marker_id != marker_id);
        composition.validate()
    })
}

pub fn handle_template_apply(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let template_id = required_str(params, "templateId")?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let transparent_bg = params
        .get("transparentBackground")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let parameters: Map<String, Value> = params
        .get("parameters")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    mutate_composition(project_id, composition_id, |composition| {
        let instance = apply_template_with_options(
            composition,
            template_id,
            start_us,
            &parameters,
            None,
            false,
        )?;
        if transparent_bg
            && let Some((_, backdrop_track_id)) = find_backdrop_track_entry(&instance)
            && let Some(track) = composition
                .tracks
                .iter_mut()
                .find(|track| track.track_id == *backdrop_track_id)
        {
            track.visible = false;
        }
        composition.validate()
    })
}

pub(super) fn mutate_composition<F>(
    project_id: &str,
    composition_id: &str,
    mutate: F,
) -> Result<Value, (&'static str, String)>
where
    F: FnOnce(&mut Composition) -> Result<(), String>,
{
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let mut composition = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|candidate| candidate.composition_id == composition_id)
        .ok_or(("composition_not_found", "Composition introuvable.".to_owned()))?;
    mutate(&mut composition).map_err(|error| ("composition_edit_failed", error))?;
    let saved = store
        .save_composition(&composition)
        .map_err(|error| ("composition_save_failed", error))?;
    Ok(json!({ "composition": saved }))
}

pub(super) fn track_has_interval_overlap(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    ignore_clip_ids: &HashSet<&str>,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    let overlaps = |clip_id: &str, c_track: &str, c_start: i64, c_dur: i64| {
        c_track == track_id
            && !ignore_clip_ids.contains(clip_id)
            && c_start < end_us
            && c_start.saturating_add(c_dur) > start_us
    };
    composition
        .video_clips
        .iter()
        .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
        || composition
            .image_clips
            .iter()
            .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
        || composition
            .text_clips
            .iter()
            .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
        || composition
            .graphic_clips
            .iter()
            .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
        || composition
            .audio_clips
            .iter()
            .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
        || composition.quiz_clips.iter().any(|c| {
            composition
                .clip_timing_on_track(&c.clip_id)
                .is_some_and(|(s, d, tid)| overlaps(&c.clip_id, tid, s, d))
        })
        || composition
            .image_sequencers
            .iter()
            .any(|c| overlaps(&c.instance_id, &c.track_id, c.start_us, c.duration_us))
}

pub(super) fn resolve_insert_track_id(
    composition: &mut Composition,
    requested: Option<&str>,
    create_track_on_drop: bool,
    start_us: i64,
    duration_us: i64,
    ignore_clip_ids: &HashSet<&str>,
) -> Result<String, String> {
    if create_track_on_drop {
        return composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message);
    }
    choose_free_track_id(composition, requested, start_us, duration_us, ignore_clip_ids)
}

pub(super) fn choose_free_track_id(
    composition: &mut Composition,
    requested: Option<&str>,
    start_us: i64,
    duration_us: i64,
    ignore_clip_ids: &HashSet<&str>,
) -> Result<String, String> {
    if let Some(track_id) = requested
        && composition
            .tracks
            .iter()
            .any(|track| track.track_id == track_id && !track.locked)
        && !track_has_interval_overlap(composition, track_id, start_us, duration_us, ignore_clip_ids)
    {
        return Ok(track_id.to_owned());
    }
    if let Some(track) = composition.tracks.iter().find(|track| {
        !track.locked
            && !track_has_interval_overlap(
                composition,
                &track.track_id,
                start_us,
                duration_us,
                ignore_clip_ids,
            )
    }) {
        return Ok(track.track_id.clone());
    }
    composition
        .add_track()
        .ok_or_else(crate::editing_studio::track_limit_reached_message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TrackMediaFamily {
    Empty,
    AudioOnly,
    VisualOnly,
    Mixed,
}

pub(super) fn clip_is_audio(composition: &Composition, clip_id: &str) -> bool {
    composition.audio_clips.iter().any(|c| c.clip_id == clip_id)
}

pub(super) fn track_media_family(
    composition: &Composition,
    track_id: &str,
    ignore_clip_ids: &HashSet<&str>,
) -> TrackMediaFamily {
    let has_audio = composition
        .audio_clips
        .iter()
        .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()));
    let has_visual = composition
        .video_clips
        .iter()
        .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .image_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .text_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition
            .graphic_clips
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.clip_id.as_str()))
        || composition.quiz_clips.iter().any(|c| {
            !ignore_clip_ids.contains(c.clip_id.as_str())
                && composition
                    .clip_timing_on_track(&c.clip_id)
                    .is_some_and(|(_, _, tid)| tid == track_id)
        })
        || composition
            .image_sequencers
            .iter()
            .any(|c| c.track_id == track_id && !ignore_clip_ids.contains(c.instance_id.as_str()));

    match (has_audio, has_visual) {
        (false, false) => TrackMediaFamily::Empty,
        (true, false) => TrackMediaFamily::AudioOnly,
        (false, true) => TrackMediaFamily::VisualOnly,
        (true, true) => TrackMediaFamily::Mixed,
    }
}

pub(super) fn is_track_compatible_with_clip(
    composition: &Composition,
    track_id: &str,
    moving_is_audio: bool,
    ignore_clip_ids: &HashSet<&str>,
) -> bool {
    match track_media_family(composition, track_id, ignore_clip_ids) {
        TrackMediaFamily::Empty => true,
        TrackMediaFamily::AudioOnly => moving_is_audio,
        TrackMediaFamily::VisualOnly => !moving_is_audio,
        TrackMediaFamily::Mixed => true,
    }
}

/// Cree une nouvelle piste et l'insere exactement a `insert_index` (borne a `0..=tracks.len()`).
pub(super) fn create_track_at_index(
    composition: &mut Composition,
    insert_index: usize,
) -> Result<String, String> {
    let new_id = composition
        .add_track()
        .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
    let appended_idx = composition
        .track_index(&new_id)
        .ok_or_else(|| "Nouvelle piste introuvable.".to_owned())?;
    let new_track = composition.tracks.remove(appended_idx);
    let clamped = insert_index.min(composition.tracks.len());
    composition.tracks.insert(clamped, new_track);
    Ok(new_id)
}

/// Resolution d'empilement facon CapCut lors d'un deplacement vers `desired_track_id` :
/// 1. Si `desired_track_id` est deverrouillee, compatible avec la famille du clip et libre sur `[start_us, end_us]`, la garder.
/// 2. Sinon, si l'utilisateur change volontairement de piste (`desired_track_id != origin_track_id`),
///    chercher d'abord une piste compatible libre au-dessus de `desired_idx` (de `desired_idx - 1` vers `0`),
///    en EXCLUANT `origin_track_id` pour ne jamais faire rebondir le clip a sa position de depart.
/// 3. Si aucune piste libre compatible n'existe au-dessus, creer automatiquement une nouvelle piste
///    juste AU-DESSUS de `desired_idx` (pour un clip visuel/texte) ou juste EN DESSOUS (`desired_idx + 1`) pour un clip audio.
pub(super) fn choose_or_insert_stack_track_id(
    composition: &mut Composition,
    desired_track_id: &str,
    origin_track_id: &str,
    moving_is_audio: bool,
    start_us: i64,
    duration_us: i64,
    ignore_clip_ids: &HashSet<&str>,
) -> Result<String, String> {
    let desired_idx = composition
        .track_index(desired_track_id)
        .ok_or_else(|| "Piste de destination introuvable.".to_owned())?;
    let desired_locked = composition.tracks[desired_idx].locked;
    let desired_compat = is_track_compatible_with_clip(
        composition,
        desired_track_id,
        moving_is_audio,
        ignore_clip_ids,
    );
    let desired_overlap = track_has_interval_overlap(
        composition,
        desired_track_id,
        start_us,
        duration_us,
        ignore_clip_ids,
    );

    if !desired_locked && desired_compat && !desired_overlap {
        return Ok(desired_track_id.to_owned());
    }

    let forbid_origin = desired_track_id != origin_track_id;

    // Recherche vers le haut (priorite visuelle CapCut) pour un clip visuel/texte,
    // ou vers le bas pour un clip audio.
    if !moving_is_audio {
        for idx in (0..desired_idx).rev() {
            let tid = &composition.tracks[idx].track_id;
            if forbid_origin && tid == origin_track_id {
                continue;
            }
            if !composition.tracks[idx].locked
                && is_track_compatible_with_clip(composition, tid, false, ignore_clip_ids)
                && !track_has_interval_overlap(composition, tid, start_us, duration_us, ignore_clip_ids)
            {
                return Ok(tid.clone());
            }
        }
        // Aucune piste libre compatible au-dessus -> insertion automatique juste au-dessus de desired_idx
        return create_track_at_index(composition, desired_idx);
    }

    // Clip audio : chercher d'abord une piste audio/vide libre en dessous de desired_idx
    for idx in (desired_idx + 1)..composition.tracks.len() {
        let tid = &composition.tracks[idx].track_id;
        if forbid_origin && tid == origin_track_id {
            continue;
        }
        if !composition.tracks[idx].locked
            && is_track_compatible_with_clip(composition, tid, true, ignore_clip_ids)
            && !track_has_interval_overlap(composition, tid, start_us, duration_us, ignore_clip_ids)
        {
            return Ok(tid.clone());
        }
    }
    // Sinon inserer juste en dessous de desired_idx
    create_track_at_index(composition, desired_idx + 1)
}

#[allow(dead_code)]
pub(super) fn choose_track_id(
    composition: &mut Composition,
    requested: Option<&str>,
) -> Result<String, String> {
    if let Some(track_id) = requested
        && composition
            .tracks
            .iter()
            .any(|track| track.track_id == track_id && !track.locked)
    {
        return Ok(track_id.to_owned());
    }
    if let Some(track) = composition.tracks.iter().find(|track| !track.locked) {
        return Ok(track.track_id.clone());
    }
    composition
        .add_track()
        .ok_or_else(crate::editing_studio::track_limit_reached_message)
}

fn load_templates_list(
    query: Option<&str>,
    kind: Option<&str>,
    ratio: Option<&str>,
    offset: usize,
    limit: usize,
) -> Value {
    if let Ok(search_resp) = template_catalog_db::search_catalog(query, kind, ratio, offset, limit) {
        return serde_json::to_value(search_resp).unwrap_or_else(|_| json!({ "total": 0, "items": [] }));
    }
    if let Ok(catalog) = load_template_catalog() {
        let items: Vec<Value> = catalog
            .visible_manifests()
            .into_iter()
            .map(|manifest| {
                json!({
                    "id": manifest.id,
                    "version": manifest.version,
                    "kind": manifest.kind.as_deref().unwrap_or("scene"),
                    "category": manifest.category,
                    "name": manifest.name,
                    "description": manifest.description,
                    "duration_seconds_default": manifest.duration_seconds_default,
                    "supported_aspect_ratios": manifest.supported_aspect_ratios,
                })
            })
            .collect();
        let total = items.len();
        return json!({
            "total": total,
            "offset": 0,
            "limit": total,
            "next_offset": null,
            "items": items,
        });
    }
    json!({ "total": 0, "offset": 0, "limit": limit, "next_offset": null, "items": [] })
}

fn load_merged_skills() -> Value {
    let state = load_skill_catalogs().unwrap_or_default();
    let sections = [
        (SkillSection::TextMotion, motion_skills_catalog()),
        (SkillSection::VideoMontage, video_montage_skills_catalog()),
        (SkillSection::Audio, audio_skills_catalog()),
        (SkillSection::VisualResearch, visual_research_skills_catalog()),
        (SkillSection::WorkflowDelivery, workflow_delivery_skills_catalog()),
    ];
    let result: Vec<Value> = sections
        .into_iter()
        .map(|(section, base)| {
            let items = state.merge(section, base);
            json!({
                "section": section,
                "label": section.label(),
                "items": items,
            })
        })
        .collect();
    json!(result)
}

pub fn handle_media_hub_list(project_id: &str) -> Result<Value, (&'static str, String)> {
    Ok(json!({
        "projectId": project_id,
        "hubMedia": scan_project_hub_media(project_id),
    }))
}

pub(super) fn scan_project_hub_media(project_id: &str) -> Vec<Value> {
    if project_id.trim().is_empty() {
        return Vec::new();
    }
    let Ok(paths) = ProjectMediaPaths::for_project_id(project_id) else {
        return Vec::new();
    };
    let Ok(Some(project_dir)) = paths.existing_project_directory() else {
        return Vec::new();
    };

    let categories = [
        ("B-roll", &["01_sources", "b-roll"][..]),
        ("Images", &["01_sources", "images"][..]),
        ("Références", &["01_sources", "references"][..]),
        ("Audio source", &["01_sources", "audio"][..]),
        ("Voix générées", &["02_generations", "voix"][..]),
        ("Images Flow", &["02_generations", "flow_images"][..]),
        ("Rendus 1080p", &["04_rendus", "finals_1080p"][..]),
    ];

    let mut out = Vec::new();
    for (category_label, segments) in categories {
        let mut dir = project_dir.clone();
        for segment in segments {
            dir.push(segment);
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(kind) = detect_asset_kind(&path) else {
                continue;
            };
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("media")
                .to_owned();
            let size_bytes = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            let kind_str = match kind {
                CompositionAssetKind::Video => "video",
                CompositionAssetKind::Image => "image",
                CompositionAssetKind::Audio => "audio",
            };
            out.push(json!({
                "name": name,
                "category": category_label,
                "kind": kind_str,
                "path": path.to_string_lossy(),
                "sizeBytes": size_bytes,
            }));
            if out.len() >= 240 {
                return out;
            }
        }
    }
    out
}

pub(super) fn detect_asset_kind(path: &Path) -> Option<CompositionAssetKind> {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "webm" => Some(CompositionAssetKind::Video),
        "png" | "jpg" | "jpeg" | "webp" | "svg" => Some(CompositionAssetKind::Image),
        "mp3" | "wav" | "m4a" | "aac" | "ogg" | "opus" | "flac" => {
            Some(CompositionAssetKind::Audio)
        }
        _ => None,
    }
}

pub(super) fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", format!("Paramètre {key} requis.")))
}

pub struct MediaDropImportRequest<'a> {
    pub project_id: &'a str,
    pub composition_id: &'a str,
    pub temp_path: &'a Path,
    pub start_us: i64,
    pub requested_track: Option<&'a str>,
    pub create_track: bool,
    pub insert_on_timeline: bool,
}

pub fn handle_media_drop_import(
    request: MediaDropImportRequest<'_>,
) -> Result<Value, (&'static str, String)> {
    if request.project_id.trim().is_empty() {
        return Err((
            "no_active_project",
            "Sélectionne d’abord un projet actif.".to_owned(),
        ));
    }
    let Some(kind) = detect_asset_kind(request.temp_path) else {
        return Err((
            "unsupported_media",
            "Format média non pris en charge (MP4, WebM, PNG, JPG, WebP, SVG, MP3, WAV, M4A, AAC, OGG, Opus, FLAC)."
                .to_owned(),
        ));
    };
    let imported_asset = import_composition_asset(
        request.project_id,
        request.composition_id,
        request.temp_path,
        kind,
    )
    .map_err(|error| ("media_import_failed", error))?;

    let mut created_clip_id: Option<String> = None;
    let mut final_asset_id = imported_asset.asset_id.clone();

    let mut response = mutate_composition(
        request.project_id,
        request.composition_id,
        |composition| {
            let asset = if let Some(existing) = composition
                .assets
                .iter()
                .find(|candidate| {
                    candidate.sha256 == imported_asset.sha256 && candidate.kind == imported_asset.kind
                })
                .cloned()
            {
                existing
            } else {
                composition.assets.push(imported_asset.clone());
                imported_asset.clone()
            };
            final_asset_id = asset.asset_id.clone();

            if request.insert_on_timeline {
                let clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
                let clip_duration_us = match asset.kind {
                    CompositionAssetKind::Image => 3_000_000,
                    CompositionAssetKind::Video | CompositionAssetKind::Audio => {
                        asset.duration_us.max(500_000)
                    }
                };
                let track_id = resolve_insert_track_id(
                    composition,
                    request.requested_track,
                    request.create_track,
                    request.start_us.max(0),
                    clip_duration_us,
                    &HashSet::new(),
                )?;
                match asset.kind {
                    CompositionAssetKind::Video => {
                        composition.video_clips.push(VideoClip {
                            clip_id: clip_id.clone(),
                            asset_id: asset.asset_id,
                            track_id,
                            start_us: request.start_us.max(0),
                            source_in_us: 0,
                            duration_us: clip_duration_us,
                        });
                    }
                    CompositionAssetKind::Image => {
                        composition.image_clips.push(ImageClip {
                            clip_id: clip_id.clone(),
                            asset_id: asset.asset_id,
                            track_id,
                            start_us: request.start_us.max(0),
                            duration_us: clip_duration_us,
                            design_frame_id: None,
                            scene_id: None,
                            auto_timing: false,
                        });
                    }
                    CompositionAssetKind::Audio => {
                        composition.audio_clips.push(AudioClip {
                            clip_id: clip_id.clone(),
                            asset_id: asset.asset_id,
                            track_id,
                            kind: AudioClipKind::Voiceover,
                            start_us: request.start_us.max(0),
                            source_in_us: 0,
                            duration_us: clip_duration_us,
                            gain: 1.0,
                            fade_in_us: 0,
                            fade_out_us: 0,
                            narration_text: String::new(),
                            voiceover_generation: None,
                        });
                    }
                }
                created_clip_id = Some(clip_id);
            }
            composition.validate()
        },
    )?;

    response["assetId"] = json!(final_asset_id);
    response["createdClipId"] = json!(created_clip_id);
    response["hubMedia"] = json!(scan_project_hub_media(request.project_id));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::MAX_COMPOSITION_TRACKS;

    #[test]
    fn resolve_insert_track_id_creates_new_track_even_when_existing_is_free() {
        let mut comp = Composition::blank("proj-test", "Montage 1");
        assert_eq!(comp.tracks.len(), 1);
        let first_track_id = comp.tracks[0].track_id.clone();

        let created = resolve_insert_track_id(&mut comp, Some(&first_track_id), true, 0, 1_000_000, &HashSet::new())
            .expect("new track created");
        assert_ne!(created, first_track_id);
        assert_eq!(comp.tracks.len(), 2);
        assert_eq!(comp.tracks[1].name, "Piste 2");
    }

    #[test]
    fn resolve_insert_track_id_respects_max_composition_tracks() {
        let mut comp = Composition::blank("proj-test", "Montage 1");
        while comp.tracks.len() < MAX_COMPOSITION_TRACKS {
            assert!(comp.add_track().is_some());
        }
        let err = resolve_insert_track_id(&mut comp, None, true, 0, 1_000_000, &HashSet::new())
            .expect_err("track limit enforced");
        assert!(err.contains(&MAX_COMPOSITION_TRACKS.to_string()));
    }
}
