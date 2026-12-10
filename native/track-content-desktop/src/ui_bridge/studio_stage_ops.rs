//! Opérations backend RPC `studio.stage.*` pour le Mode Plateau (Stage Director).

use super::studio_data::{mutate_composition, required_str};
use crate::editing_studio::Composition;
use crate::editing_studio::stage_director::{
    ClipStageMeta, StageActionClip, StageActionKind, StageCameraKey, StageDirectorPatch,
    StageFocusMode, StageSemanticRole, StageUnifiedEasing,
};
use crate::editing_studio::stage_worlds::{
    MAX_STAGE_LIGHTS, StageLight, StageLightBlendMode, StageLightKey, StageLightPreset,
    StageTextureKind, find_stage_world_preset, stage_world_catalog,
};
use serde_json::{Value, json};

pub fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
) -> Option<Result<Value, (&'static str, String)>> {
    match method {
        "studio.stage.set_clip_meta" => Some(handle_set_clip_meta(pid, params)),
        "studio.stage.upsert_action" => Some(handle_upsert_action(pid, params)),
        "studio.stage.delete_action" => Some(handle_delete_action(pid, params)),
        "studio.stage.set_camera" => Some(handle_set_camera(pid, params)),
        "studio.stage.apply_patch" => Some(handle_apply_patch(pid, params)),
        "studio.stage.export_patch" => Some(handle_export_patch(pid, params)),
        "studio.stage.world_list" => Some(handle_world_list()),
        "studio.stage.world_apply" => Some(handle_world_apply(pid, params)),
        "studio.stage.light_upsert" => Some(handle_light_upsert(pid, params)),
        "studio.stage.light_delete" => Some(handle_light_delete(pid, params)),
        "studio.stage.rig_set" => Some(super::studio_stage_compose::handle_rig_set(pid, params)),
        "studio.stage.rig_auto_fit" => Some(super::studio_stage_compose::handle_rig_auto_fit(pid, params)),
        "studio.stage.compose_shot" => Some(super::studio_stage_compose::handle_compose_shot(pid, params)),
        _ => None,
    }
}

pub(crate) fn ensure_clip_track_unlocked(comp: &Composition, clip_id: &str) -> Result<(), String> {
    let track_id = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .map(|c| c.track_id.as_str())
        .or_else(|| {
            comp.image_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.as_str())
        })
        .or_else(|| {
            comp.graphic_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.as_str())
        })
        .or_else(|| {
            comp.text_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.as_str())
        })
        .or_else(|| {
            comp.quiz_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.as_str())
        });
    if let Some(tid) = track_id
        && comp.tracks.iter().any(|t| t.track_id == tid && t.locked)
    {
        return Err(format!("track_locked: la piste '{tid}' est verrouillée"));
    }
    Ok(())
}

fn infer_default_role(comp: &Composition, clip_id: &str) -> StageSemanticRole {
    if comp.text_clips.iter().any(|c| c.clip_id == clip_id) {
        return StageSemanticRole::Title;
    }
    let layer_count =
        comp.video_clips.len() + comp.image_clips.len() + comp.graphic_clips.len();
    if layer_count > 1 {
        let on_first_track = comp.tracks.first().is_some_and(|t| {
            comp.video_clips
                .iter()
                .any(|c| c.clip_id == clip_id && c.track_id == t.track_id)
                || comp
                    .image_clips
                    .iter()
                    .any(|c| c.clip_id == clip_id && c.track_id == t.track_id)
        });
        if on_first_track {
            return StageSemanticRole::Background;
        }
    }
    StageSemanticRole::Prop
}

pub(crate) fn apply_set_clip_meta(
    comp: &mut Composition,
    clip_id: &str,
    role: Option<StageSemanticRole>,
    z_depth: Option<f32>,
    ground_offset_y: Option<f32>,
    behind_characters: Option<bool>,
) -> Result<ClipStageMeta, String> {
    if !comp.clip_exists(clip_id) {
        return Err(format!("Clip introuvable : {clip_id}"));
    }
    ensure_clip_track_unlocked(comp, clip_id)?;
    let mut meta = comp
        .clip_stage_meta
        .get(clip_id)
        .cloned()
        .unwrap_or_else(|| ClipStageMeta {
            role: infer_default_role(comp, clip_id),
            ..Default::default()
        });
    if let Some(r) = role {
        meta.role = r;
    }
    if let Some(z) = z_depth {
        meta.z_depth = z;
    }
    if let Some(g) = ground_offset_y {
        meta.ground_offset_y = g;
    }
    if let Some(b) = behind_characters {
        meta.behind_characters = b;
    }
    comp.clip_stage_meta
        .insert(clip_id.to_owned(), meta.clone());
    comp.prune_stale_stage_refs();
    comp.validate()?;
    Ok(meta)
}

