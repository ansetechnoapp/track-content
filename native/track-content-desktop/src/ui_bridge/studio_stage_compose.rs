//! Commande atomique `stage compose-shot` : mise en scène complète d'un plan en une transaction.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::editing_studio::stage_director::{
    ClipStageMeta, StageActionClip, StageActionKind, StageCameraKey, StageFocusMode,
    StageSemanticRole, StageUnifiedEasing,
};
use crate::editing_studio::stage_puppet::{
    CharacterBodyRig, auto_fit_rig_for_clip, validate_character_rig,
};
use crate::editing_studio::{
    ClipTransformGroup, Composition, CompositionTrack, GraphicClip, ImageClip, StudioStore,
    TextAlignment, TextClip, TextClipBoxStyle, VideoClip,
};

use super::studio_data::{mutate_composition, required_str};
use super::studio_stage_ops::{
    apply_light_upsert_value, apply_set_clip_meta, apply_upsert_action, apply_world_to_comp,
    ensure_clip_track_unlocked,
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComposeShotLayerKind { Image, Video, Text, Graphic }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotWorld {
    pub world_id: Option<String>,
    pub include_default_lights: Option<bool>,
    pub clear_lights: Option<bool>,
    pub overrides: Option<Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotGroup { pub enabled: bool, pub name: Option<String> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComposeShotLayerAction {
    pub kind: StageActionKind,
    pub offset_us: i64,
    pub duration_us: i64,
    #[serde(default)]
    pub easing: Option<StageUnifiedEasing>,
    #[serde(default)]
    pub intensity: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotLayer {
    #[serde(rename = "ref")]
    pub reference: String,
    pub clip_id: Option<String>,
    pub kind: Option<ComposeShotLayerKind>,
    pub asset_id: Option<String>,
    pub text: Option<String>,
    pub label: Option<String>,
    pub style_preset: Option<String>,
    pub x_percent: Option<f32>,
    pub y_percent: Option<f32>,
    pub color_hex: Option<String>,
    pub role: Option<StageSemanticRole>,
    pub z_depth: Option<f32>,
    pub ground_offset_y: Option<f32>,
    pub behind_characters: Option<bool>,
    pub auto_fit_rig: Option<bool>,
    pub body_rig: Option<CharacterBodyRig>,
    pub actions: Vec<ComposeShotLayerAction>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotCameraPose {
    pub offset_us: i64,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: Option<f32>,
    pub tilt_deg: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotCamera {
    pub focus_on_ref: Option<String>,
    pub focus_mode: Option<StageFocusMode>,
    pub aperture: Option<f32>,
    pub unified_easing: Option<StageUnifiedEasing>,
    pub clear_existing_keys: Option<bool>,
    pub poses: Vec<ComposeShotCameraPose>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotLightPose {
    pub offset_us: i64,
    pub x_percent: f32,
    pub y_percent: f32,
    pub intensity: Option<f32>,
    pub radius_percent: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotLight {
    pub light_id: Option<String>,
    pub name: Option<String>,
    pub preset: Option<String>,
    pub color_hex: Option<String>,
    pub intensity: Option<f32>,
    pub radius_percent: Option<f32>,
    pub softness: Option<f32>,
    pub blend_mode: Option<String>,
    pub unified_easing: Option<StageUnifiedEasing>,
    pub poses: Vec<ComposeShotLightPose>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ComposeShotRequest {
    pub schema_version: String,
    pub shot_start_us: i64,
    pub duration_us: i64,
    pub world: Option<ComposeShotWorld>,
    pub group_as_null: Option<ComposeShotGroup>,
    pub layers: Vec<ComposeShotLayer>,
    pub camera: Option<ComposeShotCamera>,
    pub lights: Vec<ComposeShotLight>,
}

fn short_id(prefix: &str) -> String {
    let raw = Uuid::new_v4().simple().to_string();
    format!("{prefix}_{}", &raw[..8])
}

fn frame_at(time_us: i64, fps: f64) -> u32 {
    let frame = (time_us as f64 / 1_000_000.0 * fps).round();
    if frame <= 0.0 {
        0
    } else {
        frame as u32
    }
}

fn track_is_free(comp: &Composition, track_id: &str, start_us: i64, end_us: i64) -> bool {
    let overlaps = |s: i64, d: i64| s < end_us && s.saturating_add(d) > start_us;
    let free = |c_track: &str, s: i64, d: i64| c_track != track_id || !overlaps(s, d);
    comp.video_clips.iter().all(|c| free(&c.track_id, c.start_us, c.duration_us))
        && comp.image_clips.iter().all(|c| free(&c.track_id, c.start_us, c.duration_us))
        && comp.text_clips.iter().all(|c| free(&c.track_id, c.start_us, c.duration_us))
        && comp.graphic_clips.iter().all(|c| free(&c.track_id, c.start_us, c.duration_us))
        && comp.audio_clips.iter().all(|c| free(&c.track_id, c.start_us, c.duration_us))
}

fn allocate_visual_track(
    comp: &mut Composition,
    reference: &str,
    start_us: i64,
    end_us: i64,
    created_track_ids: &mut Vec<String>,
) -> String {
    if let Some(existing) = comp
        .tracks
        .iter()
        .find(|t| !t.locked && track_is_free(comp, &t.track_id, start_us, end_us))
    {
        return existing.track_id.clone();
    }
    let track_id = short_id("trk");
    comp.tracks.push(CompositionTrack {
        track_id: track_id.clone(),
        name: format!("Plateau · {reference}"),
        locked: false,
        visible: true,
        muted: false,
    });
    created_track_ids.push(track_id.clone());
    track_id
}

fn box_style(background: Option<&str>, border: bool, radius: Option<f32>) -> Option<TextClipBoxStyle> {
    Some(TextClipBoxStyle {
        background_color_hex: background.map(str::to_owned),
        border_color_hex: border.then(|| "#e5e7eb".to_owned()),
        border_width_px: border.then_some(2.0),
        corner_radius_px: radius,
        ..Default::default()
    })
}

fn text_style(preset: Option<&str>) -> (f32, bool, Option<TextClipBoxStyle>) {
    match preset.unwrap_or("default") {
        "main_title" => (86.0, true, None),
        "highlight_yellow" => (56.0, true, box_style(Some("#facc15"), false, None)),
        "accent_badge" => (44.0, true, box_style(Some("#4dabf7"), false, Some(18.0))),
        "framed_callout" => (40.0, false, box_style(None, true, None)),
        _ => (48.0, false, None),
    }
}

fn checked_asset(comp: &Composition, layer: &ComposeShotLayer) -> Result<String, String> {
    let asset_id = layer.asset_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
        .ok_or_else(|| format!("layers['{}']: asset_id requis", layer.reference))?;
    if !comp.assets.iter().any(|a| a.asset_id == asset_id) {
        return Err(format!("layers['{}']: asset_id introuvable '{asset_id}'", layer.reference));
    }
    Ok(asset_id.to_owned())
}

fn insert_layer_clip(
    draft: &mut Composition,
    layer: &ComposeShotLayer,
    kind: ComposeShotLayerKind,
    track_id: &str,
    clip_id: &str,
    shot_start_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    let reference = layer.reference.as_str();
    let x = layer.x_percent;
    let y = layer.y_percent;
    match kind {
        ComposeShotLayerKind::Image => {
            let asset_id = checked_asset(draft, layer)?;
            draft.image_clips.push(ImageClip {
                clip_id: clip_id.to_owned(),
                asset_id,
                track_id: track_id.to_owned(),
                start_us: shot_start_us,
                duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        ComposeShotLayerKind::Video => {
            let asset_id = checked_asset(draft, layer)?;
            draft.video_clips.push(VideoClip {
                clip_id: clip_id.to_owned(),
                asset_id,
                track_id: track_id.to_owned(),
                start_us: shot_start_us,
                source_in_us: 0,
                duration_us,
            });
        }
        ComposeShotLayerKind::Text => {
            let (font_size_px, bold, box_style) = text_style(layer.style_preset.as_deref());
            draft.text_clips.push(TextClip {
                clip_id: clip_id.to_owned(),
                track_id: track_id.to_owned(),
                start_us: shot_start_us,
                duration_us,
                text: layer
                    .text
                    .clone()
                    .unwrap_or_else(|| reference.to_owned()),
                font_size_px,
                color_hex: layer
                    .color_hex
                    .clone()
                    .unwrap_or_else(|| "#f8fafc".to_owned()),
                x_percent: x.unwrap_or(50.0),
                y_percent: y.unwrap_or(50.0),
                alignment: TextAlignment::Center,
                bold,
                box_style,
            });
        }
        ComposeShotLayerKind::Graphic => {
            draft.graphic_clips.push(GraphicClip {
                clip_id: clip_id.to_owned(),
                track_id: track_id.to_owned(),
                start_us: shot_start_us,
                duration_us,
                label: layer
                    .label
                    .clone()
                    .unwrap_or_else(|| reference.to_owned()),
                color_hex: layer
                    .color_hex
                    .clone()
                    .unwrap_or_else(|| "#4dabf7".to_owned()),
                x_percent: x.unwrap_or(50.0),
                y_percent: y.unwrap_or(50.0),
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            });
        }
    }
    Ok(())
}

fn apply_layer_actions(
    draft: &mut Composition,
    layer: &ComposeShotLayer,
    clip_id: &str,
    shot_start_us: i64,
    actions_added: &mut usize,
) -> Result<(), String> {
    for act in &layer.actions {
        if act.offset_us < 0 {
            return Err(format!(
                "layers['{}'].actions[].offset_us doit être >= 0",
                layer.reference
            ));
        }
        let action = StageActionClip {
            action_id: short_id("act"),
            target_clip_id: clip_id.to_owned(),
            kind: act.kind,
            start_us: shot_start_us.saturating_add(act.offset_us),
            duration_us: act.duration_us,
            easing: act.easing.unwrap_or_default(),
            intensity: act.intensity.unwrap_or(1.0),
        };
        apply_upsert_action(draft, action)?;
        *actions_added += 1;
    }
    Ok(())
}

fn apply_camera(
    draft: &mut Composition,
    cam: &ComposeShotCamera,
    resolved_refs: &HashMap<String, String>,
    shot_start_us: i64,
) -> Result<usize, String> {
    if let Some(focus_ref) = &cam.focus_on_ref {
        let target_id = resolved_refs
            .get(focus_ref)
            .ok_or_else(|| format!("camera.focus_on_ref inconnu : '{focus_ref}'"))?;
        draft.stage_camera.focus_mode = StageFocusMode::Clip {
            clip_id: target_id.clone(),
        };
    } else if let Some(fm) = &cam.focus_mode {
        draft.stage_camera.focus_mode = fm.clone();
    }
    if let Some(ap) = cam.aperture {
        draft.stage_camera.aperture = ap;
    }
    if let Some(ue) = cam.unified_easing {
        draft.stage_camera.unified_easing = ue;
    }
    if cam.clear_existing_keys.unwrap_or(false) {
        draft.stage_camera.keyframes.clear();
    }
    let fps = f64::from(draft.fps_num) / f64::from(draft.fps_den.max(1));
    let mut added = 0_usize;
    for pose in &cam.poses {
        if pose.offset_us < 0 {
            return Err("camera.poses[].offset_us doit être >= 0".to_owned());
        }
        let abs_us = shot_start_us.saturating_add(pose.offset_us);
        let frame = frame_at(abs_us, fps);
        let key = StageCameraKey {
            frame,
            pan_x: f64::from(pose.pan_x),
            pan_y: f64::from(pose.pan_y),
            zoom: f64::from(pose.zoom.unwrap_or(1.0)),
            tilt_deg: f64::from(pose.tilt_deg.unwrap_or(0.0)),
        };
        // Upsert par frame : une pose au même frame remplace la clé existante.
        match draft
            .stage_camera
            .keyframes
            .iter_mut()
            .find(|k| k.frame == frame)
        {
            Some(existing) => *existing = key,
            None => draft.stage_camera.keyframes.push(key),
        }
        added += 1;
    }
    draft.stage_camera.keyframes.sort_by_key(|k| k.frame);
    Ok(added)
}

fn apply_lights(
    draft: &mut Composition,
    lights: &[ComposeShotLight],
    shot_start_us: i64,
) -> Result<usize, String> {
    let fps = f64::from(draft.fps_num) / f64::from(draft.fps_den.max(1));
    for light in lights {
        let mut params = Map::new();
        if let Some(id) = &light.light_id {
            params.insert("lightId".to_owned(), json!(id));
        }
        if let Some(v) = &light.name {
            params.insert("name".to_owned(), json!(v));
        }
        if let Some(v) = &light.preset {
            params.insert("preset".to_owned(), json!(v));
        }
        if let Some(v) = &light.color_hex {
            params.insert("colorHex".to_owned(), json!(v));
        }
        if let Some(v) = light.intensity {
            params.insert("intensity".to_owned(), json!(v));
        }
        if let Some(v) = light.radius_percent {
            params.insert("radiusPercent".to_owned(), json!(v));
        }
        if let Some(v) = light.softness {
            params.insert("softness".to_owned(), json!(v));
        }
        if let Some(v) = &light.blend_mode {
            params.insert("blendMode".to_owned(), json!(v));
        }
        if let Some(v) = light.unified_easing {
            params.insert("unifiedEasing".to_owned(), json!(v));
        }
        if !light.poses.is_empty() {
            let mut keys = Vec::with_capacity(light.poses.len());
            for pose in &light.poses {
                if pose.offset_us < 0 {
                    return Err("lights[].poses[].offset_us doit être >= 0".to_owned());
                }
                keys.push(json!({
                    "frame": frame_at(shot_start_us.saturating_add(pose.offset_us), fps),
                    "x_percent": pose.x_percent,
                    "y_percent": pose.y_percent,
                    "intensity": pose.intensity,
                    "radius_percent": pose.radius_percent,
                }));
            }
            params.insert("keyframes".to_owned(), Value::Array(keys));
        }
        apply_light_upsert_value(draft, &Value::Object(params))?;
    }
    Ok(lights.len())
}

pub(crate) fn apply_compose_shot_to_comp(
    comp: &mut Composition,
    req: &ComposeShotRequest,
    dry_run: bool,
) -> Result<Value, String> {
    if req.schema_version != "stage-compose-shot.v1" {
        return Err(format!(
            "schema_version invalide : '{}' (attendu 'stage-compose-shot.v1')",
            req.schema_version
        ));
    }
    if req.shot_start_us < 0 {
        return Err("shot_start_us doit être >= 0".to_owned());
    }
    if req.duration_us < 100_000 {
        return Err("duration_us doit être >= 100_000".to_owned());
    }
    if req.layers.is_empty() || req.layers.len() > 16 {
        return Err("layers doit contenir entre 1 et 16 éléments".to_owned());
    }

    let mut draft = comp.clone();
    let mut seen_refs: HashSet<&str> = HashSet::new();
    let mut resolved_refs: HashMap<String, String> = HashMap::new();
    let mut created_clip_ids: Vec<String> = Vec::new();
    let mut created_track_ids: Vec<String> = Vec::new();
    let mut actions_added = 0_usize;
    let shot_end_us = req.shot_start_us.saturating_add(req.duration_us);

    if let Some(world) = &req.world {
        apply_world_to_comp(
            &mut draft,
            world.world_id.as_deref(),
            world.include_default_lights,
            world.clear_lights.unwrap_or(false),
            world.overrides.as_ref(),
        )?;
    }

    for layer in &req.layers {
        let reference = layer.reference.trim();
        if reference.is_empty() {
            return Err("layers[].ref ne peut pas être vide".to_owned());
        }
        if !seen_refs.insert(reference) {
            return Err(format!("layers[].ref dupliqué : '{reference}'"));
        }

        let clip_id = if let Some(existing_id) = &layer.clip_id {
            if !draft.clip_exists(existing_id) {
                return Err(format!("clip_id introuvable : '{existing_id}'"));
            }
            ensure_clip_track_unlocked(&draft, existing_id)?;
            existing_id.clone()
        } else {
            let kind = layer.kind.ok_or_else(|| {
                format!("layers['{reference}']: 'kind' requis quand 'clip_id' est absent")
            })?;
            let track_id = allocate_visual_track(
                &mut draft,
                reference,
                req.shot_start_us,
                shot_end_us,
                &mut created_track_ids,
            );
            let new_id = short_id("shot");
            insert_layer_clip(
                &mut draft,
                layer,
                kind,
                &track_id,
                &new_id,
                req.shot_start_us,
                req.duration_us,
            )?;
            created_clip_ids.push(new_id.clone());
            new_id
        };

        resolved_refs.insert(reference.to_owned(), clip_id.clone());

        apply_set_clip_meta(
            &mut draft,
            &clip_id,
            layer.role,
            layer.z_depth,
            layer.ground_offset_y,
            layer.behind_characters,
        )?;

        if let Some(rig) = &layer.body_rig {
            validate_character_rig(&clip_id, rig)?;
            if let Some(meta) = draft.clip_stage_meta.get_mut(&clip_id) {
                meta.body_rig = Some(rig.clone());
            }
        } else if layer.auto_fit_rig.unwrap_or(false) {
            let rig = auto_fit_rig_for_clip(&draft, &clip_id)?;
            if let Some(meta) = draft.clip_stage_meta.get_mut(&clip_id) {
                meta.body_rig = Some(rig);
            }
        }

        apply_layer_actions(
            &mut draft,
            layer,
            &clip_id,
            req.shot_start_us,
            &mut actions_added,
        )?;
    }

    let camera_keys_added = match &req.camera {
        Some(cam) => apply_camera(&mut draft, cam, &resolved_refs, req.shot_start_us)?,
        None => 0,
    };
    let lights_added = apply_lights(&mut draft, &req.lights, req.shot_start_us)?;

    let mut group_id: Option<String> = None;
    if req.group_as_null.as_ref().map(|g| g.enabled).unwrap_or(false) {
        let grp = req.group_as_null.as_ref().expect("group présent");
        let gid = short_id("grp");
        draft.transform_groups.push(ClipTransformGroup {
            group_id: gid.clone(),
            name: grp.name.clone().unwrap_or_else(|| "Plateau Null".to_owned()),
            member_clip_ids: resolved_refs.values().cloned().collect(),
        });
        group_id = Some(gid);
    }

    draft.prune_stale_stage_refs();
    draft.validate()?;

    if !dry_run {
        *comp = draft;
    }

    Ok(json!({
        "dry_run": dry_run,
        "shot_start_us": req.shot_start_us,
        "duration_us": req.duration_us,
        "resolved_refs": resolved_refs,
        "created_clip_ids": created_clip_ids,
        "created_track_ids": created_track_ids,
        "actions_added": actions_added,
        "camera_keys_added": camera_keys_added,
        "lights_added": lights_added,
        "group_id": group_id,
    }))
}

fn store_rig(
    comp: &mut Composition,
    clip_id: &str,
    rig: Option<CharacterBodyRig>,
) -> Result<ClipStageMeta, String> {
    if !comp.clip_exists(clip_id) {
        return Err(format!("Clip introuvable : {clip_id}"));
    }
    ensure_clip_track_unlocked(comp, clip_id)?;
    let entry = comp
        .clip_stage_meta
        .entry(clip_id.to_owned())
        .or_insert_with(|| ClipStageMeta {
            role: StageSemanticRole::Character,
            ..Default::default()
        });
    entry.body_rig = rig;
    let meta = entry.clone();
    comp.prune_stale_stage_refs();
    comp.validate()?;
    Ok(meta)
}

/// Applique `rig_set` sur la composition en mémoire (partagé CLI / RPC).
pub(crate) fn apply_rig_set_to_comp(
    comp: &mut Composition,
    clip_id: &str,
    body_rig: Option<CharacterBodyRig>,
) -> Result<ClipStageMeta, String> {
    if let Some(rig) = &body_rig {
        validate_character_rig(clip_id, rig)?;
    }
    store_rig(comp, clip_id, body_rig)
}

/// Applique `rig_auto_fit` sur la composition en mémoire (partagé CLI / RPC).
pub(crate) fn apply_rig_auto_fit_to_comp(
    comp: &mut Composition,
    clip_id: &str,
) -> Result<(ClipStageMeta, CharacterBodyRig), String> {
    if !comp.clip_exists(clip_id) {
        return Err(format!("Clip introuvable : {clip_id}"));
    }
    let rig = auto_fit_rig_for_clip(comp, clip_id)?;
    let meta = store_rig(comp, clip_id, Some(rig.clone()))?;
    Ok((meta, rig))
}

pub fn handle_rig_set(project_id: &str, params: &Value) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?.to_owned();
    let body_rig: Option<CharacterBodyRig> = match params.get("bodyRig") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            serde_json::from_value(value.clone())
                .map_err(|e| ("invalid_params", format!("bodyRig invalide : {e}")))?,
        ),
    };
    let mut meta = ClipStageMeta::default();
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        meta = apply_rig_set_to_comp(comp, &clip_id, body_rig.clone())?;
        Ok(())
    })?;
    if let Some(obj) = response.as_object_mut() {
        obj.insert("meta".to_owned(), json!(meta));
    }
    Ok(response)
}

pub fn handle_rig_auto_fit(project_id: &str, params: &Value) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?.to_owned();

    let mut payload = Value::Null;
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        let (meta, rig) = apply_rig_auto_fit_to_comp(comp, &clip_id)?;
        payload = json!({ "meta": meta, "bodyRig": rig });
        Ok(())
    })?;
    if let Some(obj) = response.as_object_mut()
        && let Value::Object(extra) = payload
    {
        obj.extend(extra);
    }
    Ok(response)
}

pub fn handle_compose_shot(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let dry_run = params
        .get("dryRun")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let shot_value = params
        .get("shot")
        .ok_or(("invalid_params", "shot requis".to_owned()))?;
    let req: ComposeShotRequest = serde_json::from_value(shot_value.clone())
        .map_err(|e| ("invalid_params", format!("shot invalide : {e}")))?;

    if dry_run {
        let store = StudioStore::open().map_err(|e| ("store_open_failed", e))?;
        let mut comp = store
            .list_compositions(project_id)
            .map_err(|e| ("compositions_load_failed", e))?
            .into_iter()
            .find(|candidate| candidate.composition_id == composition_id)
            .ok_or((
                "composition_not_found",
                "Composition introuvable.".to_owned(),
            ))?;
        let summary = apply_compose_shot_to_comp(&mut comp, &req, true)
            .map_err(|e| ("compose_shot_failed", e))?;
        return Ok(json!({ "dryRun": true, "summary": summary }));
    }

    let mut summary = Value::Null;
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        summary = apply_compose_shot_to_comp(comp, &req, false)?;
        Ok(())
    })?;
    if let Some(obj) = response.as_object_mut() {
        obj.insert("dryRun".to_owned(), json!(false));
        obj.insert("summary".to_owned(), summary);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_shot() -> ComposeShotRequest {
        serde_json::from_value(json!({
            "schema_version": "stage-compose-shot.v1",
            "shot_start_us": 0,
            "duration_us": 2_000_000,
            "group_as_null": { "enabled": true, "name": "Hero Shot" },
            "layers": [{
                "ref": "title",
                "kind": "text",
                "text": "Bonjour",
                "role": "title",
                "actions": [{ "kind": "rise_in", "offset_us": 0, "duration_us": 500_000 }]
            }],
            "camera": {
                "focus_on_ref": "title",
                "poses": [{ "offset_us": 0, "pan_x": 0.0, "pan_y": 0.0, "zoom": 1.0 }]
            }
        }))
        .expect("valid shot")
    }

    #[test]
    fn compose_shot_dry_run_leaves_comp_untouched() {
        let mut comp = Composition::blank("p1", "c1");
        let before = comp.clone();
        let summary = apply_compose_shot_to_comp(&mut comp, &sample_shot(), true).expect("dry run");
        assert_eq!(summary["dry_run"], json!(true));
        assert_eq!(comp, before);
    }

    #[test]
    fn compose_shot_commits_and_rolls_back_on_error() {
        let mut comp = Composition::blank("p1", "c1");
        let before = comp.clone();
        let mut bad_req = sample_shot();
        bad_req.camera.as_mut().expect("camera").focus_on_ref = Some("unknown_ref".to_owned());
        assert!(apply_compose_shot_to_comp(&mut comp, &bad_req, false).is_err());
        assert_eq!(comp, before);

        let summary = apply_compose_shot_to_comp(&mut comp, &sample_shot(), false).expect("commit");
        assert_eq!(summary["dry_run"], json!(false));
        assert_eq!(summary["actions_added"], json!(1));
        assert_eq!(summary["camera_keys_added"], json!(1));
        assert_eq!(comp.text_clips.len(), 1);
        assert_eq!(comp.stage_actions.len(), 1);
        assert_eq!(comp.transform_groups.len(), 1);
        assert_eq!(comp.stage_camera.keyframes.len(), 1);
        assert_eq!(
            comp.stage_camera.focus_mode,
            StageFocusMode::Clip {
                clip_id: comp.text_clips[0].clip_id.clone()
            }
        );
    }

    #[test]
    fn compose_shot_rejects_duplicate_ref_and_missing_kind() {
        let mut comp = Composition::blank("p1", "c1");
        let mut req = sample_shot();
        req.layers.push(req.layers[0].clone());
        assert!(apply_compose_shot_to_comp(&mut comp, &req, true).is_err());

        let no_kind: ComposeShotRequest = serde_json::from_value(json!({
            "schema_version": "stage-compose-shot.v1",
            "shot_start_us": 0,
            "duration_us": 100_000,
            "layers": [{ "ref": "a" }]
        }))
        .expect("valid shot");
        assert!(apply_compose_shot_to_comp(&mut comp, &no_kind, true).is_err());
    }
}