pub fn handle_set_clip_meta(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let role: Option<StageSemanticRole> = params
        .get("role")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("role invalide : {e}")))?;
    let z_depth = params
        .get("zDepth")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let ground_offset_y = params
        .get("groundOffsetY")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let behind_characters = params.get("behindCharacters").and_then(Value::as_bool);

    let mut saved_meta = ClipStageMeta::default();
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        saved_meta = apply_set_clip_meta(
            comp,
            clip_id,
            role,
            z_depth,
            ground_offset_y,
            behind_characters,
        )?;
        Ok(())
    })?;
    if let Some(obj) = response.as_object_mut() {
        obj.insert("meta".to_owned(), json!(saved_meta));
    }
    Ok(response)
}

pub(crate) fn apply_upsert_action(
    comp: &mut Composition,
    action: StageActionClip,
) -> Result<String, String> {
    if !comp.clip_exists(&action.target_clip_id) {
        return Err(format!("Clip cible introuvable : {}", action.target_clip_id));
    }
    ensure_clip_track_unlocked(comp, &action.target_clip_id)?;
    let id = action.action_id.clone();
    if let Some(existing) = comp
        .stage_actions
        .iter_mut()
        .find(|a| a.action_id == action.action_id)
    {
        *existing = action;
    } else {
        comp.stage_actions.push(action);
    }
    comp.prune_stale_stage_refs();
    comp.validate()?;
    Ok(id)
}

pub fn handle_upsert_action(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let target_clip_id = required_str(params, "targetClipId")?.to_owned();
    let kind: StageActionKind = params
        .get("kind")
        .ok_or(("invalid_params", "kind requis".to_owned()))
        .and_then(|v| {
            serde_json::from_value(v.clone())
                .map_err(|e| ("invalid_params", format!("kind invalide : {e}")))
        })?;
    let start_us = params
        .get("startUs")
        .and_then(Value::as_i64)
        .ok_or(("invalid_params", "startUs requis".to_owned()))?;
    let duration_us = params
        .get("durationUs")
        .and_then(Value::as_i64)
        .ok_or(("invalid_params", "durationUs requis".to_owned()))?;
    let easing: StageUnifiedEasing = params
        .get("easing")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("easing invalide : {e}")))?
        .unwrap_or_default();
    let intensity = params
        .get("intensity")
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .unwrap_or(1.0);
    let action_id = params
        .get("actionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("act_{}", uuid::Uuid::new_v4().simple()));

    let action = StageActionClip {
        action_id: action_id.clone(),
        target_clip_id,
        kind,
        start_us,
        duration_us,
        easing,
        intensity,
    };

    let mut response = mutate_composition(project_id, composition_id, |comp| {
        apply_upsert_action(comp, action.clone())?;
        Ok(())
    })?;
    if let Some(obj) = response.as_object_mut() {
        obj.insert("actionId".to_owned(), json!(action_id));
    }
    Ok(response)
}

pub(crate) fn apply_delete_action(
    comp: &mut Composition,
    action_id: &str,
) -> Result<(), String> {
    if let Some(act) = comp.stage_actions.iter().find(|a| a.action_id == action_id) {
        let target = act.target_clip_id.clone();
        ensure_clip_track_unlocked(comp, &target)?;
    }
    let before = comp.stage_actions.len();
    comp.stage_actions.retain(|a| a.action_id != action_id);
    if comp.stage_actions.len() == before {
        return Err(format!("Action introuvable : {action_id}"));
    }
    comp.validate()?;
    Ok(())
}

pub fn handle_delete_action(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let action_id = required_str(params, "actionId")?;

    mutate_composition(project_id, composition_id, |comp| {
        apply_delete_action(comp, action_id)
    })
}

pub fn handle_set_camera(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let focus_mode: Option<StageFocusMode> = params
        .get("focusMode")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("focusMode invalide : {e}")))?;
    let aperture = params
        .get("aperture")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let unified_easing: Option<StageUnifiedEasing> = params
        .get("unifiedEasing")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("unifiedEasing invalide : {e}")))?;
    let keyframes: Option<Vec<StageCameraKey>> = params
        .get("keyframes")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("keyframes invalide : {e}")))?;
    let upsert_key: Option<StageCameraKey> = params
        .get("upsertKey")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_params", format!("upsertKey invalide : {e}")))?;
    let clear_keys = params
        .get("clearKeys")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    mutate_composition(project_id, composition_id, |comp| {
        if let Some(fm) = focus_mode.clone() {
            comp.stage_camera.focus_mode = fm;
        }
        if let Some(ap) = aperture {
            comp.stage_camera.aperture = ap;
        }
        if let Some(ue) = unified_easing {
            comp.stage_camera.unified_easing = ue;
        }
        if clear_keys {
            comp.stage_camera.keyframes.clear();
        }
        if let Some(keys) = keyframes.clone() {
            comp.stage_camera.keyframes = keys;
        }
        if let Some(key) = upsert_key.clone() {
            if let Some(existing) = comp
                .stage_camera
                .keyframes
                .iter_mut()
                .find(|k| k.frame == key.frame)
            {
                *existing = key;
            } else {
                comp.stage_camera.keyframes.push(key);
            }
            comp.stage_camera.keyframes.sort_by_key(|k| k.frame);
        }
        comp.validate()?;
        Ok(())
    })
}

pub(crate) fn apply_stage_patch_to_comp(
    comp: &mut Composition,
    patch: StageDirectorPatch,
) -> Result<(), String> {
    if patch.schema_version != "stage-director-patch.v1" {
        return Err(format!(
            "schema_version invalide : {} (attendu stage-director-patch.v1)",
            patch.schema_version
        ));
    }
    if let Some(meta) = patch.clip_stage_meta {
        comp.clip_stage_meta = meta;
    }
    if let Some(actions) = patch.stage_actions {
        comp.stage_actions = actions;
    }
    if let Some(cam) = patch.stage_camera {
        comp.stage_camera = cam;
    }
    if let Some(world) = patch.stage_world {
        comp.stage_world = Some(world);
    }
    if let Some(lights) = patch.stage_lights {
        comp.stage_lights = lights;
    }
    comp.prune_stale_stage_refs();
    comp.validate()?;
    Ok(())
}

pub fn handle_apply_patch(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let patch: StageDirectorPatch = params
        .get("patch")
        .ok_or(("invalid_params", "patch requis".to_owned()))
        .and_then(|v| {
            serde_json::from_value(v.clone())
                .map_err(|e| ("invalid_params", format!("patch invalide : {e}")))
        })?;

    mutate_composition(project_id, composition_id, |comp| {
        apply_stage_patch_to_comp(comp, patch.clone())
    })
}

pub fn handle_export_patch(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let store = crate::editing_studio::StudioStore::open().map_err(|e| ("storage_error", e))?;
    let comp = store
        .list_compositions(project_id)
        .map_err(|e| ("storage_error", e))?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| ("not_found", format!("Composition introuvable : {composition_id}")))?;
    let patch = StageDirectorPatch {
        schema_version: "stage-director-patch.v1".to_owned(),
        clip_stage_meta: Some(comp.clip_stage_meta),
        stage_actions: Some(comp.stage_actions),
        stage_camera: Some(comp.stage_camera),
        stage_world: comp.stage_world,
        stage_lights: if comp.stage_lights.is_empty() {
            None
        } else {
            Some(comp.stage_lights)
        },
    };
    Ok(json!({ "patch": patch }))
}

pub fn handle_world_list() -> Result<Value, (&'static str, String)> {
    Ok(json!({ "worlds": stage_world_catalog() }))
}

fn get_opt_f32(obj: &serde_json::Map<String, Value>, camel: &str, snake: &str) -> Option<f32> {
    obj.get(camel)
        .or_else(|| obj.get(snake))
        .and_then(Value::as_f64)
        .map(|v| v as f32)
}

fn get_opt_str<'a>(
    obj: &'a serde_json::Map<String, Value>,
    camel: &str,
    snake: &str,
) -> Option<&'a str> {
    obj.get(camel)
        .or_else(|| obj.get(snake))
        .and_then(Value::as_str)
}

fn get_opt_json<'a>(
    obj: &'a serde_json::Map<String, Value>,
    camel: &str,
    snake: &str,
) -> Option<&'a Value> {
    obj.get(camel)
        .or_else(|| obj.get(snake))
        .filter(|v| !v.is_null())
}

fn get_opt_bool(
    obj: &serde_json::Map<String, Value>,
    camel: &str,
    snake: &str,
) -> Option<bool> {
    get_opt_json(obj, camel, snake).and_then(Value::as_bool)
}

pub(crate) fn apply_world_to_comp(
    comp: &mut Composition,
    world_id: Option<&str>,
    include_default_lights: Option<bool>,
    clear_lights: bool,
    overrides: Option<&Value>,
) -> Result<(), String> {
    let trimmed = world_id.map(str::trim).filter(|s| !s.is_empty());
    let Some(wid) = trimmed else {
        comp.stage_world = None;
        if clear_lights {
            comp.stage_lights.clear();
        }
        comp.validate()?;
        return Ok(());
    };

    let preset =
        find_stage_world_preset(wid).ok_or_else(|| format!("World inconnu : {wid}"))?;
    let changed_world = comp
        .stage_world
        .as_ref()
        .map(|w| w.world_id != wid)
        .unwrap_or(true);
    let mut cfg = if changed_world {
        preset.config
    } else {
        comp.stage_world.clone().unwrap_or(preset.config)
    };

    if let Some(ov) = overrides.and_then(Value::as_object) {
        if let Some(bg) = get_opt_str(ov, "backgroundHex", "background_hex") {
            cfg.background_hex = bg.to_owned();
        }
        if let Some(grad) = ov.get("gradientHex").or_else(|| ov.get("gradient_hex")) {
            cfg.gradient_hex = grad.as_str().map(str::to_owned);
        }
        if let Some(tk) = ov.get("textureKind").or_else(|| ov.get("texture_kind")) {
            cfg.texture_kind = serde_json::from_value::<StageTextureKind>(tk.clone())
                .map_err(|e| format!("texture_kind invalide : {e}"))?;
        }
        if let Some(v) = get_opt_f32(ov, "textureOpacity", "texture_opacity") {
            cfg.texture_opacity = v;
        }
        if let Some(v) = get_opt_f32(ov, "blendWithOriginal", "blend_with_original") {
            cfg.blend_with_original = v;
        }
        if let Some(v) = get_opt_f32(ov, "warmth", "warmth") {
            cfg.warmth = v;
        }
        if let Some(v) = get_opt_f32(ov, "contrast", "contrast") {
            cfg.contrast = v;
        }
        if let Some(v) = get_opt_f32(ov, "saturation", "saturation") {
            cfg.saturation = v;
        }
        if let Some(v) = get_opt_f32(ov, "vignette", "vignette") {
            cfg.vignette = v;
        }
        if let Some(v) = get_opt_f32(ov, "grain", "grain") {
            cfg.grain = v;
        }
    }

    comp.stage_world = Some(cfg);
    let inject_lights = include_default_lights.unwrap_or(changed_world);
    if inject_lights {
        comp.stage_lights = preset.default_lights;
    }
    comp.validate()?;
    Ok(())
}

pub fn handle_world_apply(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let world_id = params.get("worldId").and_then(Value::as_str);
    let include_default_lights = params
        .get("includeDefaultLights")
        .and_then(Value::as_bool);
    let clear_lights = params
        .get("clearLights")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let overrides = params.get("overrides");

    mutate_composition(project_id, composition_id, |comp| {
        apply_world_to_comp(
            comp,
            world_id,
            include_default_lights,
            clear_lights,
            overrides,
        )
    })
}

pub(crate) fn apply_light_delete_to_comp(
    comp: &mut Composition,
    light_id: &str,
) -> Result<(), String> {
    let before = comp.stage_lights.len();
    comp.stage_lights.retain(|l| l.light_id != light_id);
    if comp.stage_lights.len() == before {
        return Err(format!("Lumière introuvable : {light_id}"));
    }
    comp.validate()?;
    Ok(())
}

/// Applique une mise à jour partielle ou complète de lumière, partagée entre la RPC
/// `studio.stage.light_upsert` et la route CLI `editing-studio stage light-upsert`.
/// Accepte camelCase, snake_case et un champ `light` complet.
pub(crate) fn apply_light_upsert_value(
    comp: &mut Composition,
    params: &Value,
) -> Result<String, String> {
    if let Some(full) = params.get("light").filter(|v| v.is_object()) {
        let light: StageLight = serde_json::from_value(full.clone())
            .map_err(|e| format!("light invalide : {e}"))?;
        let lid = light.light_id.clone();
        if let Some(existing) = comp.stage_lights.iter_mut().find(|l| l.light_id == lid) {
            *existing = light;
        } else {
            if comp.stage_lights.len() >= MAX_STAGE_LIGHTS {
                return Err(format!("Maximum {MAX_STAGE_LIGHTS} lumières atteint"));
            }
            comp.stage_lights.push(light);
        }
        comp.validate()?;
        return Ok(lid);
    }

    let obj = params
        .as_object()
        .ok_or_else(|| "paramètres lumière invalides".to_owned())?;
    let light_id = get_opt_str(obj, "lightId", "light_id")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("light_{}", uuid::Uuid::new_v4().simple()));
    let name = get_opt_str(obj, "name", "name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let preset: Option<StageLightPreset> = get_opt_json(obj, "preset", "preset")
        .map(|v| {
            serde_json::from_value(v.clone()).map_err(|e| format!("preset invalide : {e}"))
        })
        .transpose()?;
    let color_hex = get_opt_str(obj, "colorHex", "color_hex").map(str::to_owned);
    let intensity = get_opt_f32(obj, "intensity", "intensity");
    let radius_percent = get_opt_f32(obj, "radiusPercent", "radius_percent");
    let softness = get_opt_f32(obj, "softness", "softness");
    let blend_mode: Option<StageLightBlendMode> = get_opt_json(obj, "blendMode", "blend_mode")
        .map(|v| {
            serde_json::from_value(v.clone()).map_err(|e| format!("blendMode invalide : {e}"))
        })
        .transpose()?;
    let enabled = get_opt_bool(obj, "enabled", "enabled");
    let unified_easing: Option<StageUnifiedEasing> =
        get_opt_json(obj, "unifiedEasing", "unified_easing")
            .map(|v| {
                serde_json::from_value(v.clone())
                    .map_err(|e| format!("unifiedEasing invalide : {e}"))
            })
            .transpose()?;
    let clear_keys = get_opt_bool(obj, "clearKeys", "clear_keys").unwrap_or(false);
    let keyframes: Option<Vec<StageLightKey>> = get_opt_json(obj, "keyframes", "keyframes")
        .map(|v| {
            serde_json::from_value(v.clone())
                .map_err(|e| format!("keyframes invalides : {e}"))
        })
        .transpose()?;
    let upsert_key: Option<StageLightKey> = get_opt_json(obj, "upsertKey", "upsert_key")
        .map(|v| {
            serde_json::from_value(v.clone()).map_err(|e| format!("upsertKey invalide : {e}"))
        })
        .transpose()?;

    if let Some(existing) = comp
        .stage_lights
        .iter_mut()
        .find(|l| l.light_id == light_id)
    {
        if let Some(n) = &name {
            existing.name = n.clone();
        }
        if let Some(p) = preset {
            existing.preset = p;
        }
        if let Some(c) = &color_hex {
            existing.color_hex = c.clone();
        }
        if let Some(i) = intensity {
            existing.intensity = i;
        }
        if let Some(r) = radius_percent {
            existing.radius_percent = r;
        }
        if let Some(s) = softness {
            existing.softness = s;
        }
        if let Some(b) = blend_mode {
            existing.blend_mode = b;
        }
        if let Some(e) = enabled {
            existing.enabled = e;
        }
        if let Some(u) = unified_easing {
            existing.unified_easing = u;
        }
        if clear_keys {
            existing.keyframes.clear();
        }
        if let Some(keys) = &keyframes {
            existing.keyframes = keys.clone();
        }
        if let Some(k) = &upsert_key {
            if let Some(ek) = existing.keyframes.iter_mut().find(|ek| ek.frame == k.frame) {
                *ek = k.clone();
            } else {
                existing.keyframes.push(k.clone());
            }
        }
        existing.keyframes.sort_by_key(|k| k.frame);
    } else {
        if comp.stage_lights.len() >= MAX_STAGE_LIGHTS {
            return Err(format!("Maximum {MAX_STAGE_LIGHTS} lumières atteint"));
        }
        let mut new_light = StageLight {
            light_id: light_id.clone(),
            name: name.clone().unwrap_or_else(|| "Lumière".to_owned()),
            preset: preset.unwrap_or_default(),
            color_hex: color_hex.clone().unwrap_or_else(|| "#ffcf87".to_owned()),
            intensity: intensity.unwrap_or(0.65),
            radius_percent: radius_percent.unwrap_or(46.0),
            softness: softness.unwrap_or(0.72),
            blend_mode: blend_mode.unwrap_or_default(),
            enabled: enabled.unwrap_or(true),
            unified_easing: unified_easing.unwrap_or_default(),
            keyframes: keyframes.clone().unwrap_or_default(),
        };
        if let Some(k) = &upsert_key {
            new_light.keyframes.push(k.clone());
        }
        new_light.keyframes.sort_by_key(|k| k.frame);
        comp.stage_lights.push(new_light);
    }
    comp.validate()?;
    Ok(light_id)
}

pub fn handle_light_upsert(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mut light_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        light_id = apply_light_upsert_value(comp, params)?;
        Ok(())
    })?;

    if let Some(obj) = response.as_object_mut() {
        obj.insert("lightId".to_owned(), json!(light_id));
    }
    Ok(response)
}

pub fn handle_light_delete(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let light_id = required_str(params, "lightId")?;
    mutate_composition(project_id, composition_id, |comp| {
        apply_light_delete_to_comp(comp, light_id)
    })
    .map_err(|(code, msg)| {
        if msg.starts_with("Lumière introuvable") {
            ("not_found", msg)
        } else {
            (code, msg)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::stage_director::StageCameraTrack;
    use crate::editing_studio::{CompositionTrack, TextClip};

    fn sample_comp() -> Composition {
        let mut comp = Composition::blank("proj_1", "Test");
        comp.tracks.push(CompositionTrack {
            track_id: "track_1".to_owned(),
            name: "Visuel".to_owned(),
            muted: false,
            locked: false,
            visible: true,
        });
        let clip: TextClip = serde_json::from_value(json!({
            "clip_id": "clip_1",
            "track_id": "track_1",
            "text": "Hello",
            "start_us": 0,
            "duration_us": 2_000_000,
            "font_size_px": 48.0,
            "color_hex": "#FFFFFF",
            "x_percent": 50.0,
            "y_percent": 50.0,
            "alignment": "center",
            "bold": false,
            "italic": false
        }))
        .expect("text clip json");
        comp.text_clips.push(clip);
        comp
    }

    #[test]
    fn set_clip_meta_and_upsert_action_validate() {
        let mut comp = sample_comp();
        let meta = apply_set_clip_meta(
            &mut comp,
            "clip_1",
            Some(StageSemanticRole::Character),
            Some(0.4),
            Some(0.0),
            Some(false),
        )
        .expect("meta ok");
        assert_eq!(meta.role, StageSemanticRole::Character);

        let action_id = apply_upsert_action(
            &mut comp,
            StageActionClip {
                action_id: "act_1".to_owned(),
                target_clip_id: "clip_1".to_owned(),
                kind: StageActionKind::RiseIn,
                start_us: 0,
                duration_us: 500_000,
                easing: StageUnifiedEasing::Smooth,
                intensity: 1.0,
            },
        )
        .expect("action ok");
        assert_eq!(action_id, "act_1");
        assert_eq!(comp.stage_actions.len(), 1);
    }

    #[test]
    fn apply_stage_patch_rejects_wrong_schema_version() {
        let mut comp = sample_comp();
        let patch = StageDirectorPatch {
            schema_version: "wrong.v1".to_owned(),
            clip_stage_meta: None,
            stage_actions: None,
            stage_camera: Some(StageCameraTrack::default()),
            stage_world: None,
            stage_lights: None,
        };
        assert!(apply_stage_patch_to_comp(&mut comp, patch).is_err());
    }

    #[test]
    fn locked_track_rejects_stage_mutations() {
        let mut comp = sample_comp();
        apply_upsert_action(
            &mut comp,
            StageActionClip {
                action_id: "act_1".to_owned(),
                target_clip_id: "clip_1".to_owned(),
                kind: StageActionKind::RiseIn,
                start_us: 0,
                duration_us: 500_000,
                easing: StageUnifiedEasing::Smooth,
                intensity: 1.0,
            },
        )
        .expect("action ok");

        if let Some(t) = comp.tracks.iter_mut().find(|t| t.track_id == "track_1") {
            t.locked = true;
        }

        assert!(apply_set_clip_meta(
            &mut comp,
            "clip_1",
            Some(StageSemanticRole::Character),
            None,
            None,
            None,
        )
        .is_err());
        assert!(apply_upsert_action(
            &mut comp,
            StageActionClip {
                action_id: "act_2".to_owned(),
                target_clip_id: "clip_1".to_owned(),
                kind: StageActionKind::RiseIn,
                start_us: 0,
                duration_us: 500_000,
                easing: StageUnifiedEasing::Smooth,
                intensity: 1.0,
            },
        )
        .is_err());
        assert!(apply_delete_action(&mut comp, "act_1").is_err());
    }

    #[test]
    fn world_apply_same_world_preserves_previous_overrides() {
        let mut comp = sample_comp();
        apply_world_to_comp(
            &mut comp,
            Some("doc_old_paper"),
            Some(false),
            false,
            Some(&json!({ "grain": 0.7 })),
        )
        .expect("premier world_apply");
        apply_world_to_comp(
            &mut comp,
            Some("doc_old_paper"),
            Some(false),
            false,
            Some(&json!({ "vignette": 0.8 })),
        )
        .expect("second world_apply");
        let world = comp.stage_world.clone().expect("stage_world présent");
        assert!((world.grain - 0.7).abs() < 1e-6, "grain écrasé : {}", world.grain);
        assert!(
            (world.vignette - 0.8).abs() < 1e-6,
            "vignette non appliquée : {}",
            world.vignette
        );
    }

    #[test]
    fn light_upsert_roundtrip_keeps_world_and_deletes() {
        let mut comp = sample_comp();
        apply_world_to_comp(
            &mut comp,
            Some("doc_old_paper"),
            Some(false),
            false,
            Some(&json!({ "grain": 0.42 })),
        )
        .expect("world_apply ok");
        assert!(comp.stage_lights.is_empty(), "aucune lumière injectée");

        let light_id = apply_light_upsert_value(
            &mut comp,
            &json!({
                "name": "Accent test",
                "colorHex": "#38bdf8",
                "intensity": 0.5,
                "radiusPercent": 40.0,
                "softness": 0.6,
                "upsertKey": { "frame": 12, "x_percent": 30.0, "y_percent": 40.0 }
            }),
        )
        .expect("création lumière");
        assert_eq!(comp.stage_lights.len(), 1);

        apply_light_upsert_value(
            &mut comp,
            &json!({ "lightId": light_id, "intensity": 0.9, "upsert_key": { "frame": 12, "x_percent": 55.0, "y_percent": 45.0 } }),
        )
        .expect("mise à jour lumière");
        let light = comp
            .stage_lights
            .iter()
            .find(|l| l.light_id == light_id)
            .expect("lumière présente");
        assert!((light.intensity - 0.9).abs() < 1e-6);
        assert_eq!(light.keyframes.len(), 1, "clé frame 12 mise à jour");
        assert!((light.keyframes[0].x_percent - 55.0).abs() < 1e-6);
        assert_eq!(
            comp.stage_world.as_ref().map(|w| w.grain),
            Some(0.42),
            "le world survit aux mutations lumière"
        );

        apply_light_delete_to_comp(&mut comp, &light_id).expect("suppression lumière");
        assert!(comp.stage_lights.iter().all(|l| l.light_id != light_id));
    }

    #[test]
    fn light_upsert_accepts_full_light_payload() {
        let mut comp = sample_comp();
        let light_id = apply_light_upsert_value(
            &mut comp,
            &json!({
                "light": {
                    "light_id": "light_full",
                    "name": "Complète",
                    "preset": "cool_rim",
                    "color_hex": "#38bdf8",
                    "intensity": 0.7,
                    "radius_percent": 44.0,
                    "softness": 0.68,
                    "blend_mode": "screen",
                    "enabled": true,
                    "unified_easing": "smooth",
                    "keyframes": []
                }
            }),
        )
        .expect("payload complet accepté");
        assert_eq!(light_id, "light_full");
        assert_eq!(comp.stage_lights.len(), 1);
    }
}
